//! The free functions of 0.7.1 keep working. `ignite_core::register_runtime` and the other
//! process-wide functions act on the default app registry, and a panel built with `Ignite::new()`
//! (no handle) serves and decides with what they registered. These tests call the functions the
//! way 0.7.1 did and expect the 0.7.1 behaviour. Runs against the test database.
//!
//! The default registries are shared by the whole test binary. Each test holds the lock of
//! `reset` and removes what it registers.

mod common;

use common::*;
use ignite_core::{
    ActingUser, Database, ListQuery, MediaItem, MediaLibrary, Page, Policy, Row, RuntimeData,
    RuntimeError, RuntimeFuture, RuntimeResource,
};
use rocket::http::Status;

/// The data of a runtime resource that holds no rows: these tests only ask which app serves a
/// slug.
#[derive(Clone)]
struct Nothing;

impl RuntimeData for Nothing {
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

    fn create<'a>(&'a self, _: &'a Database, _: Row) -> RuntimeFuture<'a, Row> {
        Box::pin(async { Ok(Row::new()) })
    }

    fn update<'a>(&'a self, _: &'a Database, _: i64, _: Row) -> RuntimeFuture<'a, Row> {
        Box::pin(async { Ok(Row::new()) })
    }

    fn delete<'a>(&'a self, _: &'a Database, _: i64) -> RuntimeFuture<'a, u64> {
        Box::pin(async { Ok(0) })
    }
}

fn books(slug: &str) -> RuntimeResource {
    RuntimeResource::new(slug, "Books", "Book", Nothing)
}

/// A policy that refuses every action, registered through the free function.
struct Closed;

impl Policy for Closed {
    fn view_any<'a>(&'a self, _: &'a Database, _: &'a ActingUser) -> RuntimeFuture<'a, bool> {
        Box::pin(async { Ok(false) })
    }
}

/// A media library with one item, registered through the free function.
struct Library;

impl MediaLibrary for Library {
    fn find<'a>(&'a self, _: &'a Database, ids: &'a [i64]) -> RuntimeFuture<'a, Vec<MediaItem>> {
        Box::pin(async move {
            Ok(ids
                .iter()
                .filter(|id| **id == 1)
                .map(|&id| MediaItem {
                    id,
                    title: "Photo 1".to_string(),
                    url: "/uploads/photo-1.jpg".to_string(),
                })
                .collect())
        })
    }
}

#[test]
fn a_runtime_resource_registered_by_the_free_function_is_served_by_a_panel_with_no_handle() {
    let _guard = reset();
    ignite_core::register_runtime(books("compat-served")).expect("register");

    // `signed_in_with_default_app` builds the panel with `Ignite::new()`, which takes no handle.
    let client = signed_in_with_default_app(|ignite| ignite);
    assert_eq!(
        client.get("/admin/compat-served").dispatch().status(),
        Status::Ok,
        "the panel built with no handle serves the resource registered by the free function"
    );
    assert!(
        registries_of(&client)
            .runtime_resource("compat-served")
            .is_some(),
        "the panel's registries are the ones the free function registered on"
    );

    ignite_core::unregister_runtime("compat-served").expect("unregister");
}

#[test]
fn the_free_functions_read_and_remove_what_they_registered() {
    let _guard = reset();
    ignite_core::register_runtime(books("compat-read")).expect("register");

    assert!(ignite_core::runtime_resource("compat-read").is_some());
    assert!(ignite_core::runtime_resources()
        .iter()
        .any(|registered| registered.slug() == "compat-read"));

    ignite_core::unregister_runtime("compat-read").expect("unregister");
    assert!(ignite_core::runtime_resource("compat-read").is_none());
    assert!(
        matches!(
            ignite_core::unregister_runtime("compat-read"),
            Err(RuntimeError::NotRegistered(_))
        ),
        "a slug that is not registered is refused"
    );
}

#[test]
fn a_slug_reserved_by_the_free_function_refuses_a_runtime_resource() {
    let _guard = reset();
    ignite_core::reserve_slugs(&["compat-reserved"]).expect("reserve");

    assert!(
        matches!(
            ignite_core::register_runtime(books("compat-reserved")),
            Err(RuntimeError::SlugTaken(_))
        ),
        "a reserved slug cannot be taken by a runtime resource"
    );
}

#[test]
fn a_policy_registered_by_the_free_function_is_seen_by_a_panel_with_no_handle() {
    let _guard = reset();
    ignite_core::register_runtime(books("compat-policy")).expect("register");
    ignite_core::register_policy("compat-policy", Closed);

    let client = signed_in_with_default_app(|ignite| ignite);
    assert!(
        registries_of(&client).policy("compat-policy").is_some(),
        "the panel built with no handle decides with the policy the free function registered"
    );
    assert!(ignite_core::policy("compat-policy").is_some());

    assert!(ignite_core::unregister_policy("compat-policy"));
    assert!(!ignite_core::unregister_policy("compat-policy"));
    assert!(ignite_core::policy("compat-policy").is_none());
    ignite_core::unregister_runtime("compat-policy").expect("unregister");
}

#[test]
fn the_editor_script_and_media_library_registered_by_the_free_functions_are_read_back() {
    let _guard = reset();
    ignite_core::register_editor("/vendor/editor/init.js");
    ignite_core::register_media_library(Library);

    assert_eq!(
        ignite_core::editor_script().as_deref(),
        Some("/vendor/editor/init.js")
    );
    assert!(ignite_core::media_library().is_some());
}

#[test]
fn register_runtime_permissions_keeps_its_two_argument_form() {
    let _guard = reset();
    let t = test_db();
    ignite_core::register_runtime(books("compat-perms")).expect("register");

    t.run(ignite_panel::register_runtime_permissions(
        &t.db,
        "compat-perms",
    ))
    .expect("a registered runtime resource gets its permission rows");
    assert!(
        t.run(ignite_panel::register_runtime_permissions(
            &t.db,
            "compat-not-registered"
        ))
        .is_err(),
        "a slug that is not registered is refused, and no rows are made for it"
    );

    ignite_core::unregister_runtime("compat-perms").expect("unregister");
}
