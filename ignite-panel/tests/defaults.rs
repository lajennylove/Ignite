//! Default values on the create form, as Filament's `default()`: the create form shows each
//! field's default (a literal, or one computed from the form's state), a create whose request
//! does not send a field saves its default, as Laravel's `$request->input('name', $default)`,
//! and the edit form shows the stored value, never the default. A checkbox default ticks the
//! box on the create form only. Runs against the test database for the user.

mod common;

use common::memory::Memory;
use common::*;
use ignite_core::{ColumnDef, FieldDef, FieldKindDef, RuntimeResource};
use rocket::http::{ContentType, Status};
use rocket::local::blocking::Client;
use serde_json::{json, Value};

const SLUG: &str = "df-posts";

fn field(name: &str, label: &str, kind: FieldKindDef) -> FieldDef {
    FieldDef {
        name: name.into(),
        label: label.into(),
        kind,
        required: false,
    }
}

/// Posts with a title, a status (default "draft"), a featured box (default ticked) and a
/// summary whose default is computed from the status before it.
fn setup(client: &Client, rows: Vec<Value>) -> Memory {
    let data = Memory::with(rows);
    let status = FieldKindDef::Select(vec![
        ("draft".into(), "Draft".into()),
        ("publish".into(), "Published".into()),
    ]);
    registries_of(client)
        .register_runtime(
            RuntimeResource::new(SLUG, "Posts", "Post", data.clone())
                .field(field("title", "Title", FieldKindDef::Text))
                .field(field("status", "Status", status))
                .field(field("featured", "Featured", FieldKindDef::Checkbox))
                .field(field("summary", "Summary", FieldKindDef::Text))
                .default_value("status", "draft")
                .default_value("featured", true)
                .default_with("summary", |form| {
                    json!(format!("A {} post", form.get("status").unwrap_or("new")))
                })
                .column(ColumnDef {
                    key: "title".into(),
                    label: "Title".into(),
                    sortable: false,
                    searchable: false,
                }),
        )
        .expect("register");
    data
}

fn get(client: &Client, path: &str) -> String {
    client
        .get(path)
        .dispatch()
        .into_string()
        .unwrap_or_default()
}

fn post(client: &Client, path: &str, body: &str) -> (Status, String) {
    let response = client
        .post(path)
        .header(ContentType::Form)
        .body(with_token(client, body))
        .dispatch();
    let status = response.status();
    (status, response.into_string().unwrap_or_default())
}

#[test]
fn the_create_form_shows_the_defaults() {
    let _guard = reset();
    let client = signed_in(None);
    setup(&client, Vec::new());
    let html = get(&client, &format!("/admin/{SLUG}/new"));
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    assert!(
        html.contains(r#"<option value="draft" selected>Draft</option>"#),
        "{html}"
    );
    assert!(html.contains(r#"<option value="publish" >Published</option>"#));
    assert!(
        html.contains(r#"value="A draft post""#),
        "a default computed from the form's state: {html}"
    );
    assert!(
        html.contains(r#"name="title" type="text"  value="""#),
        "a field with no default is blank, as before: {html}"
    );
}

#[test]
fn a_create_without_the_field_saves_the_default() {
    let _guard = reset();
    let client = signed_in(None);
    let data = setup(&client, Vec::new());
    get(&client, &format!("/admin/{SLUG}/new"));
    let (status, html) = post(&client, &format!("/admin/{SLUG}"), "title=Hello");
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    assert_eq!(status, Status::SeeOther, "{html}");
    assert_eq!(data.value(1, "status"), json!("draft"));
    assert_eq!(data.value(1, "summary"), json!("A draft post"));
    assert_eq!(
        data.value(1, "featured"),
        json!(false),
        "an unticked checkbox sends nothing: it is not ticked by its default"
    );
}

#[test]
fn a_value_the_create_sends_wins_over_the_default() {
    let _guard = reset();
    let client = signed_in(None);
    let data = setup(&client, Vec::new());
    get(&client, &format!("/admin/{SLUG}/new"));
    let (status, _) = post(
        &client,
        &format!("/admin/{SLUG}"),
        "title=Hello&status=publish&summary=",
    );
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    assert_eq!(status, Status::SeeOther);
    assert_eq!(data.value(1, "status"), json!("publish"));
    assert_eq!(
        data.value(1, "summary"),
        Value::Null,
        "a field sent blank is cleared, not defaulted"
    );
}

#[test]
fn the_edit_form_shows_the_stored_value_not_the_default() {
    let _guard = reset();
    let client = signed_in(None);
    setup(
        &client,
        vec![json!({
            "id": 1, "title": "Stored", "status": "publish", "featured": false, "summary": null
        })],
    );
    let html = get(&client, &format!("/admin/{SLUG}/1/edit"));
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    assert!(
        html.contains(r#"<option value="publish" selected>Published</option>"#),
        "{html}"
    );
    assert!(html.contains(r#"<option value="draft" >Draft</option>"#));
    assert!(
        html.contains(r#"name="summary" type="text"  value="""#),
        "a blank stored value stays blank: {html}"
    );
    assert!(!html.contains("A draft post"));
}

#[test]
fn a_checkbox_default_is_ticked_on_create_only() {
    let _guard = reset();
    let client = signed_in(None);
    setup(
        &client,
        vec![json!({
            "id": 1, "title": "Stored", "status": "draft", "featured": false, "summary": "S"
        })],
    );
    let create = get(&client, &format!("/admin/{SLUG}/new"));
    let edit = get(&client, &format!("/admin/{SLUG}/1/edit"));
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    assert!(
        create.contains(r#"name="featured" value="on" checked>"#),
        "{create}"
    );
    assert!(
        edit.contains(r#"name="featured" value="on" >"#),
        "the stored false stays unticked: {edit}"
    );
}
