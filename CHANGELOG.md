# Changelog

User-facing changes per release. `dist` splices the section matching the
tagged version into the top of that version's GitHub release page, so
entries are written for people using workdown, not for people reading
its source — internal refactors are deliberately absent.

## 0.2.18 - 2026-12-18

### Fixed

- Typing a date in the web UI's item form works: the item is saved when
  the date is confirmed with Enter or the input is left, not after the
  first digit. A date picked from the calendar is still saved at once.
  A number is saved the same way, not once per arrow key or wheel
  tick.
- The item form stays usable while it saves. Tabbing on to the next
  field after an edit keeps the cursor there, where the form used to
  be rebuilt and the focus was gone.
- An item open in the dialog or the side panel shows a change made to
  its file elsewhere (an editor, `git pull`, another tab) without
  being reopened.
- The error or the warnings of a save no longer stay on screen when
  another item is opened in the same dialog or panel.

## 0.2.17 - 2026-12-11

### Added

- A work item can be deleted, from the terminal (`workdown delete
  <id>`) and in the web UI (a Delete button in the item detail). The
  references other items hold to it are removed with it, so nothing is
  left pointing at an item that no longer exists. Two choices, in the
  web UI's confirmation dialog and as flags: `--keep-references`
  leaves the references in place as broken links for `workdown
  validate` to report, and `--cascade <field>` also deletes the items
  pointing at the deleted one through that link field and everything
  below them (`--cascade parent` deletes an item with all its
  descendants). Mentions of the id in descriptions, views and other
  project files are listed and not changed. `--dry-run` prints what a
  deletion would do. The web UI refuses while the timer runs on an
  item the deletion would remove. There is no undo besides version
  control.

## 0.2.16 - 2026-12-01

### Added

- One view can be looked at once per value of a field. A view names a
  field in `quick_filter:` (in the web UI: "Quick filter" in the view
  form), and the view page lists that field's values next to "All" and
  "No value". One click narrows the view to a value, so a team keeps
  one board for everybody instead of one view per person. The values
  are the entries of the field's `resource:`, the `values` of a choice
  field, yes and no for a boolean, and otherwise the values the view's
  items hold (a parent, a tag). Up to six values are buttons, more
  become a dropdown. The pick is part of the page's address
  (`?pick=ben`), so a narrowed view can be linked, and the browser
  remembers the last pick per view. `workdown render` writes the whole
  view.
- Views can be put into sections. A view names a `section:` (in the
  web UI: "Section" in the view form), and the views of a section
  share one entry in the header that opens a menu of them. A view
  without a section stays an entry of its own.
- The view form in the web UI sets every display role of a view:
  title, subtitle, color and fields, for every view kind. Before, only
  the columns of a tree or a table could be set there.

### Changed

- The view page in the web UI shows the view and little else: its
  quick filter, the link to its form and the color legend. A view's
  filter and what its items show are set in the view form, and "Delete
  view" moved there too.

### Removed

- The filter bar and the display bar above a view in the web UI. With
  them went the unsaved filter preview and its `?filter=` links, and
  the display override that was kept per browser. A link that still
  carries `?filter=` opens the view as it is saved.

## 0.2.15 - 2026-11-30

### Added

- Workdown has a logo: a W between square brackets. The web UI shows
  it as the tab icon and in the header, where the Svelte logo and the
  bare name were before.
- A project can show its own logo in the web UI. `project.logo` in
  `config.yaml` names an SVG file (at most 256 KiB); it becomes the
  tab icon, so two projects open side by side are told apart, and
  sits inside the Workdown brackets in the header. The git controls
  commit the file along with the other workdown files.
- A colored view in the web UI says what its colors mean. When the
  color field is filled by a `when:` list, a row above the view shows
  each color on screen with its condition and the number of items
  wearing it: "Color by Status" with the values found on those items
  when every condition tests the same field, the conditions spelled
  out otherwise. A color set by hand on an item is listed apart as
  "set by hand". For a pulled color the row says which link it is
  inherited over. A color field no mechanism fills has no legend.

