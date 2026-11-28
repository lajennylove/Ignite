//! The panel on each database it supports: SQLite, MySQL and MariaDB, and PostgreSQL, as Laravel
//! runs one app on each (https://laravel.com/docs/12.x/database). On each, the panel mounts,
//! registers its permissions (twice, as two starts do), creates a user, gives roles and
//! permissions again without a duplicate (Laravel's `insertOrIgnore`), counts failed sign-ins
//! (an upsert), searches the Roles screen, and adds a user through the Users screen.
//!
//! The databases come from the environment only: `DATABASE_URL` (MySQL or MariaDB, as the other
//! tests), `IGNITE_TEST_POSTGRES_URL` and `IGNITE_TEST_SQLITE_URL`. The PostgreSQL and SQLite
//! tests build with the `postgres` and `sqlite` features, and skip with a notice when their
//! variable is not set.

mod common;

use common::{database_url, ensure_secret, with_token, LOCK};
use ignite_panel::authz::{self, SUPER_ADMIN};
use ignite_panel::{migrate, rollback, users, Ignite, RecordingMailer, Role};
use orbit_orm::{raw, Database, Driver, Value};
use rocket::http::{ContentType, Status};
use rocket::local::blocking::Client;
use rocket::tokio::runtime::Runtime;

const EMAIL: &str = "ada@example.test";
const PASSWORD: &str = "analytical engine";

fn count(rt: &Runtime, db: &Database, sql: &str, binds: &[Value]) -> i64 {
    rt.block_on(raw::fetch_scalar(db, sql, binds))
        .unwrap_or_else(|e| panic!("`{sql}` failed: {e}"))
}

/// The panel with the Users and Roles screens and an `editor` role the app declares, whose mail
/// goes to `mailer`.
fn panel(url: &str, mailer: RecordingMailer) -> Client {
    std::env::set_var("DATABASE_URL", url);
    ensure_secret();
    let storage = std::env::temp_dir().join(format!("ignite-databases-{}", std::process::id()));
    let ignite = Ignite::new()
        .storage_dir(storage)
        .role(
            Role::make("editor")
                .label("Editor")
                .ability("users.viewAny"),
        )
        .user_management()
        .mailer(mailer);
    Client::tracked(rocket::build().attach(ignite.fairing())).expect("the panel mounts")
}

fn post(client: &Client, path: &str, body: &str) -> Status {
    client
        .post(path)
        .header(ContentType::Form)
        .body(with_token(client, body))
        .dispatch()
        .status()
}

fn get(client: &Client, path: &str) -> String {
    let response = client.get(path).dispatch();
    assert_eq!(response.status(), Status::Ok, "GET {path}");
    response.into_string().unwrap_or_default()
}

