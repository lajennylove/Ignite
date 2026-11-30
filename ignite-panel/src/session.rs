//! Sign-in sessions and flash messages. A sign-in is a row in the `sessions`
//! table, and its signed cookie holds only the row's id, so the server can end a
//! session at any time. Flash messages live in their own signed cookie.

use std::collections::{HashMap, HashSet};

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use hmac::{Hmac, Mac};
use ignite_core::ActingUser;
use rand_core::{OsRng, RngCore};
use rocket::catch;
use rocket::http::{Cookie, CookieJar, SameSite, Status};
use rocket::request::{FromRequest, Outcome, Request};
use rocket::response::content::RawHtml;
use rocket::response::Redirect;
use rocket::Response;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::authz::{self, Abilities, Action};
use crate::ignite::Registry;
use crate::proxy::{request_is_secure, TrustedProxies};
use crate::{sessions, users};
use orbit_orm::Database;

type HmacSha256 = Hmac<Sha256>;

/// The cookie that holds the signed-in user.
pub(crate) const SESSION_COOKIE: &str = "ignite_session";
/// The cookie that holds the CSRF token of the browser session. Every form
/// sends the token back in a hidden `_token` field.
pub(crate) const CSRF_COOKIE: &str = "ignite_csrf";
/// The cookie that holds the flash message until the next page shows it.
pub(crate) const FLASH_COOKIE: &str = "ignite_flash";
/// The cookie of a "Remember me" sign-in, Laravel's recaller cookie: the user's id and their
/// remember token. It signs the user in again when their session has ended.
pub(crate) const REMEMBER_COOKIE: &str = "ignite_remember";
/// How long the remember cookie lasts: 400 days, Laravel's `$rememberDuration` of 576000
/// minutes, and the longest a browser keeps a cookie.
const REMEMBER_DAYS: i64 = 400;
/// The shortest key the panel accepts, in bytes.
const MIN_KEY_BYTES: usize = 32;

#[derive(Serialize, Deserialize)]
struct SessionPayload {
    sid: String,
}

#[derive(Serialize, Deserialize)]
struct RememberPayload {
    uid: i64,
    token: String,
}

#[derive(Serialize, Deserialize)]
struct CsrfPayload {
    token: String,
}

#[derive(Serialize, Deserialize)]
struct FlashPayload {
    message: String,
}

/// Reads the signing key from `IGNITE_SECRET_KEY`, a base64 string of at least
/// 32 bytes. In a release build a missing or short key panics. In a debug build
/// a missing key is replaced by a random one for this run, with a warning.
pub(crate) fn secret_from_env() -> Vec<u8> {
    match std::env::var("IGNITE_SECRET_KEY") {
        Ok(encoded) => {
            let key = STANDARD
                .decode(encoded.trim())
                .expect("IGNITE_SECRET_KEY must be base64 (try `openssl rand -base64 32`)");
            assert!(
                key.len() >= MIN_KEY_BYTES,
                "IGNITE_SECRET_KEY must decode to at least {MIN_KEY_BYTES} bytes"
            );
            key
        }
        Err(_) if cfg!(debug_assertions) => {
            rocket::warn!("IGNITE_SECRET_KEY is not set: using a random key, so sign-ins end when the app restarts");
            let mut key = vec![0u8; MIN_KEY_BYTES];
            OsRng.fill_bytes(&mut key);
            key
        }
        Err(_) => panic!(
            "IGNITE_SECRET_KEY must be set in a release build (try `openssl rand -base64 32`)"
        ),
    }
}

fn mac(key: &[u8], kind: &str, body: &str) -> HmacSha256 {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(kind.as_bytes());
    mac.update(b".");
    mac.update(body.as_bytes());
    mac
}

/// Signs `value` as `body.tag`. The `kind` keeps a session from being read as a flash.
fn seal<T: Serialize>(key: &[u8], kind: &str, value: &T) -> String {
    let body = URL_SAFE_NO_PAD.encode(serde_json::to_vec(value).expect("payloads serialize"));
    let tag = URL_SAFE_NO_PAD.encode(mac(key, kind, &body).finalize().into_bytes());
    format!("{body}.{tag}")
}