## 0.2.14 - 2026-11-26

### Added

- `workdown query --search <TEXT>` finds items by what they say: it
  looks in the body, the id and every field of type `string`, and
  matches a substring ignoring case. `--search-regex <PATTERN>` does
  the same with a regular expression. Both are repeatable and combine
  with each other and with `--where` by AND.
- A graph says what its arrows mean: the rendered file's caption and a
  line in the corner of the web UI's graph read "An arrow from A to B
  means B is in A's `depends_on`."
- The view form offers a relation's inverse name for a graph's
  relation.
- The item detail says where a field's value comes from. A derived
  value carries a badge naming the mechanism (`computed`,
  `conditional`, `pulled`, `aggregated`). A hand-written value that
  overrides a mechanism is marked `written` and offers "Use the …
  value", which removes the written value so the mechanism applies
  again.

### Changed

- A graph view whose `field` is the inverse name of a relation draws
  the arrows reversed. `field: dependents` (the inverse of
  `depends_on`) puts a prerequisite above the items that wait for it,
  so a dependency graph reads in the order of work. Until now an
  inverse name drew the same arrows as the relation itself; a view
  that already names one turns around. Views that name the relation
  are unchanged.
- `workdown init` sets up the `dependencies` graph with
  `field: dependents`. Existing projects keep their view as it is.

## 0.2.13 - 2026-11-17

### Fixed

- A reference to another work item in a card's preview works: `[[id]]`
  and `[text](id.md)` open the referenced item in the view's detail
  instead of leading to a 404, and a reference to an id no item has
  reads as dead text. Clicking a link in the preview no longer opens
  the card it sits on as well.
- Grabbing a card by a link or image in its preview drags the whole
  card.

## 0.2.12 - 2026-11-06

### Added

- The item detail can dock to the side of the view for clicking
  through many items: "Dock to side" in the detail's header opens it
  as a panel beside the view, the view stays in sight and the next
  card is one click away. "Open as dialog" switches back to the
  centered modal. The choice is remembered in the browser.

### Fixed

- Opening or closing an item from a view no longer refetches the whole
  view first; opening or closing a field or rule editor on the schema
  page no longer refetches the schema first.
- The field and rule editors on the schema page close on Escape, as
  the item detail does.

## 0.2.11 - 2026-11-06

### Added

- A field of any type but `link`/`links` can inherit its value from
  the item a `link` points at: `pull: { over: parent, field: reference }`
  with no `function` copies the parent's value down the chain. The
  schema editor hides "Combine with" for such a pull. An existing pull
  over a `link` that names a `function` is now a schema error: remove
  the `function` line, the value was the one target's anyway.

### Fixed

- `eq_field` now compares `choice` values (and every other type). A
  rule such as `eq_field: parent.format` used to pass silently on a
  choice field; it now reports the mismatch. The rule editor offers
  "equals" on every type and the ordered comparisons only where the
  type has an order.

## 0.2.10 - 2026-11-05

### Added

- References to other work items in the item detail are links: `[[id]]`
  and `[text](id.md)` in the body, and the items a link field names.
  A reference to an item that does not exist is shown as dead text.
- A field can be marked `collapsed: true` in `schema.yaml`. The item
  detail and the new-item form fold such fields away behind a "Show N
  more fields" row; the schema editor has the checkbox and the schema
  table a column for it.

## 0.2.9 - 2026-11-02

### Changed

- Opening an item from a view shows its detail in a centered dialog
  instead of a narrow panel at the right edge: the frontmatter fields
  on the left and the Markdown body on the right when the window is
  wide enough, stacked otherwise. The opened item is ringed in the
  view behind the dialog and keeps a fainter trace after the dialog
  closes, so you can see where you last were. Escape, the close button
  or a click outside closes it.

### Fixed

- On Linux, `workdown serve` no longer reloads the open page several
  times a second: the file watcher counted the server's own reads of
  the project files as changes, and with git controls on the git pill
  recounted in the same loop. Only writes count now.

