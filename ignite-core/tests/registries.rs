//! Each app's registries are its own: a policy, a media library and an editor script that one
//! `Registries` holds are not seen by another, and a clone is the same app.

use ignite_core::{Database, MediaItem, MediaLibrary, Policy, Registries, RuntimeFuture};

/// A policy that uses the default answers. It only needs to exist.
struct Open;

impl Policy for Open {}

/// A media library that holds nothing.
struct Shelf;

impl MediaLibrary for Shelf {
    fn find<'a>(&'a self, _db: &'a Database, _ids: &'a [i64]) -> RuntimeFuture<'a, Vec<MediaItem>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

#[test]
fn two_registries_do_not_share_policies_media_or_the_editor() {
    let (a, b) = (Registries::new(), Registries::new());
    a.register_policy("books", Open);
    a.register_media_library(Shelf);
    a.register_editor("/vendor/editor/init.js");

    assert!(a.policy("books").is_some());
    assert!(b.policy("books").is_none());
    assert!(a.media_library().is_some());
    assert!(b.media_library().is_none());
    assert_eq!(a.editor_script().as_deref(), Some("/vendor/editor/init.js"));
    assert_eq!(b.editor_script(), None);
}

#[test]
fn a_clone_is_the_same_app_and_a_new_registries_is_not() {
    let a = Registries::new();
    let clone = a.clone();
    let other = Registries::new();
    assert!(a.same_app(&clone));
    assert!(!a.same_app(&other));

    clone.register_editor("/shared.js");
    assert_eq!(a.editor_script().as_deref(), Some("/shared.js"));
    assert_eq!(other.editor_script(), None);
}
