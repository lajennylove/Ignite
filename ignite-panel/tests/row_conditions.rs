//! Conditions on the sub-fields of a repeater row, as Filament's `visible(fn (Get $get) =>
//! ...)` on a repeater's schema, whose `$get` is scoped to the item: a sub-field keyed by its
//! path without row numbers (`fields.choices`) shows in each row whose own values meet the
//! condition, is not rendered in the others, and is neither checked nor saved there, whatever
//! the request sends for it. Runs against the test database for the user.

mod common;

use common::memory::Memory;
use common::*;
use ignite_core::{ColumnDef, FieldDef, FieldKindDef, RuntimeResource};
use rocket::http::{ContentType, Status};
use rocket::local::blocking::Client;
use serde_json::{json, Value};

const SLUG: &str = "rc-groups";

fn field(name: &str, label: &str, kind: FieldKindDef, required: bool) -> FieldDef {
    FieldDef {
        name: name.into(),
        label: label.into(),
        kind,
        required,
    }
}

/// Field groups with a repeater of fields: a label, a type, and the choices of a select type,
/// which are required where they show. A `note` shows only when the group's own `advanced` box
/// is ticked, read from the row with `../../`.
fn setup(client: &Client, rows: Vec<Value>) -> Memory {
    let data = Memory::with(rows);
    let kind = FieldKindDef::Select(vec![
        ("text".into(), "Text".into()),
        ("select".into(), "Select".into()),
    ]);
    registries_of(client)
        .register_runtime(
            RuntimeResource::new(SLUG, "Field groups", "Field group", data.clone())
                .field(field("title", "Title", FieldKindDef::Text, true))
                .field(field("advanced", "Advanced", FieldKindDef::Checkbox, false))
                .field(field(
                    "fields",
                    "Fields",
                    FieldKindDef::Repeater(vec![
                        field("label", "Label", FieldKindDef::Text, true),
                        field("type", "Type", kind, true),
                        field("choices", "Choices", FieldKindDef::Textarea, true),
                        field("note", "Note", FieldKindDef::Text, false),
                    ]),
                    false,
                ))
                .live("fields.type")
                .visible("fields.choices", |row| row.get("type") == Some("select"))
                .visible("fields.note", |row| row.checked("../../advanced"))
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

fn stored() -> Value {
    json!({
        "id": 1,
        "title": "Book",
        "advanced": false,
        "fields": r#"[{"label":"Genre","type":"select","choices":"a\nb"},{"label":"Isbn","type":"text"}]"#,
    })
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

fn fields(data: &Memory, id: i64) -> Value {
    serde_json::from_str(data.value(id, "fields").as_str().expect("JSON text")).unwrap()
}

#[test]
fn two_rows_with_different_values_show_different_sub_fields() {
    let _guard = reset();
    let client = signed_in(None);
    setup(&client, vec![stored()]);
    let html = client
        .get(format!("/admin/{SLUG}/1/edit"))
        .dispatch()
        .into_string()
        .unwrap();
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    assert!(
        html.contains(r#"data-ignite-field="fields[0][choices]""#),
        "the select row shows its choices: {html}"
    );
    assert!(
        !html.contains(r#"data-ignite-field="fields[1][choices]""#),
        "the text row does not: {html}"
    );
    assert!(html.contains(r#"data-ignite-field="fields[1][label]""#));
    assert!(
        html.contains(r#"data-ignite-field="fields[0][type]" data-ignite-live"#),
        "the type is live, so a change shows the form again: {html}"
    );
    assert!(
        !html.contains(r#"data-ignite-field="fields[0][note]""#),
        "the note reads the form's box around the row, which is not ticked"
    );
}

#[test]
fn a_sub_field_shows_when_its_sibling_has_the_value() {
    let _guard = reset();
    let client = signed_in(None);
    setup(&client, Vec::new());
    client.get(format!("/admin/{SLUG}/new")).dispatch();
    let live = |kind: &str| {
        post(
            &client,
            &format!("/admin/{SLUG}/new/live"),
            &format!(
                "title=Book&advanced=on&fields=&fields%5B0%5D%5B_ignite_row%5D=1\
                 &fields%5B0%5D%5Blabel%5D=Genre&fields%5B0%5D%5Btype%5D={kind}"
            ),
        )
    };
    let (status, select) = live("select");
    let (_, text) = live("text");
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    assert_eq!(status, Status::Ok);
    assert!(
        select.contains(r#"data-ignite-field="fields[0][choices]""#),
        "{select}"
    );
    assert!(
        !text.contains(r#"data-ignite-field="fields[0][choices]""#),
        "{text}"
    );
    assert!(
        select.contains(r#"data-ignite-field="fields[0][note]""#),
        "the ticked box around the row shows the note: {select}"
    );
}

#[test]
fn a_hidden_sub_field_is_not_checked_or_saved() {
    let _guard = reset();
    let client = signed_in(None);
    let data = setup(&client, vec![stored()]);
    client.get(format!("/admin/{SLUG}/1/edit")).dispatch();
    // The text row sends choices anyway, and the note is sent for both rows although the
    // form's box is not ticked: neither is saved. The text row's choices are not required.
    let (status, html) = post(
        &client,
        &format!("/admin/{SLUG}/1"),
        "title=Book&fields=\
         &fields%5B0%5D%5B_ignite_row%5D=1&fields%5B0%5D%5Blabel%5D=Genre\
         &fields%5B0%5D%5Btype%5D=select&fields%5B0%5D%5Bchoices%5D=a&fields%5B0%5D%5Bnote%5D=n\
         &fields%5B1%5D%5B_ignite_row%5D=1&fields%5B1%5D%5Blabel%5D=Isbn\
         &fields%5B1%5D%5Btype%5D=text&fields%5B1%5D%5Bchoices%5D=forged",
    );
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    assert_eq!(status, Status::SeeOther, "{html}");
    assert_eq!(
        fields(&data, 1),
        json!([
            {"label": "Genre", "type": "select", "choices": "a"},
            {"label": "Isbn", "type": "text"}
        ])
    );
}

#[test]
fn a_shown_sub_field_is_still_checked() {
    let _guard = reset();
    let client = signed_in(None);
    let data = setup(&client, Vec::new());
    client.get(format!("/admin/{SLUG}/new")).dispatch();
    let (status, html) = post(
        &client,
        &format!("/admin/{SLUG}"),
        "title=Book&fields=\
         &fields%5B0%5D%5B_ignite_row%5D=1&fields%5B0%5D%5Blabel%5D=Genre\
         &fields%5B0%5D%5Btype%5D=select&fields%5B0%5D%5Bchoices%5D=\
         &fields%5B1%5D%5B_ignite_row%5D=1&fields%5B1%5D%5Blabel%5D=Isbn\
         &fields%5B1%5D%5Btype%5D=text",
    );
    registries_of(&client)
        .unregister_runtime(SLUG)
        .expect("unregister");
    assert_eq!(status, Status::UnprocessableEntity);
    assert!(data.rows().is_empty());
    assert!(
        html.contains(">Row 1: Choices is required.</p>"),
        "the select row's choices are required: {html}"
    );
    assert!(!html.contains("Row 2:"), "the text row's are not: {html}");
}