## 0.2.8 - 2026-10-31

### Added

- Views take a `sort:` slot that fixes the order of their items, in the
  `workdown query --sort` grammar: `sort: created:desc` for newest
  first, `sort: [priority:desc, created]` for a multi-key order. The
  item id breaks remaining ties, so views without the slot render
  exactly as before. The order shows wherever a view lists items —
  board cards within a column, table rows, tree siblings, graph nodes,
  the unplaced footer of every kind — while gantt bars and treemap
  nodes keep their own time and size order. `workdown render` and the
  web app agree on it, a rendered view names it in its caption, the
  view form in the web app edits it as a list of field-and-direction
  rows, and `workdown validate` reports a key naming an unknown field
  or a direction other than `asc`/`desc` as an error.
- The web app's schema page edits fields. Clicking a row opens a
  slide-over with the field's name, type, required flag, description
  and default — the default entered with the same editor an item's
  value uses, or picked from the generators valid for the type — plus
  what the field is used by and a *Remove* button that is greyed out,
  with the reason, while a view, a config role, a recipe or a rule
  names the field. *Add field* opens the same panel empty, with every
  type to choose from. Saving writes the field directly and shows any
  warnings above the table; a definition that would not load is
  refused with the reason and nothing is written. The type of an
  existing field is changed in the file, not in the panel: a type
  change can invalidate every item at once. The panel is URL state
  (`/schema?field=status`, `/schema?add`), so it survives the live
  refresh and the back button closes it. `GET /api/schema/definition`
  now also says which shape each type is edited as (`shape_kind`), and
  `GET /api/schema/fields/{name}/usage` names the rules and the
  recipes (`aggregate`, `pull`) referencing a field (`rules`,
  `recipes`) beside the parser's message, so the panel can list them.
- Removing a field from the schema page can take its values along.
  When items hold a value for the field, the confirmation offers
  *Remove field*, which leaves the items as they are with a warning on
  each, and *Remove field and its values*, which also rewrites those
  items without the key; the schema is written first, so an item that
  cannot be rewritten simply keeps its warning. `DELETE
  /api/schema/fields/{name}?drop_values=true` is the request behind
  it, and the result names the items it rewrote (`rewritten_items`).
  A rewritten item comes back in schema order and without the
  comments its frontmatter had, as after any `set`.
- The field editor edits the bounds of `integer`, `float` and
  `duration` fields. A *Bounds* block shows *Min* and *Max* side by
  side, each entered with the type's own editor — whole numbers for an
  integer, any number for a float, suffix shorthand such as `2d` for a
  duration — and clearing one removes that key from the file. A
  numeric pair with *Min* above *Max* greys out *Save* with the reason;
  a duration bound is written as typed and refused with the parser's
  message when it does not parse.
- The field editor edits a `string` field's `pattern` and the
  `resource:` of `string` and `list` fields. *Pattern* is a text input
  for the regex a value must match, written as typed and refused with
  the parser's message when it is not a valid expression. *Resource*
  is a picker over the lists `resources.yaml` declares, with a blank
  choice for none; a name the file holds that no list carries stays
  selectable, marked as unknown, so a save does not silently drop it.
  Both can be set on the same field, as the schema allows. Clearing
  either removes the key from the file.
- The field editor edits the values of `choice` and `multichoice`
  fields. A *Values* block lists them in order, the order boards and
  dropdowns show them in, with *Up* and *Down* beside each, a *Remove*
  button, and the value itself in a text input for renaming in place;
  a new value is typed under the list and added with Enter or *Add*.
  Blank text and a value already in the list are refused where they
  are typed. Renaming or removing a value leaves the items holding it
  as they are, with a warning on each after the save, which the block
  says; a default naming a value that is no longer listed is refused
  on save with the parser's message. An empty list greys out *Save*.
