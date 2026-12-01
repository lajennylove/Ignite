# Changelog

All notable changes to Ignite are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.7.4] - 2026-12-01

### Added
- Repeater rules per record, as Filament's `addable(fn)`, `deletable(fn)` and `reorderable(fn)`
  (https://filamentphp.com/docs/4.x/forms/repeater, "Preventing repeater items from being
  added, deleted or reordered"): `RepeaterSettings::addable_when`, `deletable_when` and
  `reorderable_when` take a rule that runs on the form's `FormContext` (the record and the signed-in
  user) and decides that button for each record. A rule replaces the flat `addable`, `deletable`
  or `reorderable` setting.
- `RepeaterSettings::resolved(&FormContext)` and `Repeaters::resolved(&FormContext)` turn the rules
  into flat settings for one form.

### Changed
- The panel resolves the repeater settings for each form. It hides the add, delete and move
  buttons that a rule turns off on that record. The server does not apply the same add, delete or
  move, so a crafted request cannot use a button the rule hides.

## [0.7.3] - 2026-11-29

### Added
- `ignite_core::Registries`, the set of runtime resources, reserved slugs, policies, the editor
  script and the media library that an app uses. `Registries::new()` makes a separate set, and
  `Registries::default_app()` is the shared set that the free functions and `Ignite::new()` use.
  Two panels built with two `Registries::new()` sets keep their runtime resources apart, so tests
  can run several panels in one process.
- `Ignite::with_registries(registries)` builds a panel for an app's own `Registries`, and
  `Ignite::registries()` returns the set an app is built with.
- `ignite_panel::register_runtime_permissions_in(&db, &registries, slug)`, the
  `register_runtime_permissions` for an app with its own `Registries`.

### Changed
- The free functions (`register_runtime`, `unregister_runtime`, `runtime_resource`,
  `runtime_resources`, `reserve_slugs`, `register_policy`, `unregister_policy`, `policy`,
  `register_media_library`, `media_library`, `register_editor` and `editor_script`) are unchanged
  and act on the shared default registries, so code written for 0.7.1 keeps working. `Ignite::new()`
  also keeps the shared default registries.

## [0.7.1] - 2026-11-28