/// Returns the payload if the signature is valid for `kind`.
fn open<T: DeserializeOwned>(key: &[u8], kind: &str, sealed: &str) -> Option<T> {
    let (body, tag) = sealed.split_once('.')?;
    let tag = URL_SAFE_NO_PAD.decode(tag).ok()?;
    mac(key, kind, body).verify_slice(&tag).ok()?;
    let payload = URL_SAFE_NO_PAD.decode(body).ok()?;
    serde_json::from_slice(&payload).ok()
}

fn cookie(name: &'static str, value: String) -> Cookie<'static> {
    // The Secure flag is added by `mark_secure_cookies` when the request is secure.
    Cookie::build((name, value))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .build()
}

/// Adds `Secure` to the panel's cookies on a response to a request that was made over
/// HTTPS, directly or through a trusted proxy (see `proxy::request_is_secure`). A plain
/// HTTP request, such as a local development server, gets cookies without it, so the
/// browser keeps them. The panel's cookies are the ones whose names start with `ignite_`.
pub(crate) fn mark_secure_cookies(request: &Request<'_>, response: &mut Response<'_>) {
    let fallback = TrustedProxies::default();
    let trusted = request
        .rocket()
        .state::<Registry>()
        .map_or(&fallback, |registry| &registry.trusted_proxies);
    let direct_tls = request.rocket().config().tls_enabled();
    let socket = request.remote().map(|remote| remote.ip());
    let proto = request
        .headers()
        .get("X-Forwarded-Proto")
        .collect::<Vec<_>>()
        .join(",");
    let proto = (!proto.is_empty()).then_some(proto);
    if !request_is_secure(direct_tls, socket, proto.as_deref(), trusted) {
        return;
    }

    let cookies: Vec<String> = response
        .headers()
        .get("Set-Cookie")
        .map(str::to_string)
        .collect();
    let needs_flag = |c: &str| c.starts_with("ignite_") && !has_secure_flag(c);
    if !cookies.iter().any(|c| needs_flag(c)) {
        return;
    }
    response.remove_header("Set-Cookie");
    for cookie in cookies {
        let cookie = if needs_flag(&cookie) {
            format!("{cookie}; Secure")
        } else {
            cookie
        };
        response.adjoin_raw_header("Set-Cookie", cookie);
    }
}

/// Whether a `Set-Cookie` value already has the `Secure` attribute.
fn has_secure_flag(set_cookie: &str) -> bool {
    set_cookie
        .split(';')
        .any(|attribute| attribute.trim().eq_ignore_ascii_case("secure"))
}

/// Sets the session cookie for session `session_id`, the id of a `sessions` row.
pub(crate) fn start_session(cookies: &CookieJar<'_>, key: &[u8], session_id: &str) {
    let payload = SessionPayload {
        sid: session_id.to_string(),
    };
    cookies.add(cookie(SESSION_COOKIE, seal(key, "session", &payload)));
}

/// The session id in the request's cookie, if the cookie is validly signed.
/// Whether the session is still live is for the database to say.
pub(crate) fn session_id(cookies: &CookieJar<'_>, key: &[u8]) -> Option<String> {
    cookies
        .get(SESSION_COOKIE)
        .and_then(|c| open::<SessionPayload>(key, "session", c.value()))
        .map(|p| p.sid)
}

/// Ends the sign-in, and forgets a "Remember me" sign-in of this browser.
pub(crate) fn end_session(cookies: &CookieJar<'_>) {
    cookies.remove(cookie(SESSION_COOKIE, String::new()));
    cookies.remove(cookie(REMEMBER_COOKIE, String::new()));
}

/// Sets the remember cookie of `user_id` with their remember token, as Laravel's
/// `queueRecallerCookie`. It outlives the session, for [`REMEMBER_DAYS`].
pub(crate) fn remember(cookies: &CookieJar<'_>, key: &[u8], user_id: i64, token: &str) {
    let payload = RememberPayload {
        uid: user_id,
        token: token.to_string(),
    };
    let mut remembered = cookie(REMEMBER_COOKIE, seal(key, "remember", &payload));
    remembered.set_max_age(rocket::time::Duration::days(REMEMBER_DAYS));
    cookies.add(remembered);
}

/// The user id and remember token in the request's remember cookie, if it is validly signed.
/// Whether the token is still the user's is for the database to say.
pub(crate) fn recaller(cookies: &CookieJar<'_>, key: &[u8]) -> Option<(i64, String)> {
    cookies
        .get(REMEMBER_COOKIE)
        .and_then(|c| open::<RememberPayload>(key, "remember", c.value()))
        .map(|p| (p.uid, p.token))
}

/// The CSRF token of this browser session, created when it is first needed.
pub(crate) fn csrf_token(cookies: &CookieJar<'_>, key: &[u8]) -> String {
    if let Some(token) = cookies
        .get(CSRF_COOKIE)
        .and_then(|c| open::<CsrfPayload>(key, "csrf", c.value()))
        .map(|p| p.token)
    {
        return token;
    }
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let payload = CsrfPayload {
        token: token.clone(),
    };
    cookies.add(cookie(CSRF_COOKIE, seal(key, "csrf", &payload)));
    token
}

/// Checks the `_token` of a state-changing request against this browser session's
/// token. A missing or wrong token fails with 419, the status Laravel uses for an
/// expired page or token mismatch.
pub(crate) fn check_csrf(
    cookies: &CookieJar<'_>,
    key: &[u8],
    submitted: Option<&str>,
) -> Result<(), Status> {
    let expected = cookies
        .get(CSRF_COOKIE)
        .and_then(|c| open::<CsrfPayload>(key, "csrf", c.value()))
        .map(|p| p.token);
    match (expected, submitted) {
        (Some(expected), Some(submitted))
            if constant_time_eq(expected.as_bytes(), submitted.as_bytes()) =>
        {
            Ok(())
        }
        _ => Err(Status::new(419)),
    }
}

/// Compares two byte strings without stopping at the first difference.
pub(crate) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Stores a flash message for the next page.
pub(crate) fn set_flash(cookies: &CookieJar<'_>, key: &[u8], message: &str) {
    let payload = FlashPayload {
        message: message.to_string(),
    };
    cookies.add(cookie(FLASH_COOKIE, seal(key, "flash", &payload)));
}

/// Reads the flash message and clears it, so it shows once.
pub(crate) fn take_flash(cookies: &CookieJar<'_>, key: &[u8]) -> Option<String> {
    let message = cookies
        .get(FLASH_COOKIE)
        .and_then(|c| open::<FlashPayload>(key, "flash", c.value()))
        .map(|p| p.message);
    if message.is_some() {
        cookies.remove(cookie(FLASH_COOKIE, String::new()));
    }
    message
}

/// A request guard that needs a signed-in user. The panel's own routes use it,
/// and so can an app's route under the panel's mount path, as Laravel's auth
/// guard does for package routes:
///
/// ```ignore
/// #[get("/admin/reports")]
/// fn reports(user: ignite_panel::AdminUser) -> PropelView { /* user.user_id() */ }
/// ```
///
/// The guard checks the session row, so a session that was ended on the server
/// is refused even if its cookie is still valid. A request without a live
/// sign-in fails with 401, and the panel's catcher redirects paths under the
/// mount to the login page.
#[derive(Debug, Clone)]
pub struct AdminUser {
    acting: ActingUser,
    theme: String,
    admin_theme: Option<String>,
    has_avatar: bool,
    /// The URL of the user's picture from the app's [`ProfilePicture::avatar_url`](crate::ProfilePicture::avatar_url).
    avatar_url: Option<String>,
    /// The abilities, such as `books.viewAny`, that the user holds but a resource's policy
    /// refuses: its `view_any` and `create`, which need no record, asked once per request.
    refused: HashSet<String>,
    /// The abilities each action needs, by resource slug and action, for the resources whose
    /// actions need other abilities than `<slug>.<action>` (a runtime resource's `ability`
    /// and `access_ability`), read from the registry on each request.
    gates: HashMap<String, [Vec<String>; 5]>,
}

impl AdminUser {
    /// The signed-in user's id.
    pub fn user_id(&self) -> i64 {
        self.acting.id()
    }

    /// The signed-in user's name, as the panel's top bar shows it.
    pub fn name(&self) -> &str {
        self.acting.name()
    }

    /// The signed-in user's email.
    pub fn email(&self) -> &str {
        self.acting.email()
    }

    /// The signed-in user as the resources' queries and policies are given it, as Laravel's
    /// `auth()->user()`.
    pub fn acting_user(&self) -> &ActingUser {
        &self.acting
    }

    /// The theme the user chose, "light" or "dark".
    pub fn theme(&self) -> &str {
        &self.theme
    }

    /// The admin theme the user chose on the profile page, by name, or `None` when they have
    /// not chosen one. The name may no longer be registered: [`admin_theme`](Self::admin_theme)
    /// is the theme the user's requests render in.
    pub fn admin_theme_choice(&self) -> Option<&str> {
        self.admin_theme.as_deref()
    }

    /// The name of the admin theme the user's requests render in: their choice when a theme is
    /// registered with that name, else the site default
    /// ([`set_admin_theme`](crate::set_admin_theme)).
    pub fn admin_theme(&self) -> String {
        crate::theme::resolve_admin_theme(self.admin_theme_choice())
    }

    /// Whether the user has a profile picture they uploaded on the profile page. Without one,
    /// and without an [`avatar_url`](Self::avatar_url), the panel shows the initials.
    pub fn has_avatar(&self) -> bool {
        self.has_avatar
    }

    /// The URL of the user's picture that the app's
    /// [`ProfilePicture::avatar_url`](crate::ProfilePicture::avatar_url) gave for this request,
    /// as Filament's `getFilamentAvatarUrl()`. The panel shows it in place of an uploaded
    /// picture. `None` when the app gives none.
    pub fn avatar_url(&self) -> Option<&str> {
        self.avatar_url.as_deref()
    }

    /// Whether the user may do `ability`, such as `reports.view`. Reads the abilities
    /// the user's roles grant, loaded with the sign-in. A super-admin may do everything.
    pub fn can(&self, ability: &str) -> bool {
        self.acting.can(ability)
    }

    /// Refuses with 403 Forbidden when the user may not do `ability`, as Laravel's
    /// `Gate::authorize()` (and a controller's `$this->authorize()`). Use it in an app's own
    /// route under the panel, such as a settings screen:
    ///
    /// ```ignore
    /// #[get("/admin/settings")]
    /// fn settings(user: AdminUser) -> Result<PropelView, Status> {
    ///     user.authorize("settings.manage")?;
    ///     // ...
    /// }
    /// ```
    pub fn authorize(&self, ability: &str) -> Result<(), Status> {
        if self.can(ability) {
            Ok(())
        } else {
            Err(Status::Forbidden)
        }
    }

    /// Whether the user may do `action` on the resource at `slug`: they hold the ability and,
    /// for `viewAny` and `create`, the resource's policy allows it. The actions on one record
    /// ask the policy with the record (see `authz::policy_allows`).
    pub(crate) fn may(&self, slug: &str, action: Action) -> bool {
        let ability = authz::ability(slug, action);
        let held = match self.gates.get(slug) {
            Some(gates) => gates[action.index()].iter().all(|name| self.can(name)),
            None => self.can(&ability),
        };
        held && !self.refused.contains(&ability)
    }
}

/// The abilities each action needs, for the resources whose actions need others than
/// `<slug>.<action>`. A runtime resource registered or changed since the last request is
/// read as it is now.
fn gates(registry: &Registry) -> HashMap<String, [Vec<String>; 5]> {
    registry
        .all()
        .into_iter()
        .filter_map(|resource| {
            let slug = resource.slug();
            let gates = authz::ACTIONS.map(|action| resource.required_abilities(action));
            let default = authz::ACTIONS
                .iter()
                .zip(&gates)
                .all(|(action, names)| names == &[authz::ability(slug, *action)]);
            (!default).then(|| (slug.to_string(), gates))
        })
        .collect()
}

/// The abilities of `user` that a resource's policy refuses: `<slug>.viewAny` and
/// `<slug>.create` of each resource with a policy whose `view_any` or `create` says no. Only
/// the abilities the user holds are asked, and a super-admin is asked nothing.
async fn policy_refusals(
    registry: &Registry,
    db: &Database,
    user: &ActingUser,
) -> Result<HashSet<String>, orbit_orm::Error> {
    let mut refused = HashSet::new();
    if user.is_super_admin() {
        return Ok(refused);
    }
    for resource in registry.all() {
        let slug = resource.slug();
        if registry.registries.policy(slug).is_none() {
            continue;
        }
        for action in [Action::ViewAny, Action::Create] {
            let held = resource
                .required_abilities(action)
                .iter()
                .all(|name| user.can(name));
            if held
                && !authz::policy_allows(db, &registry.registries, slug, user, action, None).await?
            {
                refused.insert(authz::ability(slug, action));
            }
        }
    }
    Ok(refused)
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for AdminUser {
    type Error = ();

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, ()> {
        let (Some(registry), Some(db)) = (
            request.rocket().state::<Registry>(),
            request.rocket().state::<Database>(),
        ) else {
            return Outcome::Error((Status::InternalServerError, ()));
        };
        let cookies = request.cookies();
        let sid = session_id(cookies, &registry.secret);
        let remembered = recaller(cookies, &registry.secret);
        if sid.is_none() && remembered.is_none() {
            return Outcome::Error((Status::Unauthorized, ()));
        }
        // A runtime resource registered since the last request gets its permission rows
        // before the abilities are read, as a static one gets them when the app starts.
        registry.sync_runtime_permissions(db).await;
        let mut found = match sid {
            Some(sid) => classify(lookup_user(db, &sid).await),
            None => Lookup::Unknown,
        };
        // Without a live session, a "Remember me" cookie signs the user in again with a new
        // session, as Laravel's `user()` does with the recaller.
        if matches!(found, Lookup::Unknown) {
            if let Some((user_id, token)) = remembered {
                found = match classify(recall(db, user_id, &token).await) {
                    Lookup::Found(sid) => {
                        start_session(cookies, &registry.secret, &sid);
                        classify(lookup_user(db, &sid).await)
                    }
                    Lookup::Unknown => Lookup::Unknown,
                    Lookup::Unavailable => Lookup::Unavailable,
                };
            }
        }
        match found {
            Lookup::Unknown => Outcome::Error((Status::Unauthorized, ())),
            // A database outage is not a sign-out, so it must not reach the 401 catcher,
            // which redirects to the login page.
            Lookup::Unavailable => Outcome::Error((Status::InternalServerError, ())),
            Lookup::Found((user, abilities)) => {
                let acting = abilities.acting_user(&user);
                // A failed policy is an outage too: the user is still signed in.
                let refused = match policy_refusals(registry, db, &acting).await {
                    Ok(refused) => refused,
                    Err(error) => {
                        rocket::error!("ignite: a resource policy failed: {error}");
                        return Outcome::Error((Status::InternalServerError, ()));
                    }
                };
                // The app's picture of the user, as Filament asks `getFilamentAvatarUrl()`.
                let avatar_url = match &registry.profile_picture {
                    Some(picture) => match picture.avatar_url_for(db, &acting).await {
                        Some(Ok(url)) => url.filter(|url| !url.trim().is_empty()),
                        Some(Err(error)) => {
                            rocket::error!("ignite: the app's avatar URL failed: {error}");
                            None
                        }
                        None => None,
                    },
                    None => None,
                };
                Outcome::Success(AdminUser {
                    gates: gates(registry),
                    avatar_url,
                    acting,
                    theme: user.theme,
                    admin_theme: user.admin_theme,
                    has_avatar: user.avatar_mime.is_some(),
                    refused,
                })
            }
        }
    }
}

/// What a session lookup found. `Unknown` is a missing or ended session (401, the
/// login redirect). `Unavailable` is a database error (500): the user may still be
/// signed in, so the panel must not send them to the login page.
enum Lookup<T> {
    Found(T),
    Unknown,
    Unavailable,
}

/// Sorts the result of a session lookup. A database error is logged here, with the
/// error, so an outage shows in the server log and not as a sign-out.
fn classify<T, E: std::fmt::Display>(result: Result<Option<T>, E>) -> Lookup<T> {
    match result {
        Ok(Some(user)) => Lookup::Found(user),
        Ok(None) => Lookup::Unknown,
        Err(error) => {
            rocket::error!("ignite: session lookup failed: {error}");
            Lookup::Unavailable
        }
    }
}

/// Reads the user of a session. The error is a failed query, which is an outage.
async fn lookup_user(
    db: &Database,
    sid: &str,
) -> Result<Option<(users::User, Abilities)>, orbit_orm::Error> {
    let Some(user_id) = sessions::user_for(db, sid).await? else {
        return Ok(None);
    };
    let Some(user) = users::find_by_id(db, user_id).await? else {
        return Ok(None);
    };
    // A disabled user's sessions end, so the guard refuses them like a signed-out request.
    if user.disabled_at.is_some() {
        return Ok(None);
    }
    // A failed read of the roles is an outage, not a sign-out, so it answers 500.
    let abilities = authz::load(db, user.id).await?;
    Ok(Some((user, abilities)))
}

/// Starts a new session for `user_id` when `token` is their remember token and the user is
/// enabled, and returns its id. The error is a failed query, which is an outage.
async fn recall(
    db: &Database,
    user_id: i64,
    token: &str,
) -> Result<Option<String>, orbit_orm::Error> {
    let user = users::find_by_remember_token(db, user_id, token).await?;
    let Some(user) = user.filter(|user| user.disabled_at.is_none()) else {
        return Ok(None);
    };
    sessions::create(db, user.id).await.map(Some)
}

/// Answers a request that failed the CSRF check: the form expired or its token did not match.
/// The page loads the panel's stylesheet, so it looks like the rest of the panel.
#[catch(419)]
pub(crate) fn csrf_mismatch() -> RawHtml<String> {
    let styles = crate::assets::tags();
    RawHtml(format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Page Expired · Ignite</title>
{styles}
</head>
<body class="min-h-screen bg-white font-sans text-text antialiased">
<main class="mx-auto max-w-xl px-4 py-12">
<h1 class="text-2xl font-semibold text-heading">Page Expired</h1>
<p class="text-[#5b6070]">This form expired, or its security token did not match. Go back, reload the page and try again.</p>
</main>
</body>
</html>"#
    ))
}

/// Answers a server error with the panel's styling. A database failure while the
/// panel reads the session lands here, and it is not a sign-out.
#[catch(500)]
pub(crate) fn server_error() -> RawHtml<String> {
    let styles = crate::assets::tags();
    RawHtml(format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Something went wrong · Ignite</title>
{styles}
</head>
<body class="min-h-screen bg-white font-sans text-text antialiased">
<main class="mx-auto max-w-xl px-4 py-12">
<h1 class="text-2xl font-semibold text-heading">Something went wrong</h1>
<p class="text-[#5b6070]">Something went wrong. Try again in a moment.</p>
</main>
</body>
</html>"#
    ))
}