- The field editor edits the settings of `link` and `links` fields.
  A *Forbid cycles* box writes `allow_cycles: false` when checked and
  removes the key when not, the one distinction the cycle check and
  the rollup and pull recipes make; a field that said `true` is
  written without the key on its next save. An *Inverse* input takes
  the name the relation has from the other side, blank for none; a
  name that is not an identifier or that collides with a field or
  another inverse is refused on save with the parser's message. With
  this, every type-specific setting has a control.
- The schema page moves fields. Each row of the fields table has Up
  and Down buttons; a click moves the field one place in
  `schema.yaml`, so the create form, the detail panel and the board's
  columns follow. `id` stays first and has no buttons. One write per
  click; a write refused because the list is out of date (another tab
  removed a field meanwhile) shows above the table and the page
  refetches.
- The web app's field editor edits every way a field's value is
  derived. On a type that can be rolled up, a "Roll up from the items
  below" box opens two pickers — the function, from the type's own
  list, and the `link` field to climb, from those that forbid cycles —
  and a box for reporting items below without a value. On a type that
  can be derived, a "Value" selector offers "Conditional", "Computed
  by a formula" and "Pulled from linked items" beside "Set by hand".
  Conditions are a list of branches, tried top to bottom with Up and
  Down to order them: each condition a row of field, operator and
  value, where the value is entered with the editor of the other
  side's type (a choice offers its values) and is not offered opposite
  `$today` or a date field, which the condition language has no
  literal for, or a line of text for what a row cannot hold; each
  `then` the field's own value editor; the default control becomes
  the fallback when no branch holds. A formula
  is typed as text, with the fields it may read, the project constants
  and `$today` listed under the box for a click to insert, the
  rounding on a date field and the box for reporting items missing an
  input; a formula the server rejects is pointed at, with a caret
  under the column the message names. A pull picks the relation to
  follow, from the `link` and `links` fields that forbid cycles, the
  field to read, from those a function can reduce into this type, and
  that function. Choosing a formula or a pull drops the default, which
  such a field cannot have; leaving conditions drops their fallback,
  which would otherwise become a default stamped on new items; the
  panel says so either way. Beside the form the panel shows the entry
  the save would write to `schema.yaml`, rendered by the server, and
  its verdict before Save: a draft the schema would not load with, or
  would load and disable, greys Save out with the reason.
- The web app's schema page edits rules. A rule entry opens the rule
  editor beside the page; Add rule opens it empty. A rule is edited as
  rows — through which relation, which field, which test, which value
  — with the pickers offering only what the schema has: the fields,
  a choice's values, the relations and their inverses, a quantifier
  only through a many-valued relation, a comparison only on a date or
  a number, a count only on the related items. Beside the rows the
  panel shows the YAML the save would write, rendered by the server
  from the rows, and the parser's verdict on it before Save. A rule
  the rows cannot carry is shown as text and can only be removed.
- `workdown serve` answers `GET /api/schema/definition`: every field's
  full definition as `schema.yaml` has it, every rule, the type
  system's own tables (which properties, default generators and
  aggregate functions each type accepts, what a pull and a formula may
  read). The web app's schema page is built on it.
- `workdown serve` can write one field of `schema.yaml` at a time:
  `POST /api/schema/fields` adds a field, `PUT` and `DELETE
  /api/schema/fields/{name}` replace or remove one, `PUT
  /api/schema/field-order` reorders them. A write changes only that
  field's entry, refuses anything that would leave the schema unable to
  load, and otherwise saves and reports the resulting warnings, as item
  and view writes do. The `id` field, a field a `config.yaml` role
  names, and a type change are refused: the type of a field is changed
  in `schema.yaml`. `GET /api/schema/fields/{name}/usage` says what
  depends on a field — the views, rules, recipes and config roles
  naming it, and the items holding a value — so the schema editor can
  grey out *Remove* with the reason. Comments in `schema.yaml` are not
  preserved by a write from the web app; the file stays the source of
  truth for its content, not its formatting.
