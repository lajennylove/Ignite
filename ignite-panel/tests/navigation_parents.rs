//! Opt-in sidebar options beyond Filament's single `$navigationParentItem`
//! (https://filamentphp.com/docs/4.x/navigation/overview#grouping-navigation-items-under-other-items):
//! an entry listed under several parents (a taxonomy's screen under every post type it is
//! attached to), and an entry left out of the sidebar, as Filament's
//! `$shouldRegisterNavigation = false`
//! (https://filamentphp.com/docs/4.x/navigation/overview#disabling-resource-or-page-navigation-items)
//! and WordPress's `show_in_menu => false`, which takes the entries listed only under it with
//! it. Runs against the test database; the sidebar needs no rows.

mod common;

use common::*;
use ignite_core::{
    IgniteResource, ListQuery, Page, Row, RuntimeData, RuntimeFuture, RuntimeResource,
};
use orbit_orm::{Database, OrbitModel};
use rocket::http::Status;
use rocket::local::blocking::Client;
use serde::Serialize;

const SLUGS: [&str; 4] = ["np-posts", "np-pages", "np-books", "np-tags"];

fn page(client: &Client, path: &str) -> String {
    let response = client.get(path).dispatch();
    assert_eq!(response.status(), Status::Ok, "GET {path}");
    response.into_string().unwrap()
}

fn sidebar(html: &str) -> String {
    let start = html.find("<aside ").expect("the sidebar");
    let end = html[start..]
        .find("</aside>")
        .expect("the end of the sidebar")
        + start;
    html[start..end].to_string()
}

fn at(haystack: &str, needle: &str) -> usize {
    haystack
        .find(needle)
        .unwrap_or_else(|| panic!("`{needle}` is not in:\n{haystack}"))
}

fn child(slug: &str, label: &str) -> String {
    format!(r#"<a class="ig-nav-link py-1.5 pl-11 text-[13px]" href="/admin/{slug}">{label}</a>"#)
}

fn parent(label: &str) -> String {
    format!("></i>{label}</a>")
}

/// Posts (sort 1), Pages (sort 2) and Books (sort 3) in Content, and Tags, a taxonomy
/// attached to the post types `tags_parents`; `hidden` are left out of the navigation.
fn register(client: &Client, tags_parents: &[&str], hidden: &[&str]) {
    // Each test serves one app, and a test may register the same slugs again: drop the old
    // registrations of this app first.
    let registries = registries_of(client);
    for slug in SLUGS {
        let _ = registries.unregister_runtime(slug);
    }
    let entry = |slug: &str, title: &str, sort: i32| {
        RuntimeResource::new(slug, title, title, NoRows)
            .navigation_group("Content")
            .navigation_sort(sort)
            .navigation_create_item(false)
            .should_register_navigation(!hidden.contains(&slug))
    };
    registries_of(client)
        .register_runtime(entry("np-posts", "Posts", 1))
        .expect("register");
    registries_of(client)
        .register_runtime(entry("np-pages", "Pages", 2))
        .expect("register");
    registries_of(client)
        .register_runtime(entry("np-books", "Books", 3))
        .expect("register");
    registries_of(client)
        .register_runtime(
            entry("np-tags", "Tags", 1).navigation_parent_items(tags_parents.iter().copied()),
        )
        .expect("register");
}

#[test]
fn a_multi_parent_entry_renders_under_each_parent_in_the_order_given() {
    let _guard = reset();
    let client = signed_in(None);
    register(&client, &["np-posts", "Pages"], &[]);
    let nav = sidebar(&page(&client, "/admin"));
    let tags = child("np-tags", "Tags");
    assert_eq!(nav.matches(&tags).count(), 2, "{nav}");
    let order = [
        at(&nav, &parent("Posts")),
        at(&nav, &tags),
        at(&nav, &parent("Pages")),
        nav.rfind(&tags).unwrap(),
        at(&nav, &parent("Books")),
    ];
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "out of order: {order:?}\n{nav}"
    );
    // Tags is not an entry of its own.
    assert!(!nav.contains(&parent("Tags")), "{nav}");
}

