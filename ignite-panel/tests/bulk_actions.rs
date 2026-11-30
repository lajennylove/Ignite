//! Bulk actions, as Filament's `BulkAction` in `toolbarActions()`: a checkbox on each row and
//! a select of the declared actions above the table, with an Apply button, as WordPress's
//! "Bulk actions". The form posts the action and the ticked ids to `{mount}/{slug}/bulk`; the
//! panel checks the token and the ability, then runs the action for each record, so a record
//! that is refused does not stop the others. Runs against the test database for the users and
//! roles.

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use ignite_core::{
    ActingUser, ActionAbility, BulkAction, ColumnDef, Database, FieldDef, FieldKindDef, ListQuery,
    Page, Policy, Row, RowAction, RuntimeData, RuntimeFuture, RuntimeResource,
};
use ignite_panel::authz;
use rocket::http::{ContentType, Status};
use rocket::local::blocking::Client;
use serde_json::json;

const SLUG: &str = "ba-posts";
const PLAIN: &str = "ba-plain";

/// The posts, in memory: ids 1 to 4, the third locked, the fourth already in the trash.
#[derive(Clone)]
struct Posts(Arc<Mutex<Vec<Row>>>);

fn post(id: i64, title: &str, status: &str) -> Row {
    json!({"id": id, "title": title, "status": status})
        .as_object()
        .unwrap()
        .clone()
}

impl Posts {
    fn new() -> Self {
        Posts(Arc::new(Mutex::new(vec![
            post(1, "Alpha", "publish"),
            post(2, "Beta", "draft"),
            post(3, "Locked", "draft"),
            post(4, "Old", "trash"),
        ])))
    }

    fn status(&self, id: i64) -> Option<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .find(|row| row["id"] == json!(id))
            .map(|row| row["status"].as_str().unwrap().to_string())
    }

    fn set_status(&self, id: i64, status: &str) {
        for row in self.0.lock().unwrap().iter_mut() {
            if row["id"] == json!(id) {
                row.insert("status".into(), json!(status));
            }
        }
    }

    fn remove(&self, id: i64) {
        self.0.lock().unwrap().retain(|row| row["id"] != json!(id));
    }
}

impl RuntimeData for Posts {
    fn list<'a>(&'a self, _: &'a Database, _: &'a ListQuery) -> RuntimeFuture<'a, Page<Row>> {
        let rows = self.0.lock().unwrap().clone();
        Box::pin(async move {
            Ok(Page {
                total: rows.len() as i64,
                rows,
            })
        })
    }

    fn find<'a>(&'a self, _: &'a Database, id: i64) -> RuntimeFuture<'a, Option<Row>> {
        let row = self
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|row| row["id"] == json!(id))
            .cloned();
        Box::pin(async move { Ok(row) })
    }

    fn create<'a>(&'a self, _: &'a Database, input: Row) -> RuntimeFuture<'a, Row> {
        Box::pin(async move { Ok(input) })
    }

    fn update<'a>(&'a self, _: &'a Database, _: i64, input: Row) -> RuntimeFuture<'a, Row> {
        Box::pin(async move { Ok(input) })
    }

    fn delete<'a>(&'a self, _: &'a Database, _: i64) -> RuntimeFuture<'a, u64> {
        Box::pin(async { Ok(0) })
    }
}

fn base(slug: &str, posts: &Posts) -> RuntimeResource {
    RuntimeResource::new(slug, "Posts", "Post", posts.clone())
        .field(FieldDef {
            name: "title".into(),
            label: "Title".into(),
            kind: FieldKindDef::Text,
            required: true,
        })
        .column(ColumnDef {
            key: "title".into(),
            label: "Title".into(),
            sortable: false,
            searchable: false,
        })
}