- `workdown serve` edits a field's rollup, its pull, its formula and
  its conditions. `GET /api/schema/definition` serves each field's
  `aggregate` block and, as its `recipe`, its `pull`, `compute` or
  `when` block as data beside their text — a `when` branch's condition
  as a row (field, operator, value) when it is one comparison and as
  text otherwise, its fallback through the `default` slot — plus the
  tables the editor's pickers read: which source types a pull into
  each type may read with which functions, the types a formula may
  read, the types a `when` may sit on, and the comparison operators;
  `GET /api/schema` serves the project constants a formula may name.
  The field writes (`POST /api/schema/fields`, `PUT
  /api/schema/fields/{name}`) take an `aggregate` and a `recipe` and
  write or clear the blocks, so a field can be created with any of
  them; a formula is written as the bare expression until an option is
  set, a `when` dropped takes its fallback with it. `POST
  /api/schema/field-preview` answers what a field draft would be
  written as and whether the schema would load with it and keep the
  field, without writing: a pull whose reduction does not fit the
  field, a formula or a condition the parser or the type check
  rejects, is reported there before any save, with the column a
  formula goes wrong at.
- `workdown serve` can write one rule of `schema.yaml` at a time:
  `POST /api/schema/rules` adds a rule, `PUT` and `DELETE
  /api/schema/rules/{name}` replace (and may rename) or remove one.
  A rule travels as rows — one field reference, one test, one value
  per row — so a form can edit it without knowing the YAML; the
  server writes the rows back in the shortest form the parser reads
  and refuses a combination it cannot write. `GET
  /api/schema/definition` now serves every rule as those rows beside
  its text, or says why a rule has none (a quantifier nested in a
  quantifier). `POST /api/schema/rule-preview` answers what a draft
  would be written as and whether the schema would still load with it,
  without writing, so an editor can show the YAML and the parser's
  verdict before Save.

### Changed

- `workdown query` refuses a `--where` clause or a `--sort` key that
  names a field no item carries, and a `--sort` direction other than
  `asc`/`desc`, with the same reasons `workdown validate` gives a view's
  `where:` and `sort:`. Before, an unknown filter field silently matched
  nothing and an unknown sort key silently sorted by nothing.
- `workdown query` without `--sort` lists items by id. It used to list
  them by file name, which differs only for an item whose frontmatter
  sets its own `id`.
- A `--where` expression the grammar rejects is reported once, as
  `--where '<expression>': <reason>`; the reason no longer repeats the
  expression. The same applies to the `workdown validate` diagnostic for
  a view's `where:` clause.

- A schema with a `choice` or `multichoice` field whose `values` list
  the same value twice, or contain a blank value, is now refused at
  load. A duplicate made two board columns for one option, the second
  always empty, and two identical entries in every dropdown.

- A schema with an `integer` or `float` field whose `min` is greater
  than its `max` is now refused at load, as a `duration` field's always
  was. Such a pair admits no value at all, so no item could ever have
  satisfied the field.

- The default `schema.yaml` that `workdown init` copies into a project
  no longer carries the tutorial comments and commented-out examples.
  They live in the schema guide, which the file's header links, with a
  new "Scheduling recipe" section holding the aggregate, compute and
  pull example the comments used to sketch. A save from the web app
  writes the file back without comments, so this keeps a first browser
  save from silently deleting them. The `status_color` field explains
  itself through its `description` instead.
- A `default:` generator on a type it cannot serve (`$today` on an
  integer) now says which types it is valid on, the way a misplaced
  property already did.

### Fixed

- Comparisons in `compute:` and `when:` expressions now compare two
  integer fields exactly. Whole numbers above 2^53 were converted to
  floating point first, so two values differing by one could compare
  equal.
- A float field holding YAML's `.nan` now fails a comparison with the
  same "result is not a finite number" warning that arithmetic on it
  already raised, instead of the condition silently matching nothing.