/// Sends a request for a page under the panel that has no sign-in to the login page.
/// Other 401 responses keep their status.
#[catch(401)]
pub(crate) fn unauthorized(request: &Request<'_>) -> Result<Redirect, Status> {
    let registry = request
        .rocket()
        .state::<Registry>()
        .ok_or(Status::Unauthorized)?;
    let path = request.uri().path().as_str();
    if path == registry.mount || path.starts_with(&format!("{}/", registry.mount)) {
        Ok(Redirect::to(format!("{}/login", registry.mount)))
    } else {
        Err(Status::Unauthorized)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";

    #[test]
    fn a_found_user_is_found() {
        assert!(matches!(
            classify(Ok::<_, String>(Some(7))),
            Lookup::Found(7)
        ));
    }

    #[test]
    fn an_unknown_session_is_unknown_not_unavailable() {
        assert!(matches!(
            classify(Ok::<Option<i64>, String>(None)),
            Lookup::Unknown
        ));
    }

    #[test]
    fn a_pool_or_query_error_is_unavailable_not_a_sign_out() {
        // The pool and the query errors both reach `classify` as a boxed error, so one
        // message stands for either.
        let pool_error: Result<Option<i64>, String> = Err("connection timed out".to_string());
        assert!(matches!(classify(pool_error), Lookup::Unavailable));
    }

    #[test]
    fn a_sealed_payload_opens_with_its_key_and_kind() {
        let sealed = seal(
            KEY,
            "flash",
            &FlashPayload {
                message: "Saved.".into(),
            },
        );

        assert_eq!(
            open::<FlashPayload>(KEY, "flash", &sealed).unwrap().message,
            "Saved."
        );
    }

    #[test]
    fn a_payload_does_not_open_under_another_key_or_kind() {
        let sealed = seal(KEY, "session", &SessionPayload { sid: "abc".into() });

        assert!(
            open::<SessionPayload>(b"another key of at least 32 bytes!!", "session", &sealed)
                .is_none()
        );
        assert!(open::<SessionPayload>(KEY, "flash", &sealed).is_none());
    }

    #[test]
    fn a_tampered_payload_does_not_open() {
        let sealed = seal(KEY, "session", &SessionPayload { sid: "abc".into() });
        let (_, tag) = sealed.split_once('.').unwrap();
        let forged_body = URL_SAFE_NO_PAD.encode(br#"{"sid":"forged"}"#);

        assert!(open::<SessionPayload>(KEY, "session", &format!("{forged_body}.{tag}")).is_none());
    }
}