### Added
- Bulk actions on list screens, as Filament's `BulkAction` in `toolbarActions()`
  (https://filamentphp.com/docs/4.x/tables/actions, "Bulk actions") and WordPress's "Bulk actions"
  select: `RuntimeResource::bulk_action(BulkAction::make(name))`, `IgniteResource::bulk_actions` and
  `#[ignite(bulk_actions = path)]`. A `BulkAction` has `label`, `authorize(ActionAbility)`,
  `hidden` and `visible` rules per record, an `action` run for each selected record (the same
  handler as a row action), and `success_notification_title`, where `:count` is the number of
  records. A list that declares bulk actions shows a checkbox column with a select-all box and a
  select of the actions with an Apply button above the table; the form posts to
  `{mount}/{slug}/bulk`. The panel checks the ability on the resource, then each record's query,
  policy and rule, and a refused record is reported ("2 of 4 records processed.") while the others
  still run. A list with no bulk actions renders as before.
- Default values on the create form, as Filament's `default()`
  (https://filamentphp.com/docs/4.x/forms/overview, "Setting the default value of a field":
  "defaults are used on the Create page, not the Edit page"): `FieldConditions::default_value(field,
  value)` takes a literal (`"draft"`, `true`, a JSON list for a checkbox list or a repeater) and
  `FieldConditions::default_with(field, |form| ...)` computes one from the create form's state
  (the user and the fields before it, as Filament's `$get`); `RuntimeResource::default_value` and
  `default_with` set them on a runtime resource, and a static resource returns them from
  `IgniteResource::conditions()`. The create form, and a dashboard form widget, show the default
  (a select's option chosen, a checkbox ticked); a create whose request does not send the field
  saves the default, as Laravel's `$request->input('name', $default)`
  (https://laravel.com/docs/12.x/requests#retrieving-an-input-value). A field sent blank stays
  blank, and an unticked checkbox sends nothing, so it saves `false` whatever its default. The
  edit form always shows the stored value. `FieldConditions::default_form`, `with_defaults` and
  `has_default` are what the panel calls. A field with no default renders and saves as before.
- Conditions on the sub-fields of a repeater row, a flexible content block or a group, as
  Filament's `visible(fn (Get $get) => ...)` inside a repeater, whose `$get` is scoped to the item
  and reaches the form with `$get('../../name')` (https://filamentphp.com/docs/4.x/forms/repeater),
  and as Laravel's `sometimes('channels.*.address', ..., fn ($input, $item) => ...)`
  (https://laravel.com/docs/12.x/validation#complex-conditional-array-validation): `visible`,
  `hidden`, `visible_on` and `hidden_on` take the sub-field's path without row numbers, such as
  `"fields.choices"` (a block's sub-field adds the block: `"content.hero.style"`). The rule runs
  once per row with `FormContext::row`, whose `get` and `checked` read the row's own values and
  `"../../name"` the values around it. A sub-field hidden in its row is not rendered, not
  checked (a required one included) and not saved: it is left out of the row's JSON whatever
  the request sends, as a hidden field is. Make the sibling `live("fields.type")` so a change
  shows the row again. New: `FieldConditions::hidden_sub_fields`,
  `structure::without_sub_fields` and `structure::with_hidden_sub_fields` (the panel runs a
  resource's validation inside it, so its value checks skip the hidden sub-fields).
- Sidebar, opt-in: a navigation entry listed under several parents.
  `IgniteResource::NAVIGATION_PARENT_ITEMS`, the derive's `navigation_parent_items = ["posts",
  "pages"]` and `RuntimeResource::navigation_parent_items([...])` list a resource under each of
  these parents that the sidebar shows, as a WordPress taxonomy's screen is listed under every
  post type it is attached to. Filament takes one `$navigationParentItem`
  (https://filamentphp.com/docs/4.x/navigation/overview#grouping-navigation-items-under-other-items),
  so this is Ignite's addition; it keeps Filament's rule that the parents are in the entry's
  group. The parents are `navigation_parent_item` first, then these, each once. On the
  resource's own page its link is the current page under its first shown parent only.
  `ignite_core::navigation_parents` joins the two. `navigation_parent_item` works as before.
- Sidebar, opt-in: `IgniteResource::SHOULD_REGISTER_NAVIGATION`, the derive's
  `should_register_navigation = false` and `RuntimeResource::should_register_navigation(false)`
  leave a resource out of the sidebar, as Filament's `$shouldRegisterNavigation`
  (https://filamentphp.com/docs/4.x/navigation/overview#disabling-resource-or-page-navigation-items)
  and WordPress's `show_in_menu => false`. An entry none of whose parents is shown is not listed
  (as a child whose parent is missing never was), so hiding a post type hides the taxonomies
  listed only under it. The pages still answer: guard them with the resource's policy.
- `RuntimeResource` has the public fields `navigation_parent_items` and
  `should_register_navigation`.

### Changed
- **Behaviour change (only for a resource that already declared one):** a `visible` or
  `hidden` condition keyed by a dotted path was ignored until now; it now applies to that
  sub-field in each row, as above. Conditions keyed by a field name work as before.
- `orbit-orm` 0.4.1.
- **Behaviour change:** the admin panel runs on SQLite and PostgreSQL as well as MySQL and
  MariaDB, as Laravel runs one app on each (https://laravel.com/docs/12.x/database). Until now
  the panel was supported on MySQL and MariaDB only: its runtime queries (role grants, the
  sign-in throttle, sign-in on PostgreSQL, reset links and pictures on PostgreSQL) failed on the
  other databases, so the panel could not be used there. That restriction is removed. Build `ignite-panel` with the `sqlite` or
  `postgres` feature and set `DATABASE_URL` to a `sqlite://` or `postgres://` URL. On MySQL and
  MariaDB the panel runs the same SQL as before.
- Giving a role, granting a permission and registering the permissions use Laravel's
  `insertOrIgnore` (https://laravel.com/docs/12.x/queries#inserts) for the connected database:
  `INSERT IGNORE` on MySQL and MariaDB, `INSERT OR IGNORE` on SQLite and `ON CONFLICT DO
  NOTHING` on PostgreSQL. Registering a permission keeps its `ON DUPLICATE KEY UPDATE` on MySQL
  and MariaDB.
- The sign-in throttle counts a failure with Laravel's `upsert`
  (https://laravel.com/docs/12.x/queries#upserts): `ON DUPLICATE KEY UPDATE` on MySQL and
  MariaDB, `ON CONFLICT (throttle_key) DO UPDATE` on SQLite and PostgreSQL.
- A reset link and a profile picture replace the earlier row with `REPLACE INTO` on MySQL,
  MariaDB and SQLite, as before, and with an upsert on PostgreSQL, which has no `REPLACE`.
- The locks that keep the last enabled super-admin come from Orbit's `for_update`, which writes
  `FOR UPDATE` on MySQL, MariaDB and PostgreSQL and nothing on SQLite (it has no row locks), as
  Laravel's `lockForUpdate` does.
- The Roles screen's search ignores case on every database (`ILIKE` on PostgreSQL) and matches
  `%` and `_` literally on SQLite too (`ESCAPE '\'`).

### Fixed
- Signing in on PostgreSQL: the session row is inserted without reading back an integer id,
  which PostgreSQL could not cast from the session's text id.

### Tests
- `tests/databases.rs`: on MySQL or MariaDB (`DATABASE_URL`), PostgreSQL
  (`IGNITE_TEST_POSTGRES_URL`) and SQLite (`IGNITE_TEST_SQLITE_URL`), the panel mounts twice,
  registers each permission once, creates a user, gives a role and a permission twice without a
  duplicate, counts failed sign-ins, signs in, searches the Roles screen, adds a user on the
  Users screen, saves a picture twice and sends two reset links.
- `tests/row_conditions.rs`: two repeater rows with different values show different
  sub-fields, a live change shows the sub-field, a hidden sub-field is neither checked nor
  saved (even when sent), and a shown one is still required.
- `tests/navigation_parents.rs`: a multi-parent entry renders under each parent in order, is
  current under its first parent only, an entry left out of the sidebar keeps its page, an
  entry whose parents are all hidden is absent, and the derive sets the new constants. The
  existing navigation snapshots are unchanged.
- `tests/migrations.rs`: `ignite user create` and `ignite user role add` (twice) now run on
  every database after the migrations, not on MySQL only.

## [0.6.8] - 2026-11-28


### Added
- The panel's 404 page inside the panel's layout, as Laravel's custom HTTP error page
  (`resources/views/errors/404.blade.php`) rendered in the app's layout: a request under the
  panel's mount path that finds nothing (a path no route matches, a resource slug that does not
  exist, or the edit page of a record that is not there) answers 404 with the new view
  `ignite::not_found`, in the admin theme of the request: the navigation and the top bar for a
  signed-in user, the title "Not Found", the message "The page you are looking for could not be
  found." and the link "Go to the dashboard". A signed-out visitor gets the page without the
  navigation. `Ignite::not_found(NotFound)` sets the title, the message, the link's label and the
  app's own view (`NotFound::make().title(..).message(..).link_label(..).view(..)`); every value
  is escaped. The catcher is registered at the mount path only, so the app's public 404 (its own
  catcher, or Rocket's) does not change. A one-segment path such as `/admin/unknown` is a
  resource's list, so a visitor is still sent to the sign-in page there.
- Profile fields whose values the app keeps itself, as the components a Filament app adds to its
  `EditProfile` form beside `getNameFormComponent()` and `getEmailFormComponent()`:
  `Ignite::profile_fields(ProfileFields)`, with `ProfileFields::make()`, `field(FieldDef)`,
  `load(|db, user| ...)` (the values for the signed-in user, as a `Row`), `save(|db, user,
  values| ...)` (the validated values; `Ok(Err(ValidationError))` refuses with field messages)
  and `options(|db, user, field| ...)` (the choices of a lookup). The fields render in "Your
  details" after the name, the email and the `profile_field`s, with the panel's field markup,
  and "Save details" checks them with the others (the checks of a runtime resource's edit form,
  a lookup against its choices, a media id against the media library): each message shows under
  its field with 422 and the typed values kept, and nothing is saved until every field passes.
  The app's save runs before the name and the email are stored, and the page says "Profile
  saved.". Each call adds a group with its own callbacks.
- The app's own picture field, as a Filament app's avatar component and
  `HasAvatar::getFilamentAvatarUrl()`: `Ignite::profile_picture(ProfilePicture)`, with
  `ProfilePicture::make(FieldDef)`, `load`, `save`, `options` and `avatar_url(|db, user| ...)`.
  The "Picture" card shows the field (a URL field, or an image field with the media library's
  picker) in its own form, posted to the new route `POST {mount}/profile/picture`, with "Save
  picture", in place of the upload and remove forms; a save says "Picture saved." and a refused
  value shows under the field with 422. The URL `avatar_url` gives shows in the top bar and the
  card on every page, in place of an uploaded picture (`AdminUser::avatar_url()`). The upload
  stays the default, and the profile's markup does not change without these calls (the theme
  snapshots are unchanged).
- `ignite_core::validate_fields_for_update(fields, form)`: the checks of a runtime resource's
  edit form for fields that are not a resource's, which the profile's app fields use.


- A brand logo for dark mode, as Filament's `darkModeBrandLogo()`:
  `Ignite::dark_mode_brand_logo(url)`. In dark mode it replaces the `brand_logo` (or the brand
  name) in the navigation and the sign-in bar, at the `brand_logo_height`; in light mode the
  default logo shows. Both are in the page, so the theme switch changes the logo without a
  reload: the `ignite` theme wraps the light logo in `ig-logo-light` and gives the dark one
  `ig-logo-dark`, and the panel's stylesheet hides the one that does not match the page's
  `data-theme`. The brand has the theme values `has_dark_logo` and `dark_logo`. Without a dark
  logo, the markup does not change.
- Where a runtime resource's successful save goes, as Filament's `getRedirectUrl()` and the
  panel's `resourceCreatePageRedirect()` and `resourceEditPageRedirect()`:
  `RuntimeResource::redirect_after_create(RedirectAfter)` and
  `RuntimeResource::redirect_after_update(RedirectAfter)`, with `ignite_core::RedirectAfter`
  (`Edit`, `List`). `Edit` is Filament's default: after a create, the new record's edit page
  (the list for a user who may not edit it, or when the data gives back no key); after an
  update, the same edit page; both with the flash message. `List` goes to the list page. A
  resource that sets neither goes to the list, as in 0.6.7, so existing apps do not change; a
  dashboard form widget still comes back to the dashboard.

### Changed
- **Breaking:** a 404 under the panel's mount path renders the panel's 404 page (see above)
  instead of the app's 404 catcher or Rocket's default page. An app that registered its own 404
  catcher at the panel's mount path must remove it, because Rocket refuses two catchers for one
  status and base; its catcher at `/` still answers every other path.


- **Breaking:** `RuntimeResource` has the new public fields `redirect_after_create` and
  `redirect_after_update` (`Option<RedirectAfter>`, `None` by default), so code that builds it
  with a struct literal must set them; `RuntimeResource::new` sets them.

- **Breaking:** a form widget (`FormWidget`) whose save the resource refuses shows its
  validation messages on the dashboard, under the widget's fields and with the typed values
  kept, with the status 422, as a Filament widget's form shows its errors in place; before, the
  resource's create page showed them. The widget's form sends `_widget`, its place among the
  dashboard's widgets, so the messages go to the widget that was sent (a form without it, or
  with an unknown one, shows them on the resource's first form widget). The theme value
  `widget_key` of each widget is that place. A resource's own create form is unchanged.

## [0.6.7] - 2026-11-27

### Added

- The light and dark switch per admin theme, as Filament's panel `darkMode(false)` and
  `themeSwitcher(false)`: `AdminTheme::dark_mode()` (default `true`; `false` renders the
  theme's pages light, whatever the user chose in another theme, and hides the switch),
  `AdminTheme::theme_switcher()` (default `dark_mode()`; `false` hides the top bar's switch and
  keeps the dark mode) and `AdminTheme::theme_switcher_note()`, the profile's line about the
  switch under "Admin theme" (default `DEFAULT_THEME_SWITCHER_NOTE` while the switch shows,
  none otherwise), so a theme without a dark mode, such as a WordPress-like one, needs no copy
  of the profile page. The page values `theme_switcher` (every page) and
  `has_theme_switcher_note` with `theme_switcher_note` (the profile). Existing themes do not
  change.
- Dashboard widgets that render their own view, as Filament's custom widgets: a list widget,
  `ignite_core::ListWidget` (`make(title)`, `rows(|db, user| ...)`, `rows_from(data, query,
  map)` to take the rows from a `RuntimeData`'s `list_for`, `empty_state(text)` and
  `can_view(rule)`), whose rows are `ListWidgetRow` (`make(label)`, `value`, `url`), for
  WordPress's "Activity" and "Recently Published"; and a form widget, `ignite_core::FormWidget`
  (`make(title, slug)`, `fields([...])`, `hidden(name, value)`, `submit_label`), whose form
  takes the resource's fields and posts to its create route, for WordPress's "Quick Draft".
  `Ignite::list_widget` and `Ignite::form_widget` add them; they show after the stat cards, in
  the order they were added. The `ignite` theme renders them with `partials.widgets.list` and
  `partials.widgets.form`, escaping every value; a link that is not a path or an `http(s)` URL
  is not linked (`ignite_core::widget::safe_url`). A form widget shows only to a user who may
  create a record of its resource. The dashboard has the theme values `has_widgets` and
  `widgets`.
- A resource's create form comes back to the dashboard after its save when it sends
  `_back` set to the panel's mount (the form widget does); any other `_back` is ignored.

- Users and Roles screens, as WordPress's Users screens and a Filament `UserResource` with
  Filament Shield's roles: `Ignite::user_management()`, and `ignite_panel::screens`
  (`users_resource()`, `roles_resource()`, `UsersData`, `RolesData`, `USERS_SLUG`,
  `ROLES_SLUG`, `STATUS_ACTIVE`, `STATUS_DISABLED`). The Users list has the name, email, roles
  and status, a search, a view per role (`?tab=<role>`), and Disable, Enable and Delete row
  actions; add a user with a name, email, password (at least 8 characters) and roles; edit
  one, a blank password keeping the stored one. The Roles screen lists, creates, edits
  (name and abilities) and deletes roles. Nobody disables or deletes their own account there,
  only a super-admin gives or changes `super-admin`, and the last enabled super-admin keeps
  it. An app extends a screen with the `RuntimeResource` builder, or replaces it with its own
  resource at `users` or `roles`.
- `Ignite::runtime_resource(RuntimeResource)`: a resource defined by data that is part of the
  panel from its start, as `resource` adds a static one; `RegisteredResource::new` checks a
  definition without registering it.
- Roles an app declares, as WordPress's `add_role`: `ignite_panel::Role` (`make(name)`,
  `label`, `ability`, `abilities`) and `Ignite::role(Role)`; each is created once with its
  abilities when the app starts, and keeps the abilities the Roles screen gives it.
  `Ignite::abilities([...])` registers the app's own abilities as permissions.
  `ignite_panel::role_label(name)`.
- Role functions in `ignite_panel::authz`: `roles`, `permissions`, `role_permissions`,
  `revoke_permission`, `sync_role_permissions`, `rename_role`, `delete_role`, `roles_of`,
  `sync_user_roles` and `valid_role_name`.
- `AdminUser::authorize(ability)`, 403 when the user may not, as Laravel's
  `Gate::authorize()`, and `NavigationItem::ability(name)`, which lists the item only for the
  users who may.
- `RuntimeData::tabs_for(db, user)`, tabs computed on each list request as Filament's
  `getTabs()` (default: the resource's tabs), and `RuntimeData::validate_form(form,
  operation)`, rules on the submitted form beside the fields' checks (default: none).
- `users::create_user_with_hash`, `create_user` with a password already hashed.
- A repeater edited as rows of sub-fields on a resource's form, as Filament's `Repeater`, in
  place of its JSON textarea: each sub-field input is named after its row
  (`members[0][name]`), the panel builds the field's JSON list from them
  (`ignite_core::structure::structured_input`), and the stored value is unchanged, a JSON
  list of row objects. Add, Delete, Move up and Move down buttons send the form to its live
  URL and show it again without saving (`structure::apply_operation`); the form script does
  it in place, and without the script the browser shows the page the button returns.
  `RepeaterSettings` (`min_items`, `max_items`, `item_label`, `add_action_label`, `addable`,
  `deletable`, `reorderable`), set with `RuntimeResource::repeater(path, settings)` or
  `IgniteResource::repeaters()` (`Repeaters`), keyed by the path of names (`members`, or
  `groups.rules` for a repeater inside a repeater). A sub-field's error is also keyed by its
  dotted path (`members.0.name`), as Laravel keys nested errors, and shows under the row's
  input; the repeater keeps its "Row 2: ..." message. Fewer or more rows than the settings
  allow are refused with "<label> must have at least <n> items." and "<label> must not have
  more than <n> items.". `Field::check_value_in` checks a static field with the settings.
  The profile and the dashboard form widget still edit a repeater as JSON.
- A group (and a clone) edited as a labelled, bordered block of its sub-fields on a resource's
  form, as ACF's group field and Filament's `Fieldset`, in place of its JSON textarea: each
  input is named after the group (`seo[title]`, or `faqs[0][answer][body]` inside a repeater
  row), the stored value is unchanged, one JSON object, and a sub-field's error shows under
  its input (`seo.title`). A repeater and a group nest in each other.
- Flexible content edited as rows that each take one block, as Filament's `Builder`, on the
  repeater's rows, buttons and settings: its add button opens a picker of the blocks
  (`add:<path>:<block>`), each row sends its block as `content[0][type]` and its values as
  `content[0][data][...]`, and the stored value is unchanged (`{"type": ..., "data": {...}}`
  per row, as Filament stores a builder). A block's row is labelled by the block's label. The
  settings path of a block's sub-field names the block (`content.gallery.items`).
- Tabs in a form layout, as Filament's `Tabs` schema component: `ignite_core::Tabs`
  (`make(label)`, `tabs([...])`, `active_tab(n)` from 1 as `activeTab()`, `column_span`,
  `column_span_full`) of `ignite_core::layout::Tab` (`make(label)`, `schema([...])` of fields,
  sections and groups). The tabs are one card with a tab list of the app's labels and one
  panel per tab; the first tab is open, the form script switches them, and every tab's fields
  are sent with the form. A tab whose fields the conditions all hide is left out; tabs inside
  a tab show their fields in place.
- A checkbox list, as Filament's `CheckboxList` (ACF's checkbox field, Mission Control's gap
  M1): `FieldKind::CheckboxList(&[(value, label)])` and `FieldKindDef::CheckboxList(Vec<...>)`,
  rendered as one checkbox per choice (`partials/fields/checkbox_list`). The value is a JSON
  list of the ticked values, as Filament stores it; a value that is not a choice is refused
  with "Choose one of the options."; nothing ticked is blank. With no choices of its own the
  list loads them each time the form is shown (`loads_options()`), through `options` and
  `options_for`, as Filament's `options(fn () => ...)`, and the panel checks the ticked values
  against them. It also works inside a repeater row (`screens[0][hide][]`).
- Dependent options, as Filament's dependent select (`options(fn (Get $get) => ...)` with the
  controlling field `live()`): `RuntimeData::options_with(db, user, field, state)`, the
  choices of the field at the path `field` (`city`, `rules.value`, `content.hero.style`) for
  the values around it (`state`: the form's fields, or the row's values for a sub-field, as
  `$get` reads siblings). The default is `options_for`. The panel calls it when it shows the
  form, again when a live field changes (`RuntimeResource::live("rules.param")` marks a
  sub-field live), and when it checks a save, so a value the current values leave out is
  refused ("Choose one of the options.", under the sub-field's input for a row). A lookup,
  post object, relationship, taxonomy, user or loaded checkbox list inside a repeater, group
  or flexible content now loads its choices per row and is checked against them.
- Read-only records, as Filament's View page (a disabled form with the record's data):
  `RuntimeResource::read_only_when(|form| ...)` makes the records for which the rule holds
  read-only for the signed-in user (given the edit form's `FormContext`: record, user, stored
  values), and `read_only_notice(|form| ...)` gives the line their form shows. The edit form
  of such a record has the heading "View <Singular> #<id>", its inputs in a disabled
  fieldset, no Save and a "Back" link; the list's button says "View"; its save and its live
  URL answer 403 Forbidden. `ignite_core::FormRule` and `FormNotice` are the rules' types.
- String record keys, as Filament's `$recordRouteKeyName`:
  `RuntimeResource::record_route_key_name("key")` addresses each record in the panel's URLs
  (edit, save, live form, delete, row actions) by that row key instead of the numeric `id`,
  percent-encoded as one path segment, and `RuntimeData::find_by_key_for`,
  `try_update_by_key_for` and `delete_by_key_for` find, update and delete by it (the defaults
  parse the key as an id and call the id methods, so existing data layers are unchanged). A
  row action's handler is given the row's numeric `id`, or 0 when it has none.
- Disabled fields, as Filament's `disabled()` and `disabledOn('edit')`:
  `FieldConditions::disabled(field, rule)`, `disabled_on(field, operations)` and
  `is_disabled`, with the same `RuntimeResource` builders. A disabled field shows its value
  in a disabled fieldset and, as in Filament, is not saved, whatever a request sends: such as
  a post type's key, set on create and locked after the first save.
- Runtime abilities that gate a whole resource, as a Filament resource policy checking the
  permission it chooses and `canAccess()`: `ignite_core::ResourceAction` (`ViewAny`, `View`,
  `Create`, `Update`, `Delete`), `RuntimeResource::ability(action, name)` (such as a post
  type's `edit_books` and `delete_books`, in place of `<slug>.<action>`) and
  `RuntimeResource::access_ability(name)` (such as `manage_options`, needed beside each
  action's own). They gate the navigation entry, the list, the forms, the saves and the
  deletes; a `Policy` still decides each record. `RegisteredResource::ability_for`,
  `access_ability`, `required_abilities` and `ability_names`. A runtime resource registered
  while the app runs gets its abilities as permissions on the next signed-in request (or at
  once with `register_runtime_permissions`), so the Roles screen lists them without a restart,
  and `ignite_panel::register_abilities(db, names)` registers others at run time, as
  `Ignite::abilities` does at start.

### Changed

- A form's tabs (Added) are links (`<a role="tab">`), so a read-only form's disabled fieldset
  leaves them working. The list's Edit button and the form's Cancel link read their labels
  from the page values `row.edit_label` and `cancel_label`; their text is unchanged.
- A repeater, group, flexible content or clone on a resource form renders as sub-fields (see Added), so its
  markup changed; a form
  with one loads the form script and `form.css`. A structured value's nested errors are all
  checked and recorded, not only the first. A `name[key]` form key is now also kept as sent,
  beside the object the panel builds under `name`.
- A runtime resource that names its abilities no longer gets the `<slug>.<action>`
  permissions it does not use; the others keep theirs. `register_runtime_permissions`
  registers the abilities the resource names.
- **Breaking:** `ignite_core::FieldKind` and `FieldKindDef` have the new variant
  `CheckboxList`, so an exhaustive `match` on them must handle it.
- **Breaking:** `ignite_core::Component` has the new variant `Tabs`, so an exhaustive
  `match` on it must handle it.
- **Breaking:** `ignite_panel::authz::AuthzError` has the new variants `SuperAdminRole` and
  `InvalidRoleName`, so an exhaustive `match` on it must handle them.
- The panel's checks are unchanged: each action needs the `<slug>.<action>` ability of one of
  the user's roles and the resource's policy, and `super-admin` passes every check; the roles
  an app declares and the Roles screen now set those abilities.
- The 0.6.6 stat cards are unchanged. The empty dashboard's "Nothing to show yet." is left out
  when the dashboard has list or form widgets.

## [0.6.6] - 2026-11-27

### Added

- Navigation groups that open and close, as WordPress's admin menu with its submenus: a
  navigation entry with a create link or child entries (`navigation_parent_item`) is a group, and
  a toggle beside the entry (`data-ig-nav-item-toggle`, with `aria-expanded` and
  `aria-controls`) shows or hides its links. The group of the current page starts open; the
  others render their links `hidden`, so without JavaScript only the current page's group shows
  them, as before.
- A resource's create link is part of its group: listed below the resource, before its child
  entries, and each child entry's create link follows the child. `IgniteResource`'s
  `NAVIGATION_CREATE_ITEM` (default `true`) and `NAVIGATION_CREATE_LABEL` (default
  `"Add new"`), `RuntimeResource::navigation_create_item(bool)` and
  `navigation_create_label(label)`, and the derive's `#[ignite(navigation_create_item = false)]`
  and `#[ignite(navigation_create_label = "Add New Post")]`. As before, the link is listed only
  for a user who may create a record.
- Row actions, as Filament's table actions (`recordActions()`): `ignite_core::RowAction`
  (`make(name)`, `label`, `url(template)` with `{key}` placeholders filled from the record,
  `action(handler)` for a POST, `requires_confirmation`, `modal_description`, `visible`,
  `hidden`, `visible_when(ListFilter)`, `color(BadgeColor)`, `authorize(ActionAbility)` and
  `success_notification_title`), with `ActionAbility` (`Update`, the default, or `Delete`) and
  `ActionResult` (`Ok(())`, or `Err(message)` to refuse). `IgniteResource::row_actions()`,
  `RuntimeResource::row_action` and the derive's `#[ignite(row_actions = path)]`. The list
  renders each action on the rows its rule shows it on, after Edit; a POST action is a form to
  `{mount}/{slug}/{id}/actions/{name}` with the CSRF token and a confirmation when it asks
  for one. The panel runs it only with the CSRF token, the resource's update (or delete)
  ability, the policy's answer for the record and the action's rule for the record (403
  otherwise; 419 without the token), and shows the refusal or the success message as the
  flash, back on the same list page (`_back`). A list without row actions renders as before.
- `hide_default_delete_when(ListFilter)` (`RuntimeResource` builder, `IgniteResource` method
  returning `Option<ListFilter>`, and the derive's `#[ignite(hide_default_delete_when = path)]`),
  as Filament's `DeleteAction::make()->hidden(fn ($record) => ...)`: the records that meet the
  filter show no built-in Delete button, and the panel refuses their delete (403), so a post in
  the trash offers only its row actions, such as Restore and Delete permanently, as WordPress.
- The theme values `actions` and `has_actions` on each row of the list (each action with
  `label`, `is_post`, `url`, `has_confirm`, `confirm` and `class`), and `return_url`.
- Sign-in messages for an empty field, in WordPress's wording (`wp-login.php`): "ERROR: The
  email field is empty." and "ERROR: The password field is empty.", each in its field's error
  slot (with `aria-invalid` and `aria-describedby`), with 422, keeping the email typed. As
  Laravel's login request validates them before the attempt, an empty field does not count
  against the sign-in throttle. Wrong credentials keep "The email or password is incorrect."
  The login page has the theme values `has_email_error`, `email_error`, `has_password_error`
  and `password_error`.
- Dashboard widgets, as Filament's stats overview widget: `ignite_core::Stat`
  (`Stat::make(label, value)` and `description`), the card's title being its label;
  `IgniteResource::stats(db, user)` (by default the cards of `widgets`, as before),
  `RuntimeData::stats(db, user)` (default none), and the panel's own widgets,
  `StatsOverviewWidget` (`stats(db, user)` and `can_view(user)`, as Filament's `getStats()`
  and `canView()`) passed to `Ignite::widget`, as Filament's panel `widgets()`. The dashboard
  shows the panel's cards first, then each resource's, in its grid, with the description under
  the value; a resource's cards still show only to a user who may view its records. The cards
  have the theme values `has_description` and `description`.
- Field errors from a runtime resource's data layer, as Laravel's
  `ValidationException::withMessages()`: `ignite_core::ValidationError`
  (`with_messages([(field, message), ...])`, `errors`, `into_errors`) and the `RuntimeData`
  methods `try_create_for` and `try_update_for`, which the panel now calls for a save and which
  default to `create_for` and `update_for`. Answering `Ok(Err(ValidationError))` shows the form
  again with 422, each message under its field and the typed values kept, as the resource's own
  validation does.
- The theme values `add_label`, `has_sub_items`, `sub_items`, `open`, `closed`,
  `aria_expanded` and `sub_items_id` on each entry of `nav_sections`.

### Changed

- **Breaking:** the sidebar's HTML. An entry with a create link or children is wrapped in
  `<div data-ig-nav-item>` with its toggle, and its links in a `<div id="ig-nav-items-…">`;
  the child entries of a closed group are now in the page (hidden) instead of left out; the
  sidebar has a small style and script for the toggles. A theme that overrides
  `partials.nav` keeps working: `children`, `has_add`, `add_url` and `expanded` are unchanged.
- **Breaking:** `RuntimeResource` has the new public fields `navigation_create_item`,
  `navigation_create_label`, `row_actions` and `hide_default_delete_when`, so code that builds it with a struct literal must set them.
- The empty dashboard says "Nothing to show yet." instead of the developer note "No stats
  yet. A resource shows its cards here by implementing `widgets`."
- The navigation API of 0.6.5 (`NavigationGroup`, `NavigationItem`, `navigation_parent_item`)
  works as before.

## [0.6.5] - 2026-11-26

### Added

- Navigation items of the panel's own, as Filament's panel `navigationItems()`:
  `NavigationItem::make(label)` with `group`, `sort`, `icon` and `url`, passed to
  `Ignite::navigation_items`. An item without a URL is a parent that is only a label: resources
  name it with `navigation_parent_item`, and it links to its first child by sort, as a Filament
  cluster's navigation item opens the cluster's first page. It is not listed when the user may
  see none of its children. `navigation_parent_item` works as before.
- `tab_counts_follow_search` (`IgniteResource`, `RuntimeResource` and the derive's
  `#[ignite(tab_counts_follow_search = true)]`): each tab's count is for the current search, as
  0.6.4 counted.
- `hide_empty_tabs` (`IgniteResource`, `RuntimeResource` and the derive's
  `#[ignite(hide_empty_tabs = false)]`), `true` by default.
- Badges inside another column's cell and badges on some tabs only:
  `ColumnBadges::badge_inside(column, target)` and `badge_on_tabs(column, tabs)`, and the
  `RuntimeResource` methods of the same names. The panel renders them on the server: a badge
  inside a cell follows the cell's text, its column has no column of its own, and on a tab not
  listed the badge (or the badge column, heading and cells) is not rendered.
- `FieldConditions::slug_locked_when(field, rule)` and `RuntimeResource::slug_locked_when`: on
  the edit form of a record with a stored slug, when the rule holds (such as for a published
  post), the slug input is marked `data-ignite-slug-locked` and the form script no longer fills
  it from its source. On create, on drafts and for a record without a slug, nothing changes.
- The list cell view values `has_badges` and `badges` (each with `text` and `color`), for
  themes.

### Changed

- **Breaking:** a tab's count is the number of all its rows, whatever the search, as a Filament
  tab's `badge()` counts its own query. In 0.6.4 it was the number for the current search; call
  `tab_counts_follow_search(true)` to keep that. Without a search the counts are the same.
- **Breaking:** a tab whose count is 0 is left out of the list page, except the default tab and
  the tab being shown. Filament has no such rule; call `hide_empty_tabs(false)` to render every
  tab, as 0.6.4 did.
- **Breaking:** `RuntimeResource` has the new public fields `tab_counts_follow_search` and
  `hide_empty_tabs`, so code that builds it with a struct literal must set them.
- The form script is rebuilt (`form-CkpvZ3Mw.js`) for locked slugs.

## [0.6.4] - 2026-11-26

### Added

- List tabs, as Filament's `getTabs()` on a List page: `ignite_core::Tab` (`make`, `label`,
  `filter`, `where_eq`, `where_ne`, `where_in`, `where_null`, `where_not_null`), its conditions
  as `ListFilter` (with `apply` on an Orbit query and `matches` on a row) and
  `FilterCondition`, and `active_tab`. `IgniteResource::tabs()` and `default_active_tab()`
  (default: none), `RuntimeResource::tab` and `default_active_tab`, and the derive's
  `#[ignite(tabs = path)]` and `#[ignite(default_active_tab = "key")]`. The `tab` query
  parameter chooses the tab, as Filament's `?tab=`; the first tab is the default. Each tab shows
  the number of rows it matches for the current search, as "Drafts (3)", and its link keeps
  the search and sort. The tabs are plain links, so they work without JavaScript.
- Column badges, as Filament's `badge()` and `color()` on a text column: `ColumnBadges`
  (`badge`, `badge_color`) with `BadgeColor` (`Gray`, `Info`, `Success`, `Warning`, `Danger`,
  `Primary`, the default). `IgniteResource::column_badges()`, `RuntimeResource::badge` and
  `badge_color`, and the derive's `#[ignite(badges = path)]`. A badge cell renders
  `<span class="ig-badge ig-badge-<color>">`, with its value escaped.
- A list with tabs or badges loads the panel's `list.css`; a list without them renders exactly
  as before.
- Child navigation entries, as Filament's `$navigationParentItem`:
  `IgniteResource::NAVIGATION_PARENT_ITEM`, the derive's
  `#[ignite(navigation_parent_item = "Posts")]` and `RuntimeResource::navigation_parent_item`
  name the parent entry by label or slug. A child is listed under its parent, sorted by its
  `NAVIGATION_SORT`, and shows when the parent or one of its children is the current page. As
  in Filament, the parent must be in the same group and not a child itself; a child whose
  parent is not in the sidebar is not listed. The dashboard can be a parent.
- Collapsible navigation groups, as Filament's: `NavigationGroup::make(label)` with
  `collapsible(bool)` and `collapsed(bool)`, passed to `Ignite::navigation_groups` beside
  plain labels, and `Ignite::collapsible_navigation_groups(bool)` for every group. The
  browser remembers the collapsed groups (localStorage `ignite:sidebar:collapsed_groups`, as
  Filament's), the group of the current page shows expanded, and without JavaScript every
  group is expanded. As in Filament, groups are collapsible by default;
  `collapsible_navigation_groups(false)` (or `collapsible(false)` on a group) keeps the plain
  headings of 0.6.2.
- The navigation view values `children`, `has_children`, `has_active_child` and `expanded` on
  each entry, `collapsible`, `collapsed`, `active` and `items_id` on each section, and
  `nav_collapsible`, for themes.
- Form layouts, as Filament's `Grid`, `Section`, `Group`, `columns()` and `columnSpan()`:
  `ignite_core::FormLayout` (`columns`, `schema`, `max_content_width`), `Section` (`make`,
  `description`, `schema`, `column_span`, `column_span_full`), `Group` (`make`, `column_span`,
  `column_span_full`), `Component`, `ColumnSpan` and `Width` (`ScreenTwoExtraLarge`, `Full`).
  `IgniteResource::form_layout()` (default: none), `RuntimeResource::form_layout` and its
  `form_layout` field, `RegisteredResource::form_layout`, and the derive's
  `#[ignite(form_layout = path)]`. A form with a layout loads the panel's `form.css`; a form
  without one renders exactly as before.
- `Width::Full` removes the 1536px cap of the page's content: the layout's `<main>` takes its
  width class from the `ignite_content_width` section, `max-w-[1536px]` by default.
- Slug fields, as Filament's slug example: `FieldConditions::slug_from(field, source)` and
  `RuntimeResource::slug_from`. The input is marked `data-ignite-slug-from="<source>"`.
- Unsaved changes alerts, as Filament's `unsavedChangesAlerts()`:
  `Ignite::unsaved_changes_alerts()`, off by default. The form is marked
  `data-ignite-unsaved-changes-alert`, and `data-ignite-unsaved` when it is shown again after a
  failed save. The behaviour is in the panel's new `form.js`, which a form page loads only when
  it needs it.

### Changed

- **Breaking:** `ListQuery` has a new public field, `filter`, the active tab's conditions, so
  code that builds a `ListQuery` with a struct literal must set it (`ListFilter::new()` for
  none). A hand-written `list` (or `RuntimeData::list`) of a resource with tabs must apply it;
  the panel counts a tab's rows by asking for `per_page` 0.
- **Breaking:** navigation groups are collapsible by default, as in Filament:
  `Ignite::collapsible_navigation_groups` defaults to `true`. A sidebar that should keep the
  plain group headings of 0.6.3 calls `collapsible_navigation_groups(false)` (or
  `collapsible(false)` on a `NavigationGroup`), which renders the same HTML as before.
- **Breaking:** the sidebar HTML changed. In the `ignite` theme's navigation partial, a
  collapsible group is a `<div data-ig-nav-group>` whose heading is a
  `<button data-ig-nav-toggle>` (in place of `<p class="ig-caption">`) that controls the
  group's entries (`id="{items_id}"`); a child entry is printed under its parent; and the
  collapse script follows the navigation. A theme, a stylesheet or a test that reads the
  sidebar's markup must follow it.
- `RuntimeResource` has the new public fields `navigation_parent_item`, `form_layout`, `tabs`,
  `default_active_tab` and `column_badges`.
- The `ignite` theme's layout takes the width class of its `<main>` from the
  `ignite_content_width` section; the default, `max-w-[1536px]`, renders as before.

## [0.6.3] - 2026-11-23

### Added

- "Remember me" on the sign-in page, as Laravel's: a checkbox, unticked by default. Ticked, the
  user also gets the `ignite_remember` cookie (signed, HttpOnly, 400 days, Laravel's remember
  duration of 576000 minutes) with their id and remember token. When the session has ended,
  the cookie signs the user in again with a new session. Unticked, the sign-in is unchanged.
- A new nullable `users.remember_token` column (migration
  `20261117000000_add_user_remember_token`), as Laravel's `rememberToken()`. Existing users
  keep NULL until they sign in with the box ticked.
- Signing out, signing out everywhere and a password change (the profile, the reset link and
  `ignite user password`) set a new remember token, so every remember cookie issued before
  stops working, as Laravel's `cycleRememberToken`. A disabled user is not signed in by it.
- Run `ignite migrate` (or `ignite_panel::migrate`) after upgrading, to add
  `users.remember_token`; `ignite migrate:rollback` drops it.

### Changed

- The sign-in page sends a user who is already signed in, by the session or by the remember
  cookie, to the panel's dashboard, as Laravel's `guest` middleware
  (`RedirectIfAuthenticated`). A signed-out user sees the page as before, and a sign-in attempt
  (the `POST`) is unchanged.

## [0.6.2] - 2026-11-22

### Added

- Conditional fields, as Filament's `visible()`, `hidden()`, `visibleOn()`, `hiddenOn()` and
  `live()`: `ignite_core::FieldConditions`, with the closure context `FormContext`
  (`operation()`, `record()`, `user()`, `get(name)`, `checked(name)`) and `Operation`
  (`Create`, `Edit`). `RuntimeResource` has the builder methods `visible`, `hidden`,
  `visible_on`, `hidden_on` and `live` and a `conditions` field; `IgniteResource` has
  `conditions()` (default: none), and the derive takes `#[ignite(conditions = path)]`. As in
  Filament, a field has one `hidden` and one `visible` condition, a later call replaces the
  earlier one, and the field shows when both allow it.
- A hidden field is not rendered, not checked (a required one included) and not written, on
  create and on update, so a request that sends it anyway does not change the stored value. A
  condition that reads a hidden field with `get` gets its stored value, not the one sent.
  `RegisteredResource::validate_shown` and `validate_update_shown` take the hidden fields;
  `FormInput::without` drops fields from a form.
- Live fields: the form marks each field `data-ignite-field="<name>"`, a live one also
  `data-ignite-live`, and the form `data-ignite-live-url`. When a live field changes, the
  panel's script posts the form to `POST /<slug>/new/live` or `POST /<slug>/<id>/edit/live`
  (CSRF-checked, authorized as the form), and replaces the fields with the ones the server
  renders for the new values. Nothing is saved. A field a change reveals on the edit form shows
  its stored value. The script is part of the panel's built `app.js`; no CDN.
- Release-mode admin themes: a release build renders every registered admin theme. A theme
  other than `ignite` renders through Propel's runtime renderer (`PropelView::render`, which
  renders in release builds since Propel 0.3.0), with the panel's views embedded in the binary
  and the theme's own views from `AdminTheme::view`, so the binary needs no view files on
  disk. The `ignite` theme still renders from the compiled views in a release build, with the
  same HTML as before. Propel stays at 0.3.0, the version ignite-panel already depended on: it
  is the first release whose runtime renderer works in release builds.
- Semantic icons: `ignite_panel::theme::icons` (the names `dashboard`, `post`, `page`,
  `media`, `comment`, `appearance`, `plugins`, `users`, `tools`, `settings`),
  `IGNITE_ICONS` and `ignite_icon(name)` (the `ignite` theme's Tabler icon of each name),
  `IGNITE_RESOURCE_ICON` (`ti ti-table`), and `icon_classes(theme, name)`, which resolves a
  name through a theme and falls back to its generic resource icon. Filament's navigation
  items take an icon name that the panel resolves through its icon set; in Ignite the admin
  theme resolves it.
- `AdminTheme::resource_icon()`: the theme's generic resource icon, for a resource that names
  no icon and for a name the theme does not know. Defaults to `ti ti-table`.
- A navigation entry has `icon_name` (the name, or empty) beside `icon` (the resolved classes).
- Theme stylesheets: `AdminTheme::stylesheets() -> Vec<String>` (default none), the URLs of a
  theme's own stylesheets. They load only on the pages that render in that theme, after the
  panel's CSS and before the app-wide stylesheets of `Ignite::stylesheet` (unchanged since
  0.6.1), in the `ignite_stylesheets` section, escaped in the `href`. A WordPress-like theme
  loads Dashicons this way, and the `ignite` theme does not. The pages have a new
  `admin_theme` value (`name`, `stylesheets`).
- Each user's admin theme: a signed-in user chooses their own admin theme on the profile page
  (an "Admin theme" card, shown when more than one theme is registered, with "Site default"
  first), saved by `POST {mount}/profile/admin-theme` (field `admin_theme`: a registered
  theme's name, or empty for the site default; CSRF-checked; an unknown name is refused with
  400, as the light or dark toggle refuses an unknown mode). The choice is stored in a new
  nullable `users.admin_theme` column (`VARCHAR(64)`) and applies to that user's requests only.
  The panel resolves the theme of each request from the signed-in user's choice, and falls back
  to the site default for a user with no choice, for a stored name no registered theme has, and
  on the sign-in pages. It is separate from the light or dark mode (`users.theme`, the top
  bar's toggle): changing one never changes the other.
- The migration `20261116000000_add_user_admin_theme` adds the column (and its rollback drops
  it). Run `ignite migrate` after upgrading; it is one batch with any other pending migration,
  and `ignite migrate:rollback` reverses that batch, as before.
- `AdminTheme::label()` (default: the name; `Ignite` for the `ignite` theme), shown in the
  profile's choice.
- `ignite_panel::theme`: `registered_admin_themes()`, `is_registered_admin_theme(name)`,
  `resolve_admin_theme(choice)` (the theme a stored choice renders in) and
  `with_admin_theme(name, render)` (renders an app's own view that extends
  `ignite::layouts.app` in a given theme; re-exported from the crate root with
  `registered_admin_themes` and `resolve_admin_theme`). `AdminUser::admin_theme()` (the theme
  the user's requests render in) and `AdminUser::admin_theme_choice()` (the stored name).
  `users::set_admin_theme(db, id, Option<&str>)` and `User::admin_theme`.

### Changed

- `set_admin_theme` sets the site's default admin theme, and `active_admin_theme` returns it: a
  user's own choice overrides it for that user's requests.
- **Breaking:** `users::User` has a new public field, `admin_theme`, so code that builds a
  `User` with a struct literal must set it.
- **Breaking:** a resource's icon is a name, not CSS classes. `NAVIGATION_ICON`, the derive's
  `navigation_icon` attribute and `RuntimeResource::navigation_icon` take a name that says what
  the resource is, such as `"post"`, or the app's own name for a custom post type, such as
  `"book"`. The active admin theme maps the name to its icon. The set of names is open.
- **Breaking:** `AdminTheme::icon(&self, icon: Icon) -> String` is now
  `AdminTheme::icon(&self, name: &str) -> Option<String>`: the theme returns the whole `class`
  value of the icon named `name` (such as `ti ti-pin` or `dashicons dashicons-admin-post`), or
  `None` for a name it does not know. The default maps the names to the `ignite` theme's Tabler
  icons.
- **Breaking:** the `ignite` theme's navigation partial prints `<i class="{icon} text-lg">` for
  every entry; the `<span class="..." aria-hidden="true">` of a resource's own classes is gone,
  and so are the entry's `has_icon_class` and `icon_class` values. The pages of the `ignite`
  theme render the same HTML as before for resources without an icon.

### Migration from 0.6

- **`navigation_icon` with CSS classes.** Replace the classes with the name of what the
  resource is: `navigation_icon = "dashicons dashicons-admin-post"` becomes
  `navigation_icon = "post"`, and `.navigation_icon("dashicons dashicons-sticky")` becomes,
  for example, `.navigation_icon("note")`. The derive refuses a value with a space at compile
  time and says so; a hand-written `NAVIGATION_ICON` or a runtime resource with classes shows
  the theme's generic resource icon instead. To keep a particular icon, map its name in your
  admin theme's `icon`, such as `"note" => Some("dashicons dashicons-sticky".into())`. A
  stylesheet that defined the classes (`Ignite::stylesheet`) is needed only by the theme that
  uses them: move it to that theme's `stylesheets()` (see Theme stylesheets above).
- **A theme that implemented `icon(Icon)`.** Implement `icon(&self, name: &str) ->
  Option<String>` instead: `Icon::Dashboard` is the name `dashboard`, and `Icon::Resource` is
  `resource_icon()`. Return the full class list, as the panel no longer adds `ti`.
- **`ignite_panel::theme::Icon` is removed**, with no replacement type: the names are strings.
- **The database.** Run `ignite migrate` (or `ignite_panel::migrate`) to add
  `users.admin_theme`. Nothing else changes for existing users: they get the site default.

### Removed

- **Breaking:** `ignite_panel::theme::Icon` (see the migration above).
- **Breaking:** `ThemeError::NotCompiled`. `set_admin_theme` no longer refuses a theme other
  than `ignite` in a release build. Code that matched the variant can drop that arm.

### Known limitations

- A live field sends its change on the input's `change` event (at once for a select, a
  checkbox or a radio, on leaving a text input), as Filament's `live(onBlur: true)`; there is
  no per-keystroke `live()` or `debounce`.
- Filament's `hiddenJs()` / `visibleJs()` (conditions written in JavaScript) are not provided:
  every condition runs on the server.
- The live re-render replaces the fields' markup, so an app's editor or field script must
  enhance the new inputs again; the form fires a bubbling `ignite:fields` event for that.
- A static resource whose `validate` refuses a missing field that a condition hides is a
  server error (500): make such a field optional.
- An app's own view that extends `ignite::layouts.app` renders in the site default theme unless
  the app wraps the render in `with_admin_theme(&user.admin_theme(), ...)`; the panel cannot see
  the signed-in user from an app's handler.

## [0.6.1] - 2026-11-17

### Added

- App stylesheets: `Ignite::stylesheet(url)` adds a `<link rel="stylesheet">` at the end of
  the head of every panel page, signed-in and sign-in pages, after the panel's own CSS, as
  Filament registers an app's CSS with `FilamentAsset::register`. Each call adds one, in
  order. The URL is escaped in the `href`. The links are in the compiled views, so a release
  build loads the font of a `navigation_icon` (such as Dashicons). The layout yields them in
  a new `ignite_stylesheets` section. By default there is none, and the pages are unchanged.

### Fixed

- The 0.6.0 limitation that a release build had no place for an app's own stylesheet.

## [0.6.0] - 2026-11-16

### Known limitations

- The admin panel's runtime queries (user create, update and delete, sessions and sign-in) still run on MariaDB and MySQL only, so the panel's policy tests run on MariaDB. Migrations and `migrate:status` work on SQLite, MySQL, MariaDB and PostgreSQL.
- A release build renders the compiled `ignite` layout, which has no place for an app's own
  stylesheet, so the classes of `navigation_icon` render without their font there until the
  panel has an option to add one.
- One `brand_logo` serves the sidebar and the sign-in bar, as Filament's `brandLogo` does;
  there is no dark-mode logo (`darkModeBrandLogo`) yet, and the navigation groups are
  headings, not collapsible, and have no icons or labels of their own (Filament's
  `NavigationGroup` objects).

### Added

- The acting user: `ignite_core::ActingUser`, the signed-in user (id, name, email, `can`,
  `is_super_admin`) that the panel passes to a resource's queries, as Laravel's
  `auth()->user()`. `AdminUser::acting_user` returns it to an app's own routes.
- User-aware queries, with defaults: `RuntimeData` and `IgniteResource` have `list_for`,
  `find_for`, `create_for`, `update_for`, `delete_for` and `options_for`, given the acting
  user. The panel calls them; by default each calls the method without the user. A resource
  restricts its list and records to the user in `list_for` and `find_for`, as a Filament
  resource does in `getEloquentQuery()`: a record that `find_for` does not return is 404 on
  the edit form, its save and the delete. `options_for` gives the user's choices of a select,
  and a value outside them is refused.
- Policies: the `Policy` trait (`view_any`, `view`, `create`, `update`, `delete`, given the
  database, the acting user and, for `view`, `update` and `delete`, the record), with
  `register_policy`, `unregister_policy` and `policy`, keyed by the resource's slug, for static
  and runtime resources, as Laravel's `Gate::policy`. Each method allows by default. An action
  needs the user's ability and the policy's answer, as a Filament Shield policy checks the
  permission first; a super-admin passes every policy, as Shield's super admin does. A refusal
  answers 403. The navigation, the dashboard and the New button follow `view_any` and `create`,
  and each record's Edit and Delete buttons follow `update` and `delete` for that record. A
  policy that fails answers 500. The panel has no detail page, so nothing asks `view` yet.
- Brand options on the panel, as Filament's panel: `Ignite::brand_name`, `brand_logo`,
  `brand_logo_height` and `favicon`. The name shows at the top of the sidebar and in the
  sign-in bar, and ends each page title (`Posts · <name>`); a logo shows there in place of the
  name, with the name as its alternative text, at `brand_logo_height` (default `1.5rem`, as
  Filament's); the favicon replaces Ignite's favicon and touch icon. Without them the pages
  render exactly as before: the Ignite mark beside "Ignite", and Ignite's icons.
- Navigation options, as Filament's resources and panel: `IgniteResource` has
  `NAVIGATION_GROUP`, `NAVIGATION_SORT`, `NAVIGATION_LABEL` and `NAVIGATION_ICON` (defaults
  `None`), the derive takes `#[ignite(navigation_group = "...", navigation_sort = 1,
  navigation_label = "...", navigation_icon = "...")]`, `RuntimeResource` has the fields and
  builder methods of the same names (and `RegisteredResource` the getters), and
  `Ignite::navigation_groups` orders the groups. The sidebar lists the dashboard and the
  resources without a group first, then each group under its name as a heading: the listed
  groups in order, then the others. Inside a group, resources sort by `navigation_sort`
  (lower first; none before any number), then by label. Ungrouped resources keep the order
  they were added in unless they set a sort.
- `navigation_icon` is one or more CSS classes, rendered as
  `<span class="..." aria-hidden="true"></span>` before the label in place of the admin
  theme's icon. Ignite ships no icon font: the app supplies the stylesheet.
- These options are compiled into the panel's views (every page has `brand` and
  `nav_sections`; `nav` stays, in the new order), so they work in a release build, where an
  app's copy of the views is not read.

### Changed

- The edit form's save and the delete action find the record with `find_for` before they
  write, so a record the user's query does not find, or one that does not exist, is 404 before
  the write is tried. A resource without a policy or user-aware queries behaves as before, with
  one more read on those two routes.
- The list's Edit and Delete buttons are decided per record (`row.can_update` and
  `row.can_delete` in `views/ignite/index.propel`). Without a policy they show as before.
- `RuntimeResource` has four more public fields (`navigation_label`, `navigation_group`,
  `navigation_sort`, `navigation_icon`). Code that builds it with `RuntimeResource::new` is
  unchanged; code that builds it with a struct literal adds them (`None`).
- The views read `brand` and `nav_sections`: the sidebar's and sign-in bar's brand and menu
  (`themes/ignite/partials/nav.propel` and `topbar.propel`), and each panel page fills two
  new sections of the layout, `ignite_brand_name` (the end of the title) and `ignite_favicon`
  (the new `partials/favicon.propel`). The layout itself still reads no page values: without
  these sections it prints `Ignite` and Ignite's icons, so an app's own view that extends it
  renders as before. A copy of the views made before this release (`views_dir` or
  `IGNITE_VIEWS_DIR`) still renders, without the new options.

## [0.5.0] - 2026-11-15

### Known limitations

- The admin panel's runtime queries (user create, update and delete, sessions and sign-in) run on MariaDB and MySQL only. Migrations and `migrate:status` work on SQLite, MySQL, MariaDB and PostgreSQL. PostgreSQL and SQLite support for the runtime queries follows in a later release.

### Added

- Ignite builds on `orbit-orm` 0.4.0, so an app's own migrations can use its new
  `long_text` and `medium_text` columns beside the panel's.

### Changed

- **Breaking:** Ignite depends on `orbit-orm` 0.4.0 instead of 0.3.0. The `Database` that
  `ignite-core` re-exports, and that `IgniteResource`, the migration functions, the user
  functions and the lifecycle callbacks take, is now `orbit_orm` 0.4's, as are the
  `Transaction` the callbacks are given and the `orbit_orm::Error` these functions return. An
  app moves its own `orbit-orm` dependency to 0.4 with it, since the two versions' types do
  not mix. Ignite's own API is otherwise unchanged.
- The documentation of `rollback` is corrected: it reverts the latest batch of the
  database's migrations table, which an app's own migrations can share, and one rollback
  reverses the whole run, as Laravel's does. When that batch holds a migration that is not
  the panel's, it reverts nothing and returns `orbit_orm::Error::UnknownMigration`. It said
  before that other migrations in the same database are not touched.

## [0.4.0] - 2026-11-15

### Known limitations

- The admin panel's runtime queries (user create, update and delete, sessions and sign-in) run on MariaDB and MySQL only. Migrations and `migrate:status` work on SQLite, MySQL, MariaDB and PostgreSQL. PostgreSQL and SQLite support for the runtime queries follows in a later release.


### Added

- Field types for custom fields, in `FieldKind` and its owned twin `FieldKindDef`, for
  static (derived) and runtime resources: `Email`, `Url`, `Radio`, `Color`, `Image`,
  `File`, `Link`, `Wysiwyg`, `PostObject`, `Relationship`, `Taxonomy`, `User`, `Repeater`,
  `Group`, `FlexibleContent` (with `Block` / `BlockDef`), `Gallery` and `Clone`. Each one
  checks its input (`Field::check_value`, and `check_email`, `check_url`, `check_color`,
  `check_link`): an email must be a valid address, a URL must parse (absolute, or
  protocol-relative `//host` as ACF accepts), a link's URL may also be a root-relative path,
  an anchor or a query as ACF's link picker stores, script schemes are refused, and a color
  is `#rrggbb`.
  `Link`, `Relationship`, `Gallery`, `Repeater`, `Group`, `FlexibleContent` and `Clone`
  store JSON text that round-trips; the nested values are checked against their
  sub-fields. `PostObject`, `Relationship`, `Taxonomy` and `User` load their choices as
  `Lookup` does (`FieldKind::loads_options`).
- `register_editor(script_url)`: the editor script a `Wysiwyg` field loads. Ignite bundles
  no editor.
- `MediaLibrary`, `MediaItem` and `register_media_library`: the app's media library, which
  `Image`, `File` and `Gallery` fields show and check their ids against.
- The derive takes the new kinds as `form_type = "email"` and so on, `form_type = "radio"`
  with `options`, `post_object`, `taxonomy`, `user` and `relationship` with loaded options,
  and `fields = ...` / `blocks = ...` for a repeater, group, clone or flexible content.
- The panel renders each new kind through a partial under
  `views/ignite/partials/fields/`, and reads form keys `name[]` and `name[key]` as a JSON
  list or object, as Laravel reads them.
- Admin themes (`ignite_panel::theme`): the `AdminTheme` trait (layout, navigation, top bar,
  flash, colour tokens with `ColorToken`, icons with `Icon`, and the theme's own views),
  `register_admin_theme`, `set_admin_theme` and `active_admin_theme`. The built-in theme,
  `ignite`, is registered and active from the start and renders the same HTML as before;
  its views are in `views/ignite/themes/ignite`. Switching theme changes the look, not the
  screens or the flows. A release build renders the compiled `ignite` views and refuses
  another theme (`ThemeError::NotCompiled`).

- User lifecycle callbacks: `Ignite::on_user_created`, `Ignite::on_user_deleting` and
  `Ignite::on_user_deleted`, async callbacks given the user's id and the open transaction
  (`users::UserCallbackFuture`), so an app's own rows are written or removed atomically with
  the user's. Created runs after the insert; deleting runs before the delete and deleted
  after it, as Laravel's `deleting`/`deleted` events and WordPress's
  `delete_user`/`deleted_user` actions do. They run, in the order they were registered, for
  every user Ignite creates or deletes: from the panel, from the command line, and from
  `users::create_user` and `users::delete_user`. A callback that returns an error rolls the
  whole change back and returns the error. The callbacks are process-wide: the most recently
  configured `Ignite` sets them, and `users::flush_callbacks` removes them.
- `Ignite::run_cli` and `Ignite::call_cli`: an app runs the `ignite` command line through its
  builder, from its own binary, so the commands run its user callbacks, as Laravel's
  `artisan` is the app's own console. The stock `ignite` binary runs none.
- `users::delete_user` and `ignite user delete <email>`. The command refuses to delete the last
  enabled super-admin (`AuthzError::CannotDeleteLastSuperAdmin`); `authz::delete_user` is its
  library form.

### Changed

- **Breaking:** profile pictures are files on disk, not database blobs, as WordPress keeps
  its uploads. They are written to `avatars/<user id>.<png|jpg|webp>` in the panel's storage
  directory: `storage` in the working directory, or the path given to the new
  `Ignite::storage_dir`. The `user_avatars` table of the migration `20261111000000_profile`
  now has a `path` column (relative to the storage directory) instead of the MySQL-only
  `data MEDIUMBLOB`, so the migration has no database-specific SQL;
  `users.avatar_mime` is the only record of the picture's type, and the panel serves the
  picture with it. Replacing a picture with one of another type, removing it, and deleting a
  user (`users::delete_user`, `ignite user delete`) remove the old file.
  `users::flush_storage_dir` restores the default directory.
- The panel's nine migrations are written with Orbit's schema builder, in
  `ignite-panel/src/migrations/`, instead of the MySQL `up.sql` and `down.sql` files in
  `ignite-panel/migrations/`, which are gone. `ignite migrate` and `migrate:rollback` now run
  them on SQLite and PostgreSQL as well as MySQL and MariaDB (`ignite-panel` features `sqlite`
  and `postgres`). The names, and the names of their indexes, uniques and foreign keys, are
  unchanged, so an existing install's history matches and nothing runs twice; on MySQL and
  MariaDB they build the same tables as before. On SQLite the `sessions_user_fk` key of
  `20261114000000_account_lifecycle` is not created, because SQLite cannot add a foreign key
  to an existing table; `users::delete_user` and `ignite user delete` delete the user's
  sessions themselves, so they go with the user there too. Both run on SQLite: their row
  locks use Orbit's `for_update`, which leaves the lock out on SQLite, as Laravel does.
  `ignite migrate:status`, and the pending-migrations check of the other commands, read the
  migrations table on all three databases too. The panel's other runtime queries still need
  MySQL or MariaDB.
- **Breaking:** `FieldKind` and `FieldKindDef` have new variants, so an exhaustive `match`
  on them needs new arms.
- **Breaking:** `AuthzError` has a new variant, `CannotDeleteLastSuperAdmin`.
- `users::create_user` inserts the user in a transaction, with the app's created callbacks.
- The panel's layout and its navigation, top bar and flash partials moved to
  `views/ignite/themes/ignite`. `ignite::layouts.app` and `ignite::partials.nav`, `.topbar`
  and `.flash` still exist and resolve to the active theme's views, so an app view that
  extends the layout is unchanged. A views directory (`views_dir`, `IGNITE_VIEWS_DIR`)
  must now hold `themes/ignite` too: copy `views/ignite` again. The app stops at startup
  when the theme's views are missing, and says where the layout moved when the directory
  has a customised `layouts/app.propel`. Edit the files under `themes/ignite` to change
  the look.

## [0.3.0] - 2026-11-14

0.3.0 is a breaking release. Read the migration notes first.

### MIGRATION from 0.2.x

1. **`FieldErrors` keys are `String`.** `FieldErrors` is now `HashMap<String, String>`
   (it was `HashMap<&'static str, String>`), as Laravel's `MessageBag` keys messages by
   field name. A hand-written `IgniteResource` adds `.to_string()` to each literal key:
   `errors.insert("price".to_string(), "Price must be a whole number.".to_string())`.
   Reading is unchanged: `errors.get("price")` still takes a `&str`. The `Field::check_*`
   methods keep their signatures. A model with `#[derive(IgniteResource)]` needs no change,
   except where the app builds the derived input (`<Model>Input`) itself with a struct
   literal: that literal no longer compiles (E0063, missing `__ignite_sent`), because the
   input now records which optional fields the form sent. Add one line to it:
   `__ignite_sent: Vec::new()`. An empty list means no optional field was sent, so an
   update keeps the stored value of each optional field that is `None`; list a field's name
   (`vec!["note"]`) to write NULL for it instead. On create, `None` is NULL either way.
2. **The derive writes NULL when an optional field is cleared on edit.** An `Option` field
   that the edit form sends blank is now saved as NULL, as on create. Before, it was
   skipped and kept its stored value, so an optional field could never be cleared.
   Existing data changes when a user submits such a field blank: check forms whose
   optional fields were left blank on purpose to keep a value. A field the request does
   not send at all is not written, so its stored value is kept, as before: an app that
   builds a `FormInput` itself, or posts a partial form, sees no change for the fields it
   leaves out (`FormInput::has` tells the two apart). A password field is not affected:
   left blank on edit, it still keeps the stored hash. A checkbox that is not sent is
   `false`, as before, because an unticked HTML checkbox sends nothing. Fields that are not
   `Option` are unchanged and still required.

Everything else under Changed below has been on the main branch since 0.2.0 and is also
breaking for an app on 0.2.0: the move from Diesel to Orbit (`orbit-orm`), the async
`IgniteResource`, and the new migrations (run `ignite migrate`). The README's install
section covers the Orbit setup.

### Changed

- `FieldErrors` is `HashMap<String, String>`. See the migration notes.
- `#[derive(IgniteResource)]` writes NULL for an optional field sent blank on update, and
  leaves out one that the form did not send, as a runtime resource does, so the two kinds
  of resource save a cleared field alike. A blank password on update is still skipped. The
  generated input struct has a hidden `__ignite_sent` field for this.
- Migrations run on Orbit (`orbit-orm`) instead of Diesel. `ignite migrate`, `ignite migrate:status`
  and `ignite migrate:rollback` keep their names. The migrations are recorded in Diesel's
  `__diesel_schema_migrations` table. The rows Diesel wrote are batch 0 and are not run again.
- `ignite migrate:rollback` reverts the last batch, not one migration. A batch is the set of
  migrations one `ignite migrate` applied. The rows Diesel wrote are batch 0, so the
  rollback that reaches them reverts every panel migration.
- The migration functions `migrate`, `run_migrations`, `pending_migrations`, `migration_status`
  and `rollback` are async and take an `orbit_orm::Database`, not a Diesel connection. `rollback`
  returns the names it reverted.
- The database layer is Orbit (`orbit-orm`) instead of Diesel. Diesel and r2d2 are gone from
  Ignite and from the build, so no MariaDB client library is needed to build.
- `IgniteResource` is async and takes an `orbit_orm::Database`. Its methods (`list`, `find`,
  `create`, `update`, `delete`, `latest`, `widgets`, `options`) return futures. `Pool`, `Conn` and
  `build_pool` are removed from `ignite-core`.
- `#[derive(IgniteResource)]` takes `#[ignite(table = <name>)]`, which must match the model's
  `#[orbit(table = ...)]`, checked at compile time. `belongs_to` takes the related model type, and
  `options = <fn>` takes an async `fn(&Database)`. The model derives `OrbitModel` and marks its
  writable columns `#[orbit(fillable)]`.
- Connection failure at start stops the launch with an error. `Ignite::new()` reads the environment
  and no longer connects.
- The derive's message for an unsupported field type lists the types it now supports.
- A resource's number input still accepts any value in the browser, as before. The
  server checks an integer as a whole number and a decimal as a number.
- The last-super-admin rule counts only enabled users. A disabled super-admin cannot lose
  the role while no enabled super-admin is left, and the last enabled one cannot be disabled.
- An upgrade gives `super-admin` to every user who exists when the migration runs, so they
  keep full access. A user created after the upgrade has no roles and sees no resource
  until `ignite user role add` gives them one.

### Added

- Runtime resources: a `RuntimeResource` is defined by data (`FieldDef`, `FieldKindDef`,
  `ColumnDef`, owned twins of `Field`, `FieldKind` and `Column`) and reads its rows through a
  `RuntimeData` the app implements. `register_runtime` and `unregister_runtime` add and remove
  one while the panel serves; the panel serves it at `/admin/<slug>` with the same list, forms
  and delete action as a static resource. A slug that is already used is refused with a
  `RuntimeError` (`InvalidSlug`, `SlugTaken`, `InvalidFieldName`, `DuplicateField`,
  `NotRegistered`). `ignite_panel::register_runtime_permissions` creates its five permissions
  at registration; without it, the panel creates them on the next signed-in request.
  A field name must be a lowercase identifier: lowercase ASCII letters, digits and `_`,
  starting with a letter, at most 64 bytes (`MAX_FIELD_NAME`); `register_runtime` refuses
  any other with `RuntimeError::InvalidFieldName`. Field names are owned by their resource
  and freed with it: no name is kept for the life of the process. On update, an optional
  field sent blank is `null` in the row and one not sent is left out.
- `FormInput::has`, which tells a field sent blank from one the form did not send.
- Roles and permissions, modelled on Filament and Filament Shield. Each resource has the
  abilities `<slug>.viewAny`, `<slug>.view`, `<slug>.create`, `<slug>.update` and
  `<slug>.delete`, which the panel registers when the app starts. The routes answer 403
  Forbidden without the ability. The navigation, the dashboard and the buttons show only
  what the user may do. The role `super-admin` passes every check.
- The `ignite role create`, `ignite role grant`, `ignite user role add`,
  `ignite user role remove` and `ignite user roles` commands.
- `AdminUser::can`, which checks an ability in an app's own route.
- The migration `20261113000000_roles_permissions`, which adds the tables `roles`,
  `permissions`, `role_permission` and `role_user`.
- `ignite user disable <email>` and `ignite user enable <email>`. A disabled user gets the
  normal wrong-password message when they sign in, and their sessions end at once.
- `ignite user password <email>`, which sets a new password for an existing user and ends
  their sessions. It reads the password the way `ignite user create` does.
- The migration `20261114000000_account_lifecycle`, which adds `users.disabled_at` and a
  foreign key from `sessions.user_id` to `users.id` with `ON DELETE CASCADE`, so deleting a
  user deletes their sessions.
- Field types for `#[derive(IgniteResource)]`: `i16`, `f32` and `f64` (a decimal input,
  with `step = "0.01"` for its browser step), and `chrono::NaiveDateTime` (a date-and-time
  input). Each is checked as its type says: a decimal refuses text and values that are not
  finite, and a date-and-time refuses what is not one. The profile's decimal and date-time
  fields are checked the same way.
- Static selects: `#[ignite(options = [("draft", "Draft"), ("published", "Published")])]` on
  a `String` field. A submitted value must be one of the choices.
- Dynamic selects: `#[ignite(options = load_choices)]` on a `String` or integer field, where
  `load_choices` is an async function
  `async fn(&Database) -> Result<Vec<(String, String)>, orbit_orm::Error>` that the panel
  calls each time it shows the form. A new `IgniteResource::options` method
  returns the choices of a field by name, and the panel checks a submitted value against them.
- Relation selects: `#[ignite(belongs_to = Category, display = name)]`, where `Category` is
  the related Orbit model, on an `i32` or `i64` field stores the related row's `id`. The select lists the related rows by their
  `display` column, and the list and the dashboard show that name in place of the id.
- A select starts with a "Select an option" placeholder, so a submitted form never sends the
  first choice by accident. Profile selects show it too.
- Sending email, behind the `Mailer` trait, with `Ignite::mailer` to choose the provider. The
  default, `NotConfigured`, refuses to send. `RecordingMailer` keeps messages in memory for
  tests. `EmailitMailer` sends through the Emailit API, and reads `EMAILIT_API_KEY` and
  `IGNITE_MAIL_FROM` with `EmailitMailer::from_env`. Failures come back as a typed `MailError`.
- Password reset by email, modelled on Laravel's password reset: `/admin/password/forgot`,
  and the link `/admin/password/reset/<token>?email=`. A link works for 60 minutes and once.
  The forgot page gives the same answer whether or not the email has an account. A disabled
  user gets no link. A reset ends every session of the user. A link is not sent again within
  60 seconds of the last one. The forgot requests are throttled like sign-in.
- The `IGNITE_APP_URL` variable, which the reset links are built from.
- The migration `20261115000000_password_reset_tokens`, which adds the table
  `password_reset_tokens`. The token is stored as an argon2 hash.
- A "Forgot password?" link on the sign-in page.


## [0.2.0] - 2026-11-09

### Added

- A new sidebar and top bar in the panel layout.
- A profile page at `/admin/profile`, with the name and email, the app's own profile
  fields, a password form, and a profile picture (PNG, JPEG or WebP, up to 1 MB).
- A light and dark theme for each user, saved with the user's account.
- `ignite migrate`, a command that runs the panel's pending migrations as a deploy step.
  It prints what it applied, or "Nothing to migrate.", and exits 1 on failure.
- `ignite migrate:status`, which lists each migration as Applied or Pending.
- `ignite migrate:rollback`, which reverts the most recently applied migration with its
  `down.sql`. It reverts one step per run and says so in its output.
- `.env` loading. `Ignite::new()` reads a `.env` file from the working directory.
  Variables already set in the environment take precedence over the file.
- `IGNITE_TRUSTED_PROXIES`, a comma-separated list of IP addresses and CIDR ranges
  whose forwarded headers the panel trusts.
- `GET /up`, a health check that answers with status 200 and a minimal HTML page, "Application
  up", at the application root. It needs no sign-in, as Laravel's `/up` does.
- The `MIT` license (`LICENSE`), and `license = "MIT"` in each crate.
- Continuous integration in `.github/workflows/ci.yml`.

### Changed

- The login throttle counts failed sign-ins per email and address together, as
  Laravel's login throttle does: five failures in 60 seconds. Before, failures were
  counted per email (five) and per address (twenty) separately. Now a failed attempt for
  one email does not count against another email from the same address, and the
  address limit of twenty is gone.
- `ignite user create` no longer runs migrations. When migrations are pending it stops
  before the password prompt and says to run `ignite migrate` first.
- The panel's fairing no longer runs migrations at startup. Run `ignite migrate` before
  the first start. `run_migrations` stays public for apps that want to call it.
- The profile's "is required" message matches the resource form ("Name is required.").
- Profile number fields accept decimals, as Laravel's `numeric` rule and Filament's numeric
  inputs do. Resource integer fields still accept whole numbers only. Number inputs carry
  `step="any"`, so browsers accept decimals.
- Profile date fields are checked with the same rule as resource date fields.
- Cookies of the panel get the `Secure` flag when the request was made over HTTPS: directly,
  or through a proxy listed in `IGNITE_TRUSTED_PROXIES` that sends `X-Forwarded-Proto: https`.
  Before, they got `Secure` in release builds only, whatever the scheme. A plain HTTP request,
  such as a local development server, now gets cookies without the flag.
- A `.env` file that exists but cannot be parsed stops the app with a clear message. A missing
  `.env` is still fine.

### Fixed

- Password-type profile fields are stored as argon2 hashes, not as plain text. The form
  never shows the stored value, and a blank password keeps the stored hash.
- The client address for the login throttle is the socket address. `X-Real-IP` and
  `X-Forwarded-For` are read only from a proxy listed in `IGNITE_TRUSTED_PROXIES`, so a
  client can no longer choose its own bucket by sending a header.
- The login throttle table deletes rows whose window has ended on each failure. It no
  longer grows with every email that was tried.
- A password change is throttled under its own key: the email and address, with the same limit
  as sign-in. A wrong current password counts against it, and a successful change clears only
  that key. It never clears the sign-in count.
- A resource that declares zero rows per page no longer divides by zero on the list view.

### Migrations added since 0.1.0

- `20261110000000_add_user_theme`: the user's colour theme.
- `20261111000000_profile`: the profile picture and the app's profile values.
- `20261112000000_login_throttles_window_index`: an index on `login_throttles(window_start)`.

## [0.1.0]

The first release. It was tagged `v0.1.0` and is not described here in detail.