/// The posts resource with the two bulk actions Mission Control uses: Move to Trash (needs
/// the delete ability, skips the posts in the trash) and Publish (update ability).
fn resource(posts: &Posts) -> RuntimeResource {
    let trash = posts.clone();
    let publish = posts.clone();
    let erase = posts.clone();
    base(SLUG, posts)
        .bulk_action(
            BulkAction::make("trash")
                .label("Move to Trash")
                .authorize(ActionAbility::Delete)
                .hidden(|row| row.get("status") == Some(&json!("trash")))
                .success_notification_title("Moved :count posts to the Trash.")
                .action(move |_, _, id, record| {
                    let posts = trash.clone();
                    let locked = record.get("title") == Some(&json!("Locked"));
                    Box::pin(async move {
                        if locked {
                            return Ok(Err("The post Locked cannot be trashed.".to_string()));
                        }
                        posts.set_status(id, "trash");
                        Ok(Ok(()))
                    })
                }),
        )
        .bulk_action(
            BulkAction::make("publish")
                .label("Publish")
                .success_notification_title("Published :count posts.")
                .action(move |_, _, id, _| {
                    let posts = publish.clone();
                    Box::pin(async move {
                        posts.set_status(id, "publish");
                        Ok(Ok(()))
                    })
                }),
        )
        .bulk_action(
            BulkAction::make("erase")
                .authorize(ActionAbility::Delete)
                .action(move |_, _, id, _| {
                    let posts = erase.clone();
                    Box::pin(async move {
                        posts.remove(id);
                        Ok(Ok(()))
                    })
                }),
        )
}

fn setup(client: &Client) -> Posts {
    let posts = Posts::new();
    registries_of(client)
        .register_runtime(resource(&posts))
        .expect("register");
    posts
}

fn list(client: &Client, slug: &str) -> String {
    client
        .get(format!("/admin/{slug}"))
        .dispatch()
        .into_string()
        .unwrap()
}

fn apply(client: &Client, action: &str, ids: &[i64]) -> (Status, Option<String>) {
    apply_to(client, SLUG, action, ids)
}

fn apply_to(client: &Client, slug: &str, action: &str, ids: &[i64]) -> (Status, Option<String>) {
    let mut body = format!("bulk_action={action}");
    for id in ids {
        body.push_str(&format!("&ids%5B%5D={id}"));
    }
    let response = client
        .post(format!("/admin/{slug}/bulk"))
        .header(ContentType::Form)
        .body(with_token(client, &body))
        .dispatch();
    let location = response.headers().get_one("Location").map(str::to_string);
    (response.status(), location)
}