- Filters on a `date` field (`where:` in views, `workdown query --where`,
  the filter builder) compare calendar dates instead of text. An
  unpadded operand such as `due_date>2026-3-1` now means March 1st, and
  an operand that is not a date (`03/01/2026`, `yesterday`) matches
  nothing rather than whatever happened to sort next to it. `~` and
  regex still match the displayed text, so `due_date~2026-03` remains
  "in March 2026".
- Schema errors for a property on the wrong field type now say which
  types accept it: `'compute' is not valid for type 'choice' (valid on:
  integer, float, date, duration, boolean)`.

## 0.2.7 - 2026-09-09

### Added

- **Commit from the board.** With `serve.git_controls` on, the git pill
  shows a **Commit & push** button whenever workdown files have
  uncommitted changes. It opens a dialog listing exactly what will be
  committed — work items and definition files under the paths
  `config.yaml` names, nothing else in the repository — with a commit
  message generated from the change itself (`Implement login: Status →
  In Progress`, `Move 2 items to Done`, `Update 3 work items, 1 added`),
  editable before confirming. Confirming commits those files, pulls with
  rebase only if the branch is behind, and pushes, then shows the three
  steps as a checklist. If the set of changes moved while the dialog was
  open, the commit is refused and the list reloads. A pull that cannot
  complete leaves the commit safe and local and says what to do next.
  The CLI stays commit-free.
- **`workdown changes`** prints that same generated message for the
  uncommitted workdown changes from a terminal, with `--files` to list
  the files it covers. Other uncommitted files in the repository are
  noted on stderr and never described.

### Fixed

- Every mutating API endpoint now refuses requests from a foreign
  browser origin, not just the git ones. A bodiless POST such as
  `/api/timer/stop` is a request browsers send without asking the server
  first, so another website open in the same browser could stop a
  running timer while `workdown serve` was up — a blind nuisance write,
  no data leak. The check is one layer over the whole API; scripts and
  `curl`, which send no `Origin`, are unaffected.

### Changed

- The git pill counts **only workdown files**: work items under
  `paths.work_items` as a number, and changed definition files by role
  (`3 items · schema` instead of `4 local`). Source files, rendered
  views and anything else in the repository that `config.yaml` does not
  name no longer show up in the pill — they are named only where they
  matter, in the message when a pull has to refuse because of them.

- The git pill's Push button now **publishes** a branch that has never
  been pushed instead of greying out with "No upstream branch
  configured". On such a branch the summary reads `not published`
  (previously a false `in sync`), the button reads `Publish`, and one
  click creates the branch on the remote and records it as the upstream
  — the `git push -u origin <branch>` step that used to need a terminal.
  The remote is picked the way editors do: `remote.pushDefault` if set,
  otherwise the only remote, otherwise `origin`; with several remotes
  and no default, the click says so and leaves it to the terminal. A
  detached head reads `detached` with both buttons off.

## 0.2.6 - 2026-09-02

### Added

- A **project tour** in the web UI: `▶ Tour` in the header (or `/tour`)
  plays a one-minute animated overview for newcomers. Every work item
  appears as a card, and one set of cards flies through a sequence of
  layouts — a scattered cloud, the headline numbers, the hierarchy, the
  board columns, the dependency graph, the timeline — and settles into
  the first view in `views.yaml`, where the real app takes over. The tour
  has no configuration of its own: each scene comes from the first view
  of a kind (`metric` for the numbers, `tree`, `board`, `graph`, `gantt`),
  shows exactly what that view shows, and is skipped when the kind is
  not configured — a project without dates simply has no timeline scene.
  Space pauses, ←/→ step, and `prefers-reduced-motion` trades the flights
  for cross-fades.
- The browser tab now reads `Project — Page` — the project's name from
  `config.yaml`, then the current view or item — so two workdown servers
  on two ports can be told apart in the tab strip, the window switcher
  and bookmarks. The pomodoro countdown still decorates the title while
  a timer runs. The name comes from the server's boot-time config, so
  the tab stays named even while a broken schema has every view failing
  to load; a renamed project shows up after the next `workdown serve`.

### Fixed

