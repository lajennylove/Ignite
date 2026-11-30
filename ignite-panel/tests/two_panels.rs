//! Two admin panels in one process keep their own registries. A runtime resource, a reserved
//! slug and a policy registered on one app are not seen by the other, the same slug can be
//! registered on both, and both panels serve at once. Runs against the test database.

mod common;

use common::*;
use ignite_core::{Database, ListQuery, Page, Row, RuntimeData, RuntimeFuture, RuntimeResource};
use rocket::http::Status;

/// The data of a runtime resource that holds no rows: these tests only ask which panel serves
/// a slug.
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

#[test]
fn a_runtime_resource_is_served_only_by_the_panel_it_was_registered_on() {
    let _guard = reset();
    let first = signed_in_with_registries(ignite_core::Registries::new(), |ignite| ignite);
    let second = signed_in_with_registries(ignite_core::Registries::new(), |ignite| ignite);

    registries_of(&first)
        .register_runtime(books("only-first"))
        .expect("register on the first panel");

    assert_eq!(
        first.get("/admin/only-first").dispatch().status(),
        Status::Ok,
        "the panel it was registered on serves it"
    );
    assert_eq!(
        second.get("/admin/only-first").dispatch().status(),
        Status::NotFound,
        "the other panel does not"
    );
}

#[test]
fn the_same_slug_registers_on_both_panels_and_each_keeps_its_own() {
    let _guard = reset();
    let first = signed_in_with_registries(ignite_core::Registries::new(), |ignite| ignite);
    let second = signed_in_with_registries(ignite_core::Registries::new(), |ignite| ignite);

    registries_of(&first)
        .register_runtime(books("shared"))
        .expect("first");
    registries_of(&second)
        .register_runtime(books("shared"))
        .expect("the second panel does not refuse a slug the first one uses");

    assert_eq!(first.get("/admin/shared").dispatch().status(), Status::Ok);
    assert_eq!(second.get("/admin/shared").dispatch().status(), Status::Ok);

    registries_of(&first)
        .unregister_runtime("shared")
        .expect("unregister on the first panel");
    assert_eq!(
        first.get("/admin/shared").dispatch().status(),
        Status::NotFound
    );
    assert_eq!(
        second.get("/admin/shared").dispatch().status(),
        Status::Ok,
        "removing it from one panel leaves the other"
    );
}

#[test]
fn a_slug_reserved_on_one_panel_is_free_on_the_other() {
    let _guard = reset();
    let first = signed_in_with_registries(ignite_core::Registries::new(), |ignite| ignite);
    let second = signed_in_with_registries(ignite_core::Registries::new(), |ignite| ignite);

    registries_of(&first)
        .reserve_slugs(&["reserved-here"])
        .expect("reserve on the first panel");

    assert!(
        registries_of(&first)
            .register_runtime(books("reserved-here"))
            .is_err(),
        "the first panel refuses the slug it reserved"
    );
    registries_of(&second)
        .register_runtime(books("reserved-here"))
        .expect("the second panel does not share the reservation");
}

#[test]
fn two_panels_serve_together_and_their_registries_are_distinct() {
    let _guard = reset();
    let first = signed_in_with_registries(ignite_core::Registries::new(), |ignite| ignite);
    let second = signed_in_with_registries(ignite_core::Registries::new(), |ignite| ignite);

    assert!(
        !registries_of(&first).same_app(&registries_of(&second)),
        "each app has its own registries"
    );
    assert!(
        registries_of(&first).same_app(&registries_of(&first).clone()),
        "a clone of a panel's handle is the same app"
    );

    registries_of(&first)
        .register_runtime(books("together-first"))
        .expect("first");
    registries_of(&second)
        .register_runtime(books("together-second"))
        .expect("second");

    // Requests to both panels in turn, as two live apps would take them.
    for _ in 0..3 {
        assert_eq!(
            first.get("/admin/together-first").dispatch().status(),
            Status::Ok
        );
        assert_eq!(
            second.get("/admin/together-second").dispatch().status(),
            Status::Ok
        );
        assert_eq!(
            first.get("/admin/together-second").dispatch().status(),
            Status::NotFound
        );
        assert_eq!(
            second.get("/admin/together-first").dispatch().status(),
            Status::NotFound
        );
    }
}