#[test]
fn the_checkbox_column_shows_only_when_bulk_actions_exist() {
    let _guard = reset();
    let client = signed_in(None);
    let _posts = setup(&client);
    let with = list(&client, SLUG);
    let without = list(&client, "widgets");
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");

    assert!(with.contains("data-ig-select-all"), "the select-all box");
    assert_eq!(with.matches(r#"name="ids[]""#).count(), 4, "one per row");
    assert!(with.contains(r#"name="ids[]" value="3" form="ig-bulk-form""#));
    assert!(with.contains(r#"<form id="ig-bulk-form""#));
    assert!(with.contains(r#"action="/admin/ba-posts/bulk""#));
    assert!(with.contains(">Apply</button>"));

    assert!(!without.contains("data-ig-select-all"), "{without}");
    assert!(!without.contains(r#"name="ids[]""#));
    assert!(!without.contains("ig-bulk-form"));
    assert!(!without.contains("Bulk actions"));
    assert!(!without.contains("data-ig-select-row"));
}

#[test]
fn the_select_lists_the_declared_actions() {
    let _guard = reset();
    let client = signed_in(None);
    let _posts = setup(&client);
    let html = list(&client, SLUG);
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");

    assert!(
        html.contains(r#"<option value="">Bulk actions</option>"#),
        "{html}"
    );
    assert!(html.contains(r#"<option value="trash">Move to Trash</option>"#));
    assert!(html.contains(r#"<option value="publish">Publish</option>"#));
    // No label: the name made readable.
    assert!(html.contains(r#"<option value="erase">Erase</option>"#));
    assert_eq!(
        html.matches("<option").count(),
        4,
        "the placeholder and three"
    );
}

#[test]
fn applying_an_action_runs_it_for_each_selected_id() {
    let _guard = reset();
    let client = signed_in(None);
    let posts = setup(&client);
    list(&client, SLUG);
    let (status, location) = apply(&client, "publish", &[2, 3]);
    let html = list(&client, SLUG);
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");

    assert_eq!(status, Status::SeeOther);
    assert_eq!(location.as_deref(), Some("/admin/ba-posts"));
    assert_eq!(posts.status(2).as_deref(), Some("publish"));
    assert_eq!(posts.status(3).as_deref(), Some("publish"));
    assert_eq!(posts.status(1).as_deref(), Some("publish"), "untouched");
    assert_eq!(posts.status(4).as_deref(), Some("trash"), "not selected");
    assert!(html.contains("Published 2 posts."), "{html}");
}

#[test]
fn a_refused_record_does_not_stop_the_others() {
    let _guard = reset();
    let client = signed_in(None);
    let posts = setup(&client);
    list(&client, SLUG);
    // 1 and 2 are trashed, 3 refuses, 4 is hidden for the action: 2 of 4.
    let (status, _) = apply(&client, "trash", &[1, 3, 2, 4]);
    let html = list(&client, SLUG);
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");

    assert_eq!(status, Status::SeeOther);
    assert_eq!(posts.status(1).as_deref(), Some("trash"));
    assert_eq!(
        posts.status(2).as_deref(),
        Some("trash"),
        "after the refusal"
    );
    assert_eq!(posts.status(3).as_deref(), Some("draft"), "refused");
    assert!(html.contains("2 of 4 records processed."), "{html}");
    assert!(
        html.contains("The post Locked cannot be trashed."),
        "{html}"
    );
    assert!(html.contains("This action is not available on a selected record."));
    assert!(
        !html.contains("Moved 2 posts to the Trash."),
        "no success message: {html}"
    );
}

#[test]
fn the_count_in_the_notification_is_the_number_of_records_done() {
    let _guard = reset();
    let client = signed_in(None);
    let posts = setup(&client);
    list(&client, SLUG);
    // A repeated id counts once.
    apply(&client, "trash", &[1, 1, 2]);
    let html = list(&client, SLUG);
    assert!(html.contains("Moved 2 posts to the Trash."), "{html}");
    assert_eq!(posts.status(2).as_deref(), Some("trash"));
    // The message shows once.
    assert!(!list(&client, SLUG).contains("Moved 2 posts"));
    // A record that does not exist is reported, the other is done.
    apply(&client, "publish", &[1, 99]);
    let html = list(&client, SLUG);
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    assert!(html.contains("1 of 2 records processed."), "{html}");
    assert!(html.contains("A selected record was not found."), "{html}");
    assert_eq!(posts.status(1).as_deref(), Some("publish"));
}

#[test]
fn nothing_selected_or_no_action_chosen_changes_nothing() {
    let _guard = reset();
    let client = signed_in(None);
    let posts = setup(&client);
    list(&client, SLUG);
    let (status, _) = apply(&client, "trash", &[]);
    assert_eq!(status, Status::SeeOther);
    assert!(list(&client, SLUG).contains("Select at least one record."));
    let (status, _) = apply(&client, "", &[1]);
    assert_eq!(status, Status::SeeOther);
    assert!(list(&client, SLUG).contains("Select an action to apply."));
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    assert_eq!(posts.status(1).as_deref(), Some("publish"));
}

#[test]
fn an_unknown_action_a_missing_token_or_a_list_without_bulk_actions_is_refused() {
    let _guard = reset();
    let client = signed_in(None);
    let posts = setup(&client);
    let plain = Posts::new();
    registries_of(&client)
        .register_runtime(base(PLAIN, &plain).row_action(RowAction::make("noop")))
        .expect("plain");
    list(&client, SLUG);
    let (unknown, _) = apply(&client, "burn", &[1]);
    let (on_plain, _) = apply_to(&client, PLAIN, "trash", &[1]);
    let (no_resource, _) = apply_to(&client, "ba-nothing", "trash", &[1]);
    let without_token = client
        .post(format!("/admin/{SLUG}/bulk"))
        .header(ContentType::Form)
        .body("bulk_action=trash&ids%5B%5D=1")
        .dispatch()
        .status();
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    registries_of(&client)
        .unregister_runtime(PLAIN)
        .expect("unregister");
    assert_eq!(unknown, Status::NotFound);
    assert_eq!(on_plain, Status::NotFound);
    assert_eq!(no_resource, Status::NotFound);
    assert_eq!(without_token.code, 419);
    assert_eq!(posts.status(1).as_deref(), Some("publish"));
    assert_eq!(plain.status(1).as_deref(), Some("publish"));
}

/// Refuses the update and the delete of the locked post, as a resource's policy does.
struct NoLocked;

impl Policy for NoLocked {
    fn update<'a>(
        &'a self,
        _: &'a Database,
        _: &'a ActingUser,
        record: &'a Row,
    ) -> RuntimeFuture<'a, bool> {
        let allowed = record.get("title") != Some(&json!("Locked"));
        Box::pin(async move { Ok(allowed) })
    }
}

#[test]
fn a_user_without_the_ability_is_refused_and_nothing_changes() {
    let _guard = reset();
    let client = client(None);
    let posts = setup(&client);
    registries_of(&client).register_policy(SLUG, NoLocked);
    let t = test_db();
    t.run(async {
        ignite_panel::register_runtime_permissions_in(&t.db, &registries_of(&client), SLUG)
            .await
            .expect("permissions");
        authz::create_role(&t.db, "ba-editors").await.expect("role");
        for action in ["viewAny", "update"] {
            authz::grant_permission(&t.db, "ba-editors", &format!("{SLUG}.{action}"))
                .await
                .expect("grant");
        }
        ignite_panel::users::create_user(&t.db, "Ed", "ed@example.test", PASSWORD)
            .await
            .expect("user");
        authz::assign_role(&t.db, "ed@example.test", "ba-editors")
            .await
            .expect("assign");
    });
    sign_in(&client, "/admin", "ed@example.test", PASSWORD);
    let html = list(&client, SLUG);
    // Move to Trash and Erase need the delete ability: only Publish is listed.
    assert!(
        html.contains(r#"<option value="publish">Publish</option>"#),
        "{html}"
    );
    assert!(!html.contains("Move to Trash"), "{html}");
    assert!(!html.contains(r#"value="erase""#));
    let (trash, _) = apply(&client, "trash", &[1, 2]);
    let (erase, _) = apply(&client, "erase", &[1]);
    // The policy refuses the update of the locked post, the other is published.
    let (publish, _) = apply(&client, "publish", &[2, 3]);
    let html = list(&client, SLUG);
    registries_of(&client).unregister_policy(SLUG);
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");

    assert_eq!(trash, Status::Forbidden);
    assert_eq!(erase, Status::Forbidden);
    assert_eq!(posts.status(1).as_deref(), Some("publish"));
    assert_eq!(publish, Status::SeeOther);
    assert_eq!(posts.status(2).as_deref(), Some("publish"));
    assert_eq!(
        posts.status(3).as_deref(),
        Some("draft"),
        "refused by the policy"
    );
    assert!(html.contains("1 of 2 records processed."), "{html}");
    assert!(html.contains("You are not allowed to do this on a selected record."));
}

#[test]
fn a_user_with_no_ability_for_any_action_sees_no_checkboxes() {
    let _guard = reset();
    let client = client(None);
    let _posts = setup(&client);
    let t = test_db();
    t.run(async {
        ignite_panel::register_runtime_permissions_in(&t.db, &registries_of(&client), SLUG)
            .await
            .expect("permissions");
        authz::create_role(&t.db, "ba-readers").await.expect("role");
        authz::grant_permission(&t.db, "ba-readers", &format!("{SLUG}.viewAny"))
            .await
            .expect("grant");
        ignite_panel::users::create_user(&t.db, "Rae", "rae@example.test", PASSWORD)
            .await
            .expect("user");
        authz::assign_role(&t.db, "rae@example.test", "ba-readers")
            .await
            .expect("assign");
    });
    sign_in(&client, "/admin", "rae@example.test", PASSWORD);
    let html = list(&client, SLUG);
    let (status, _) = apply(&client, "publish", &[1]);
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    // Publish needs update, which this role lacks: nothing listed, nothing run.
    assert!(!html.contains("ig-bulk-form"), "{html}");
    assert!(!html.contains(r#"name="ids[]""#));
    assert_eq!(status, Status::Forbidden);
}