/// Runs the whole check on the database at `url`, which must be `driver` when one is named, and
/// leaves it without the panel's tables.
fn the_panel_works_on(url: &str, driver: Option<Driver>) {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ignite_panel::users::flush_callbacks();
    let before = std::env::var("DATABASE_URL").ok();
    let rt = Runtime::new().expect("a runtime for the test");
    let db = rt.block_on(Database::connect(url)).expect("connect");
    if let Some(driver) = driver {
        assert_eq!(db.driver(), driver);
    }
    rt.block_on(async {
        while !rollback(&db).await.expect("rollback").is_empty() {}
        migrate(&db).await.expect("migrate");
    });

    // A user, created as `ignite user create` creates one, made a super-admin twice.
    let user = rt
        .block_on(users::create_user(&db, "Ada", EMAIL, PASSWORD))
        .expect("create the user");
    let id = user.id;
    assert!(id > 0);
    for _ in 0..2 {
        rt.block_on(authz::assign_role(&db, EMAIL, SUPER_ADMIN))
            .expect("give the role");
    }
    assert_eq!(
        count(
            &rt,
            &db,
            "SELECT COUNT(*) FROM role_user WHERE user_id = ?",
            &[id.into()]
        ),
        1,
        "a role given twice is held once"
    );

    // The panel mounts, twice, as two starts of the app: each registers the permissions and
    // seeds the declared role, and the second adds no row.
    drop(panel(url, RecordingMailer::new()));
    let mailer = RecordingMailer::new();
    let client = panel(url, mailer.clone());
    assert_eq!(
        count(
            &rt,
            &db,
            "SELECT COUNT(*) FROM permissions WHERE name = 'users.viewAny'",
            &[]
        ),
        1,
        "a permission is registered once"
    );
    for _ in 0..2 {
        rt.block_on(authz::grant_permission(&db, "editor", "users.viewAny"))
            .expect("grant the permission");
    }
    assert_eq!(
        rt.block_on(authz::role_permissions(&db, "editor")).unwrap(),
        ["users.viewAny"],
        "a permission granted twice is held once"
    );

    // Two failed sign-ins count against one throttle key.
    client.get("/admin/login").dispatch();
    for _ in 0..2 {
        let status = post(
            &client,
            "/admin/login",
            "email=ada%40example.test&password=wrong+password",
        );
        assert_eq!(status, Status::UnprocessableEntity);
    }
    assert_eq!(
        count(
            &rt,
            &db,
            "SELECT COUNT(*) FROM login_throttles WHERE hits = 2",
            &[]
        ),
        1,
        "the failures are counted in one row"
    );

    // Signed in, the dashboard and the screens render.
    let status = post(
        &client,
        "/admin/login",
        "email=ada%40example.test&password=analytical+engine",
    );
    assert_eq!(status, Status::SeeOther);
    assert_eq!(
        count(&rt, &db, "SELECT COUNT(*) FROM login_throttles", &[]),
        0,
        "a sign-in clears the count"
    );
    get(&client, "/admin");
    assert!(get(&client, "/admin/users").contains(EMAIL));

    // The Roles screen's search ignores case and matches `%` and `_` literally.
    let editor = count(&rt, &db, "SELECT id FROM roles WHERE name = 'editor'", &[]);
    let edit_link = format!("/admin/roles/{editor}/edit");
    assert!(get(&client, "/admin/roles?q=EDIT").contains(&edit_link));
    assert!(!get(&client, "/admin/roles?q=%25").contains(&edit_link));
    assert!(!get(&client, "/admin/roles?q=e_itor").contains(&edit_link));

    // A user added on the Users screen, with a role, and the role taken away again.
    let status = post(
        &client,
        "/admin/users",
        "name=Grace&email=grace%40example.test&password=a+long+password&roles[]=editor",
    );
    assert_eq!(status, Status::SeeOther);
    assert_eq!(
        rt.block_on(authz::user_roles(&db, "grace@example.test"))
            .unwrap(),
        ["editor"]
    );
    assert!(rt
        .block_on(authz::remove_role(&db, "grace@example.test", "editor"))
        .expect("remove the role"));
    assert!(rt
        .block_on(authz::user_roles(&db, "grace@example.test"))
        .unwrap()
        .is_empty());

    // A profile picture saved twice is one row (a `REPLACE`, or an upsert on PostgreSQL).
    for _ in 0..2 {
        rt.block_on(users::set_avatar(&db, id, "image/png", b"not really a png"))
            .expect("save the picture");
    }
    assert_eq!(
        count(
            &rt,
            &db,
            "SELECT COUNT(*) FROM user_avatars WHERE user_id = ?",
            &[id.into()]
        ),
        1
    );

    // A reset link asked for twice, the second after the resend wait, is one row.
    for attempt in 0..2 {
        if attempt == 1 {
            rt.block_on(raw::execute(
                &db,
                "UPDATE password_reset_tokens SET created_at = ?",
                &[chrono::NaiveDate::from_ymd_opt(2026, 1, 1)
                    .unwrap()
                    .and_hms_opt(0, 0, 0)
                    .unwrap()
                    .into()],
            ))
            .expect("age the link");
        }
        let status = post(
            &client,
            "/admin/password/forgot",
            "email=ada%40example.test",
        );
        assert_eq!(status, Status::SeeOther);
    }
    assert_eq!(mailer.sent().len(), 2, "two links were sent");
    assert_eq!(
        count(&rt, &db, "SELECT COUNT(*) FROM password_reset_tokens", &[]),
        1
    );

    // The last super-admin keeps the role.
    assert!(matches!(
        rt.block_on(authz::remove_role(&db, EMAIL, SUPER_ADMIN)),
        Err(authz::AuthzError::LastSuperAdmin)
    ));

    drop(client);
    rt.block_on(async { while !rollback(&db).await.expect("rollback").is_empty() {} });
    match before {
        Some(url) => std::env::set_var("DATABASE_URL", url),
        None => std::env::remove_var("DATABASE_URL"),
    }
}

/// `DATABASE_URL`, the database of the other tests: MySQL or MariaDB, or SQLite or PostgreSQL
/// when the suite runs on one of them.
#[test]
fn the_panel_works_on_the_database_url() {
    the_panel_works_on(&database_url(), None);
}

#[cfg(feature = "postgres")]
#[test]
fn the_panel_works_on_postgres() {
    let Ok(url) = std::env::var("IGNITE_TEST_POSTGRES_URL") else {
        eprintln!("skipped: set IGNITE_TEST_POSTGRES_URL to run the panel on PostgreSQL");
        return;
    };
    the_panel_works_on(&url, Some(Driver::Postgres));
}

#[cfg(feature = "sqlite")]
#[test]
fn the_panel_works_on_sqlite() {
    let Ok(url) = std::env::var("IGNITE_TEST_SQLITE_URL") else {
        eprintln!("skipped: set IGNITE_TEST_SQLITE_URL to run the panel on SQLite");
        return;
    };
    the_panel_works_on(&url, Some(Driver::Sqlite));
}