#[test]
fn on_its_own_page_a_multi_parent_entry_is_current_under_its_first_parent_only() {
    let _guard = reset();
    let client = signed_in(None);
    register(&client, &["np-posts", "np-pages"], &[]);
    let nav = sidebar(&page(&client, "/admin/np-tags"));
    assert_eq!(nav.matches(r#"aria-current="page""#).count(), 1, "{nav}");
    assert_eq!(nav.matches("data-ig-nav-open").count(), 1, "{nav}");
    let current = at(
        &nav,
        r#"href="/admin/np-tags" aria-current="page">Tags</a>"#,
    );
    assert!(at(&nav, &parent("Posts")) < current, "{nav}");
    assert!(current < at(&nav, &parent("Pages")), "{nav}");
}

#[test]
fn an_entry_is_left_out_of_the_navigation_but_its_page_answers() {
    let _guard = reset();
    let client = signed_in(None);
    register(&client, &[], &["np-books"]);
    let nav = sidebar(&page(&client, "/admin"));
    let books = client.get("/admin/np-books").dispatch().status();
    assert!(!nav.contains("Books"), "{nav}");
    assert!(nav.contains(&parent("Posts")), "{nav}");
    assert_eq!(
        books,
        Status::Ok,
        "the page is not guarded by the navigation"
    );
}

#[test]
fn an_entry_whose_parents_are_all_hidden_is_absent() {
    let _guard = reset();
    let client = signed_in(None);
    // One parent hidden: Tags shows under the other only.
    register(&client, &["np-posts", "np-pages"], &["np-posts"]);
    let one = sidebar(&page(&client, "/admin"));
    // Every parent hidden: Tags is not listed at all, neither under a parent nor on its own.
    register(
        &client,
        &["np-posts", "np-pages"],
        &["np-posts", "np-pages"],
    );
    let none = sidebar(&page(&client, "/admin"));
    assert_eq!(one.matches(&child("np-tags", "Tags")).count(), 1, "{one}");
    assert!(at(&one, &parent("Pages")) < at(&one, &child("np-tags", "Tags")));
    assert!(!one.contains(&parent("Posts")), "{one}");
    assert!(!none.contains("Tags"), "{none}");
    assert!(!none.contains("Posts") && !none.contains("Pages"), "{none}");
    assert!(none.contains(&parent("Books")), "{none}");
}

#[test]
fn a_single_parent_still_works_and_the_list_adds_to_it() {
    let _guard = reset();
    let client = signed_in(None);
    registries_of(&client)
        .register_runtime(
            RuntimeResource::new("np-posts", "Posts", "Post", NoRows).navigation_group("Content"),
        )
        .expect("register");
    registries_of(&client)
        .register_runtime(
            RuntimeResource::new("np-pages", "Pages", "Page", NoRows)
                .navigation_group("Content")
                .navigation_sort(5),
        )
        .expect("register");
    registries_of(&client)
        .register_runtime(
            RuntimeResource::new("np-tags", "Tags", "Tag", NoRows)
                .navigation_group("Content")
                .navigation_parent_item("Posts")
                // Named twice: listed once under Posts.
                .navigation_parent_items(["np-pages", "np-posts"]),
        )
        .expect("register");
    let nav = sidebar(&page(&client, "/admin"));
    assert_eq!(nav.matches(&child("np-tags", "Tags")).count(), 2, "{nav}");
}

/// Listed under two post types by the derive.
#[derive(Debug, Clone, OrbitModel, Serialize, IgniteResource)]
#[orbit(table = "np_terms")]
#[ignite(
    table = np_terms,
    title = "Terms",
    navigation_parent_item = "Posts",
    navigation_parent_items = ["Pages", "Books"],
    should_register_navigation = false
)]
pub struct Term {
    id: i32,
    #[orbit(fillable)]
    name: String,
}

#[derive(Debug, Clone, OrbitModel, Serialize, IgniteResource)]
#[orbit(table = "np_plain")]
#[ignite(table = np_plain, title = "Plain")]
pub struct Plain {
    id: i32,
    #[orbit(fillable)]
    name: String,
}

#[test]
fn the_derive_sets_the_parent_items_and_the_registration() {
    assert_eq!(
        <Term as IgniteResource>::NAVIGATION_PARENT_ITEM,
        Some("Posts")
    );
    assert_eq!(
        <Term as IgniteResource>::NAVIGATION_PARENT_ITEMS,
        ["Pages", "Books"]
    );
    const { assert!(!<Term as IgniteResource>::SHOULD_REGISTER_NAVIGATION) };
    assert!(<Plain as IgniteResource>::NAVIGATION_PARENT_ITEMS.is_empty());
    const { assert!(<Plain as IgniteResource>::SHOULD_REGISTER_NAVIGATION) };
    assert_eq!(
        ignite_core::navigation_parents(
            <Term as IgniteResource>::NAVIGATION_PARENT_ITEM,
            <Term as IgniteResource>::NAVIGATION_PARENT_ITEMS
                .iter()
                .copied()
        ),
        ["Posts", "Pages", "Books"]
    );
}

/// A data source with no rows: the sidebar does not read any.
struct NoRows;

impl RuntimeData for NoRows {
    fn list<'a>(&'a self, _: &'a Database, _: &'a ListQuery) -> RuntimeFuture<'a, Page<Row>> {
        Box::pin(async {
            Ok(Page {
                rows: Vec::new(),
                total: 0,
            })
        })
    }
    fn find<'a>(&'a self, _: &'a Database, _: i64) -> RuntimeFuture<'a, Option<Row>> {
        Box::pin(async { Ok(None) })
    }
    fn create<'a>(&'a self, _: &'a Database, input: Row) -> RuntimeFuture<'a, Row> {
        Box::pin(async { Ok(input) })
    }
    fn update<'a>(&'a self, _: &'a Database, _: i64, input: Row) -> RuntimeFuture<'a, Row> {
        Box::pin(async { Ok(input) })
    }
    fn delete<'a>(&'a self, _: &'a Database, _: i64) -> RuntimeFuture<'a, u64> {
        Box::pin(async { Ok(0) })
    }
}