- Dragging a card on a board grouped by a `multichoice` field discarded
  the item's other values and wrote a bare scalar where a list is
  required, leaving the item failing validation. Such a card sits in
  every column its values name, so a drop has no single meaning; those
  boards are now read-only, say so above the columns, and values are
  edited in the item panel instead.

## 0.2.5 - 2026-08-30

### Added

- Git sync controls in the web UI, for teams whose item repo is shared:
  a header pill showing the branch, ahead/behind counts and uncommitted
  files, with Pull and Push buttons. Pull rebases, reports how many
  commits came in ("Already up to date" vs "Pulled 3 commits") and backs
  out cleanly on conflict; it refuses to run over uncommitted changes or
  a rebase in progress, so it can never damage work it didn't create.
  Push publishes committed work only — uncommitted edits never leave the
  machine. The pill stays live on its own: the server watches the
  repository, so a commit or fetch made in a terminal shows up without
  reloading, and when the remote is unreachable the pill still shows the
  local state plus a retryable hint. Opt-in via
  `serve.git_controls: true` in `config.yaml`, since the buttons act on
  whatever git repository contains the project.

## 0.2.4 - 2026-08-30

### Changed

- **Breaking:** a rollup field must now name the relation it climbs. `over` is
  a required key under `aggregate:`, as it already was under `pull:` — it no
  longer falls back to a field named `parent`. A schema whose rollup omits
  `over` stops loading; add `over: parent` to keep the previous behaviour. A
  rollup is now readable on its own, and no field name except `id` carries
  behavior.

- Missing-required-field errors are now reported item by item (ascending item
  id, schema order within an item) instead of partly per file and partly per
  field. Every complaint about one file now sits together in the output. Only
  the order changed — projects that loaded cleanly before still do.

### Fixed

- Editor autocomplete for `schema.yaml` no longer accepts properties the CLI
  rejects: `pattern:` and `allow_cycles:` on a `date`, `boolean` or `list`
  field passed the shipped JSON schema but failed validation. Editors now
  flag them where they are written.

- The web UI's view create form offers the fields a slot actually accepts.
  Two slots were narrower than the rule the CLI enforces — a `min`/`max`
  aggregate's `value:` takes a date field, and the field pickers now say so —
  and the form's type lists are generated from the same table the validator
  reads, so they cannot drift again.

- A required field whose written value is invalid gets exactly one error —
  about the value. Previously, a derivable required field with an invalid
  value could earn a second, false, "missing" complaint on top, or have the
  broken hand-written value silently replaced by a computed, conditional,
  pulled or rolled-up one. An invalid value now always stays an error until
  the file is fixed; an aggregating ancestor's children still roll up past it.

- A required field filled by `pull` is no longer accused of being empty
  before the pull has had its chance to run — previously a false error
  when the pull succeeded, and a doubled or contradictory pair of errors
  when it could not. The check now waits for a pull the way it already
  waited for computed, rolled-up and conditional values, and an
  incomplete pull is reported exactly once.

## 0.2.3 - 2026-08-22

### Fixed

- Commands no longer fail when the work-items directory is absent. Git keeps
  no empty directories, so a fresh clone of a project with no items has none:
  `workdown add` now creates it, and every command that reads a project treats
  it as "no items yet". A directory that genuinely can't be read is still an
  error.
- Clicking an item in the graph and treemap views opens its detail panel, the
  way it already did in the board, tree, table and gantt views. Treemap
  rectangles are also reachable by keyboard; the graph is mouse-only, since it
  draws to a single canvas.

## 0.2.2 - 2026-08-21

### Added

- Edit and delete persisted views from the web UI. Creating a view and
  adjusting its filter were already possible; everything else about a saved
  view was a text-editor job. Deleting one also removes the rendered output
  file that `workdown render` leaves behind.
- An effort timer in the web UI: start, pause and stop recording time against
  an item, written to the project's duration field on stop, rounded to
  minutes. One timer runs at a time and its state lives in the running app,
  never in the repo.
- `defaults.effort_field` in `config.yaml` names the duration field the timer
  writes to. Leaving it unset disables the timer.

### Fixed

- A duration delta applied to an item with no value for that field starts from
  zero instead of being refused.

## 0.2.1 - 2026-08-05

### Added

- `pull` field config — read a field from the items a link points at, one hop
  forward, and reduce the values. With `end = start + duration` this completes
  forward scheduling from `depends_on` and `duration` alone: root items carry a
  manual start, everything downstream follows. A hand-written value always
  wins; `pull` only fills absences.

## 0.2.0 - 2026-08-03

### Changed

- **Breaking:** `=` in filters now always means literal equality. Previously a
  comma in the value silently turned it into an OR, while `!=` treated the same
  comma literally. List membership is now `in` / `not in`.
- An absent field satisfies the negative comparisons (`!=`, `not in`) and fails
  the positive ones, consistently. Add `field?` as a second clause to require
  the field be present.

### Added

- `when:` on a field derives its value from the first matching condition. A
  hand-written value always wins. The default schema ships status-derived card
  colors built on it.
- Comparisons, equality and booleans in the expression grammar.
- `$today` resolves once per run at a fixed evaluation date, so a given commit
  renders identically on any day (see ADR-010). Schema rules compare against it
  too.
- `workdown install-hooks` installs a pre-commit hook that keeps rendered views
  in sync with the items.
- Resource references are validated, and the web UI renders pickers for fields
  bound to a resource. Where-clause operands are checked against the field's
  value set.
- `id` is projected into every item's field map, so views and filters can use it
  like any other field.

## 0.2.0-alpha.2 - 2026-07-28

### Added

- Computed fields: a `compute:` expression derives a field from the same item's
  other fields, type-checked when the schema loads. Combined with `aggregate`,
  compute fills the leaves and the rollup fills the ancestors.
- Project constants — a reserved `constants` section in `resources.yaml` holding
  named typed scalars (a daily rate, work hours per day), referenced from
  expressions as `$constants.<name>`.

## 0.2.0-alpha.1 - 2026-07-27

### Added

- Display roles: a closed vocabulary (`title`, `subtitle`, `fields`, `color`)
  controls what item-presenting views show, resolved per role from the view,
  the project defaults in `config.yaml`, or a per-kind fallback (see ADR-008).
- A `color` field type, so an item can carry its own color and tint the cards
  and bars that represent it.

## 0.1.0-alpha.3 - 2026-07-14

### Added

- Create views from the web UI and save them to `views.yaml`, including a
  reusable filter builder for where-clauses.
- The schema endpoint serves resource option lists, so editors can offer the
  valid values for a field bound to a resource.

## 0.1.0-alpha.2 - 2026-06-11

### Added

- `workdown serve` — a local web app rendering every view kind, with an
  interactive editor: type-aware field editing, a create form driven by the
  schema, drag-and-drop on the board, and a detail panel reachable from cards,
  table rows, tree titles and gantt labels.
- Live updates: files changed on disk by an editor, the CLI, another tab or
  `git pull` push straight to every connected browser.
- Mutation commands: `set`, `unset`, `move`, `body`, and `rename` (which moves
  the file and rewrites every incoming reference).

## 0.1.0-alpha.1 - 2026-05-13

First installable prerelease.

### Added

- The CLI: `init`, `validate`, `add`, `query`, `render`, and `templates`.
- Work items as Markdown files — YAML frontmatter for structure, freeform body
  for everything else, one item per file, the repo as the single source of
  truth.
- A user-defined schema of fields and types driving CLI behaviour, with
  validation, generated defaults, aggregated fields, and generic link relations
  with cycle detection.
- Persisted views in `views.yaml`, rendered to Markdown by `workdown render`:
  board, tree, graph, table, gantt, bar and line charts, workload, metric,
  treemap and heatmap.
- Prebuilt binaries and shell/PowerShell installers for macOS, Linux and
  Windows.
