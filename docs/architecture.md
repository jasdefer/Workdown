# Architecture: how work flows through workdown

For contributors. This page is the map between the stages — the order they run in, and what each one hands to the next. It is not a substitute for the module headers: each stage's own `//!` docs explain what happens *inside* it, and this page links to them rather than repeating them.

Two conventions keep it from going stale:

- **The page owns the gaps, modules own the stages.** A fact about the order of two stages, or about what crosses the boundary between them, belongs here — no single module can state it. A fact about what a stage does internally belongs to that module's header.
- **Links name files and symbols, never line numbers.** `Store::load_with_resources_as_of` in `crates/core/src/store/mod.rs`, not a line number that shifts under the next refactor.

## The shape of the system

Every command shares one spine — read the project into memory — and then branches into one of four exits. The spine is the expensive-to-discover part; if you are debugging `serve`, the first two thirds of this page still apply to you.

```mermaid
flowchart TD
    cli["CLI entry<br/>crates/cli/src/main.rs"]
    cfg["config.yaml<br/>parser::config::load_config"]

    subgraph spine["load_project — crates/core/src/project.rs"]
        direction TB
        schema["schema.yaml to Schema"]
        res["resources.yaml to Resources"]
        store["Store::load_with_resources_as_of<br/>six phases, see below"]
        checks["cross-file checks:<br/>cycles, rules, views_check,<br/>compute_check, resources_check, config_check"]
        schema --> res --> store --> checks
    end

    cli --> cfg --> spine

    spine --> render["render: view_data::extract to crate::render to views/id.md"]
    spine --> validate["validate: diagnostics to exit code"]
    spine --> serve["serve: HTTP envelope to SvelteKit SPA"]
    cli --> mutate["mutations: add, set, unset, move, rename, delete, body<br/>own three-phase path, not load_project"]
```

## The spine

### Entry, and the one thing read outside the loader

`crates/cli/src/main.rs` parses arguments with clap, then `run` dispatches. Two facts about that function are contracts rather than implementation detail:

- **`config.yaml` is read once, in the dispatcher, not per command.** Every arm but `init` opens with `load_project_config`; `init` is the exception because producing a config is its job.
- **The current directory is read once, at the top.** Every command works relative to where it was invoked, so no command re-derives the project root.

Failures leave through one channel: `run` returns `anyhow::Result<ExitCode>`, and `main` routes any `Err` to `cli::output::error`. Routing a startup failure through `tracing` instead would both look different from an operation failure and be subject to the log filter, which can drop it entirely.

`workdown add` is the one command with two-phase argument parsing: the top-level parse captures raw args, then the schema is loaded and a second `clap::Command` is built with one flag per schema field (`cli::schema_args::build_add_command`). That is why `workdown add --help` only lists real fields when run inside a project.

### `load_project` — the shared loader

`crate::project::load_project` is what `render`, `validate` and `serve` all call. It takes an already-parsed `Config` plus the path it was read from, and returns one `Project` holding the store, schema, views, resources, calendar, evaluation date, and every diagnostic collected on the way.

Four ordering decisions inside it are contracts, not incidental:

1. **The evaluation date is resolved first, exactly once, and threaded down as a parameter.** `--as-of` overrides it; `None` means the current local date. Nothing below this line reads the clock — `Store::load_with_resources_as_of` takes the date as an argument precisely so a pinned run is reproducible. See [ADR-010](adr/010-evaluation-date.md).
2. **`resources.yaml` loads before the store**, because compute expressions resolve `$constants.<name>` during the store's derive phase. A missing file is fine; a malformed one becomes a diagnostic rather than a hard failure.
3. **`views.yaml` is parsed exactly once.** `views_check::load_and_check` returns the parsed views *and* its diagnostics together, so nothing re-reads the file to populate `Project::views`.
4. **Only schema and items-directory failures are hard.** Everything else — unparseable views, broken resources, a bad display default — rides along as a diagnostic inside a successful `Project`, so the server can still answer with a banner instead of a blank page. `LoadError::to_diagnostic` converts the two hard failures into the same diagnostic shape, so a front end has one channel to render, not two.

### `Store::load` — six phases and one contract

The store's own module header lists the phases and the reason for their order; read it there. What matters at this altitude is the single contract that order encodes:

> A check that judges a field's **final** value runs after the fill-in phase. Anything earlier may only judge what was **literally written**.

That is why coercion (phase 2) reports type mismatches but never absence, while the required check (phase 5) and the `resource:` check (phase 6) sit on the far side of derivation — a derived value is held to the same standard as a hand-written one, and no check has to predict what a mechanism would have produced. See [ADR-012](adr/012-validation-after-derivation.md).

One record crosses that boundary, and it is easy to miss. Coercion *drops* values that failed conversion, so a later phase could not otherwise tell *written but invalid* from *never written*. It therefore hands forward a list of conversion failures. Derivation reads it — a broken hand-written value is never silently replaced by a derived one — and so does the required check.

The fill-in phase itself (compute, conditions, pulls, aggregate rollups) is one dependency graph over `(item, field)` pairs, not a series of per-mechanism passes. Its scheduling rules live in `crates/core/src/store/derive.rs`; [ADR-011](adr/011-pull-fields-and-derive-graph.md) records why it is one graph.

### Where the checks live, and why they are split

Checks are not all in one place. The split follows what each one needs in hand:

| Check | Runs | Because |
|---|---|---|
| coercion, id uniqueness, broken links | inside `Store::load` | needs only the schema and the raw items |
| required fields, `resource:` values | inside `Store::load`, after derive | judges final values ([ADR-012](adr/012-validation-after-derivation.md)) |
| link cycles, rules | in `load_project`, on the loaded store | needs the whole item graph |
| `views_check` | in `load_project` | needs schema, store and resources together |
| `compute_check`, `resources_check` | in `load_project` | needs schema **and** resources (constant types), which schema parsing alone does not have |
| `config_check` | in `load_project` | validates `config.yaml`'s display defaults against the schema |

`compute_check` is the one that appears twice, and the pairing is deliberate. `compute_check::failed_fields` runs *inside* the store's derive phase to skip fields whose config is broken; `compute_check::evaluate` runs at project level to *report* them. The effect is that a broken compute expression produces exactly one diagnostic against `schema.yaml`, not one per item that would have used it.

Every finding is a scope-typed `Diagnostic` — file, item, config or collection — rather than a string ([ADR-007](adr/007-diagnostic-scope-typing.md)). That typing is what lets the CLI group findings by file and the web UI pin them to the right banner without parsing text.

## The four exits

Every command leaves through one of these and answers with one of three exit codes: **`0`** it did what was asked, **`1`** it ran but the work failed or warned, **`2`** the invocation itself was malformed. Keeping `1` and `2` apart is what lets a caller tell "this project has errors" from "this command line is wrong" — and the pre-commit hook `operations::install_hooks` generates depends on the first meaning. Clap returns the `2` for every command it parses; `workdown add` is the exception, because its flags come from the project's schema and so it parses them itself. Everything else the CLI reports as a failure — a config that will not load, a mutation that warned, a view that would not render — is `1`.

### `workdown render` — Markdown files

`crates/cli/src/commands/render.rs` orchestrates; `crates/cli/src/render/` formats. Three hand-offs here are worth knowing:

- **Display defaults are applied after validation.** `Views::with_display_defaults` fills unset roles from `defaults.display` in `config.yaml` *after* `views_check` has run, so diagnostics keep pointing at what the user actually wrote in `views.yaml`. The full precedence ladder is [ADR-008](adr/008-display-configuration.md).
- **Extraction cannot be reached without validation.** `view_data::extract` takes a `CheckedView`, not a bare `View` — the type carries the precondition, so a caller cannot skip the check and then trip a panic inside an extractor. A view with an *error*-severity finding is skipped with a warning; a warning-severity finding still renders. Clearing a view is also where its filter and order are read: `CheckedView::new` parses the `where:` clauses and `sort:` keys once, and every extractor filters with the result (`view_data::filter`). `views.yaml` keeps them as text; nothing past this point reads that text again, so a condition added at request time (the quick filter's pick) joins as a condition and is not limited to what the clause grammar can spell.
- **`ViewData` owns structure and order; renderers own wording and color.** That dividing line is [ADR-006](adr/006-visualization-architecture.md), and it is why there is exactly one extractor per view kind but two renderers (Markdown here, Svelte components in the UI). If you find yourself sorting inside a renderer, it belongs in the extractor.

When any computed field reads `$today`, the command says so on stderr: the output is then a function of the calendar, not only of the repository, and a surprising diff on an untouched repo deserves its explanation attached.

### `workdown validate` — diagnostics and an exit code

`crate::operations::validate::validate` is a thin wrapper over `load_project` that adds the `has_errors` flag. It exists so the exit-code rule lives in one place: errors fail the run, warnings do not. Per [ADR-001](adr/001-snapshot-validation.md), validation judges the current snapshot only — never git history, never state transitions.

### `workdown serve` — HTTP, then the SPA

The CLI's `serve` command wires up `workdown-server`, which is library-shaped: `router`, `bind`, `serve`, with no `main` and no flag parsing. Its router has two layers — the `/api/*` tree, and a fallback serving the embedded SvelteKit bundle.

The hand-offs across the wire:

- **The project is loaded per request.** No cache, cold-load every time. Parsing a few hundred items takes milliseconds, well under human-perceptible latency, and it means there is no stale-cache class of bug at all. A deliberate trade, revisited only when it starts to hurt. Two endpoints are exempt. `GET /api/project` (and the project logo beside it, `GET /api/project/logo`, the one route that answers with a file instead of the envelope) answers from the boot-time `Config` in `AppState` without loading the project, so the browser can title its tab with the project's name even while a broken schema has every other read answering 422; the cost of that exemption is the config-read-once asymmetry — an edited `config.yaml` reaches it only after a restart. Only the logo *file* is looked at per request, so a redrawn logo shows on the next page load. `GET /api/schema/definition` (`workdown_core::schema_definition_data`) reads `schema.yaml` alone, because the schema editor's payload needs no items, resources or views, and the schema page should stay readable while the items directory is broken. It still answers 422 when the schema file itself does not load.
- **One envelope, three failure tiers.** Every endpoint answers `{ data, diagnostics, error }`; `diagnostics` is always present, often empty, so the client never optional-chains it. The tiers — project will not load (422), project loaded but this view will not render (200 with no data), success (200) — are identical across the view, schema, item, timer and git handlers. [ADR-013](adr/013-web-layer-contract.md) has the full contract; `crates/server/src/envelope.rs` is the code.
- **The server is view-kind-agnostic.** It serializes whatever `view_data::extract_page` hands it: the `ViewData` the extractor produced, and beside it the view page's frame — the color legend (`view_data::color_legend`), which is read from the color field's recipe in the schema and narrowed to the items the data presents, and the view's quick filter (`view_data::quick_filter`). Per-kind knowledge lives at the extractor and at the two renderers, never in between — which is why adding a view kind needs no server change at all.
- **The quick filter's pick is the one thing a view request carries, and core decides what it means.** `GET /api/views/{id}?pick=…` hands the reader's pick to `extract_page`; the server knows only the parameter's three spellings (a value, empty for "no value", absent for "all"). Core resolves which values the view's `quick_filter:` field offers (the field's `value_source`, the rule every value picker shares), narrows the view by the pick before anything is extracted, and reports back the pick it actually applied — a pick that is not on offer comes back as "all". Data, legend counts and the highlighted entry therefore describe the same items, and the browser recognises a remembered pick that no longer exists by comparing what it asked for with what came back. `workdown render` never passes a pick. In the browser, the pick lives in the view page's query string beside `?item=`; `ui/src/lib/views/viewPageQuery.ts` owns that query, so changing one parameter keeps the other.
- **Types are generated, not hand-written.** `cargo xtask gen-types` runs `crates/core/examples/gen_types.rs`, which emits `ui/src/lib/api/generated/*.ts` from the `TS` derives on the wire types. Transitive dependencies need their own `exports.add::<T>()` line — ts-rs does not surface them when we drive the writes ourselves. Those calls are the only list: collection completes before any file is written, so each file's `import type` lines resolve against the set actually exported.
- **The browser learns about changes by ping, not by payload.** `crates/server/src/watcher.rs` debounces filesystem events into one broadcast ping per settled burst, and the SSE handler forwards it. Because there is no cache, the ping invalidates nothing; it only tells the browser to ask again. One channel per refresh scope: the generic file-change ping reloads the page's data, and the named `timer` and `git` events refetch only their own state — the git one fed by a second watcher on the repository's git directory (started only when `serve.git_controls` is on), so a terminal-side commit reaches the pill without a page's worth of refetching. The file-change ping is also the only way a change reaches what is on screen: a save from the browser writes a file and is announced like any other change, so no component tells another that it saved. The layout re-runs the page's load functions and announces the change once (`ui/src/lib/stores/projectChanges.ts`) for what fetched for itself, which today is the open item form.
- **Git is the user's own `git`, in its own crate.** `crates/git` (`workdown-git`) is the one place git is spawned: it runs the `git` on `PATH` — credentials, hooks and signing behave as in a terminal — synchronously and under a timeout. Both the CLI (`workdown changes`, `workdown install-hooks`) and the server depend on it; neither depends on the other for git. The `/api/git` handlers (`crates/server/src/api/git.rs`) run each action on a blocking thread under one lock, so a pull and a push never overlap. Commit, pull-if-behind and push are one request with a per-step report; the dialog that confirms it is the review moment [ADR-014](adr/014-git-surface.md) requires.
- **The git controls touch only the workdown paths.** Staging, committing and the pill's dirty count are limited to a scope `workdown_git::scope` builds once per process from `Config::workdown_paths` — the `paths.*` entries, `schema`, `config.yaml` itself and `project.logo` when set, the same list the pre-commit hook installer reads — expressed as repository-relative pathspecs, so a workdown project inside a larger repository never touches its neighbours. Status still reads the whole repository once, because a pull must refuse over uncommitted work anywhere and name the files outside the scope.
- **The commit message comes from parsed frontmatter, not diff text.** `workdown_core::change_summary` compares each changed item's fields at `HEAD` and in the working tree, worded from the schema; a reordered field or a multi-line value cannot mislead it the way a line diff would. The preview that gathers those texts (`workdown_git::preview`) is also what `workdown changes` prints, so a terminal and the dialog word a change identically.

On the client side, `ui/src/lib/api/client.ts` unwraps the envelope once for every call site, and `ui/src/lib/views/ViewRenderer.svelte` dispatches a `ViewData` payload to the matching per-kind component.

### Mutations — the file, then a reload

`add`, `set`, `unset`, `move`, `rename`, `delete` and `body` do **not** go through `load_project`. They share the three-phase shape of `crate::operations::set::run_set`:

1. **Pre-flight** — load schema and store, validate the id and field, read the target file, capture the pre-mutation diagnostics. Hard errors here never touch disk.
2. **Compute** — build the new frontmatter map, and decide whether a write is needed at all.
3. **Finalize** — atomic write, reload, diff the diagnostics.

The item mutations do not each spell out the load around those phases: `crate::operations::baseline` loads resources and items once, records the diagnostics the project already has, and after the write loads again and compares. Which diagnostics a mutation is judged by is decided there, so the five of them cannot disagree about it.

The diff is the interesting part, and it implements [ADR-001](adr/001-snapshot-validation.md)'s save-with-warning rule: a schema violation does not block the save. Any diagnostic present *after* the mutation but not before flips `mutation_caused_warning`, and that flag — not severity, not scope — drives the exit code. Writing an invalid value warns you and saves; leaving an already-invalid value untouched stays quiet.

Frontmatter is rendered by `crate::operations::frontmatter_io::build_frontmatter_yaml`, which emits schema-defined fields in schema order and unknown fields alphabetically after them. Deterministic ordering is what keeps mutations producing clean diffs.

Two mutations change what an id means for every other item: `rename` gives it a new spelling, `delete` takes it away. What they share lives in one module, `crate::operations::references`: who points at an item (every `link`/`links` field, none of them the hierarchy), how a referring file is rewritten (the id replaced, or dropped), and where the id is only mentioned in text (reported, never rewritten). That last search keeps no list of project files: besides the items it reads what `Config::workdown_paths` names, the list the git scope and the hook installer read, and a mention carries the `PathRole` of the file it sits in. `crate::operations::delete` removes a *set* of items: one item is a set of one, and a cascade through a link field is a step before everything else that grows the set. Its dry run returns the plan as the outcome, and that is how the web UI's dialog asks what a deletion would do (`GET /api/items/{id}/deletion`) before it sends the same choices to `DELETE /api/items/{id}`. The answer lists, per link field, who points at a deleted item through it, both the items that stay and the ones deleted along, so the dialog draws its rows from the latest answer alone and keeps no memory of earlier ones. One refusal is the server's alone: the timer lives in its memory, so only it can refuse to delete an item a work interval is running on.

Two mutations write configuration rather than items, and both follow the same refuse-or-warn split: `crate::operations::view_write` (`views.yaml`) and `crate::operations::schema_write` (one field of `schema.yaml` at a time). Each serializes a candidate file, refuses it when it would not *load*, and otherwise writes it and diffs diagnostics. They differ in what they load to judge the candidate. A view write re-runs `views_check` alone, because a view cannot change anything outside itself. A schema write runs the whole spine through `crate::project::load_project_with_schema` — `load_project` with the candidate `Schema` in place of the file — because a field change can surface anywhere: items holding a value, a view slot, a compute expression, a config role. The same call, with the field removed in memory, is how `schema_write::field_usage` answers what depends on a field outside the schema file — items, views, config roles, formulas — by asking the checks rather than enumerating the places a field name can appear; only the schema's own references (rules, rollups and pulls naming the field) are listed by name, because a removal that breaks them is a parse failure with nothing further to ask. The write and the usage question share one contract home: their request and answer types live in `crate::mutation_data` beside the item and view contracts, and the operation module holds only the outcome and the errors. A removal asked to drop the field's values is the one schema write that also touches items: after `schema.yaml` is written it rewrites every item file holding the key through the frontmatter writer the `set` operation ends in, then loads the project once more so the warnings it reports are the ones that remain.

## Adding a view kind

Thirteen kinds exist today. A fourteenth touches the places below. The right-hand column is what stops you shipping it half-done — and every row but the last now has one.

| # | Touchpoint | Enforced by |
|---|---|---|
| 1 | `ViewKind` and `ViewType` — `crates/core/src/model/views.rs` | compiler (the enum everything else matches on) |
| 2 | `RawView` slot and `convert_view` — `crates/core/src/parser/views.rs` | compiler |
| 3 | The kind's structural slots: the field types each accepts, and whether it takes inverse relation names — `crates/core/src/model/view_slots.rs` | compiler (`slots_of` is an exhaustive match on `ViewType`) |
| 4 | Slot and type rules — `crates/core/src/views_check.rs`, reading the slots from row 3 | compiler (exhaustive match on `ViewKind`) |
| 5 | Extractor module plus `ViewData` variant — `crates/core/src/view_data/` | compiler |
| 5a | Which of the kind's items it draws one by one, so the color legend counts their tints — `ViewData::drawn_item_ids` in `crates/core/src/view_data/mod.rs` | compiler (exhaustive match on `ViewData`) |
| 6 | Markdown renderer — `crates/cli/src/render/`, dispatched by `render_view_data` and counted by `emit_unplaced_warnings` in `crates/cli/src/commands/render.rs` | compiler (both matches are exhaustive) |
| 7 | View subtitle — `crates/cli/src/render/description.rs` | compiler |
| 8 | Whether the kind lists its items in the view's order (`sort:` keys, else id) or has an order of its own — `ViewKind::lists_in_view_order` in `crates/core/src/model/views.rs`, which decides whether the subtitle names the order | compiler (exhaustive match) |
| 9 | Wire types — one `exports.add::<T>()` line per new struct in `crates/core/examples/gen_types.rs`, then `cargo xtask gen-types` (which also re-emits the row 3 table as `ui/src/lib/api/generated/viewSlots.ts`) | the UI type check, indirectly — a forgotten type has no `.ts` file, so `npm run check` fails on the dangling import in whatever references it |
| 10 | `crates/core/defaults/views.schema.json` (editor autocomplete) | `crates/core/tests/views_schema.rs` — `schema_accepts_exactly_the_enum_view_types` compares the schema's `view.oneOf` branches against `ViewType::VARIANTS`, and `full_example_covers_every_view_type` keeps the fixture the shape tests run through complete |
| 11 | `VIEW_KIND_CONTROLS` — `ui/src/lib/views/viewKinds.ts` | TypeScript: `Record<ViewType, …>` is exhaustive over the generated union — but only once row 9 has regenerated `ViewType` |
| 12 | `KIND_LABELS` in the same file, whose keys *are* the picker list (`VIEW_KINDS` is derived from them) | TypeScript: another `Record<ViewType, …>` |
| 13 | Nothing — the accepted field types, and whether a slot takes inverse relation names, come from the row 3 table via `VIEW_SLOTS` | TypeScript: a control naming a slot the table lacks is an error, and the list itself cannot be retyped by hand |
| 14 | Component plus branch in `ui/src/lib/views/ViewRenderer.svelte` | TypeScript: the `{:else}` branch passes `data` to `unrenderedKind(data: never)`, which only type-checks while the chain is exhaustive |
| 15 | The view-kind table in [docs/views.md](views.md) | `crates/core/tests/docs_guides.rs` |
| 16 | Item-state marks, if the kind presents items: the recording dot (compare each item against `timerStore.runningItemId`) and the selection ring (ask `selectionStore.markOf(id)` for `open`, `last` or none, and style both) | **nothing**, and both are reimplemented independently in six components today (board `Card`, `GanttChart`, `GraphView`, `TableView`, `TreeNode`, `TreemapView`), each in the view's own idiom. A new kind has to copy them — tracked as `recording-dot-extraction`, since the fix is an extraction rather than a guard |

**No change needed** in `crates/server`, which serializes `ViewData` and knows nothing about kinds, nor anywhere in the load spine (store, derive, checks).

A workable order: 1–8 in one pass, leaning on `cargo check` to walk you through the exhaustive matches; then 9 to regenerate types and the slot table; then 11–14 under `npm run check`; then 10 and 15, which the Rust test suite will remind you about.

A new **field type** has the same shape, one table smaller: the `FieldType` enum and the property matrix in `crates/core/src/model/schema.rs` are compiler-enforced, and their two mirrors — `crates/core/defaults/schema.schema.json` and the type table in [docs/schema.md](schema.md) — are covered by `crates/core/tests/schema_schema.rs` (which probes every type/property pair against `field_property_allowed`) and `crates/core/tests/docs_guides.rs`.

## Testing: three layers, one assertion per behaviour

The rules, not the reasoning. The reasoning, the alternatives weighed and the measurements behind these rules are in the design item `workdown-items/testing-strategy-design.md`.

| Layer | Question it answers | Where it lives |
|---|---|---|
| Unit | Does this function handle every input shape? | `#[cfg(test)]` in the file; `*.test.ts` beside a pure UI module |
| Integration | Does this crate's public entry point do the right thing to a real project on disk? | `crates/<crate>/tests/` |
| Binary | Is the shipped command wired up, with the right exit code? | `crates/cli/tests/`, running the compiled executable |

**The rule:** a behaviour is asserted once, in the crate that owns it, at that crate's public entry point. Layers above assert only on what they add. Core owns what operations do to files; the server asserts its HTTP contract; the CLI asserts that a command reaches its operation and exits with the right code.

**Where a new test goes:**

1. Find the crate that owns the behaviour and write the test there, against its public entry point, in that crate's `tests/`.
2. If the change also touched a handler or a command, add one contract test above it: a status code in `crates/server/tests/`, an exit code or a flag in `crates/cli/tests/`.
3. If the change introduced a function with more input shapes than the integration test sends through, add unit tests for the shapes, in the file. A function with one shape gets no unit test; the integration test already covers it.

**Which cases, per layer.** These are the cases each layer gets, and nothing else is required.

- *Core integration, per operation:* the happy path once, checking the result and the file on disk; each distinct error the user can hit, once (distinct means a different message or cause, not a different input producing the same error); each option or mode that changes the outcome, once; anything touching more than one item (parent chains, rollups, cycles). Not a case: internal branches with the same visible outcome, and anything a unit test already pins.
- *Server contract, per endpoint:* one success response, status and JSON shape, never file contents; each distinct status code the endpoint can return, once; the origin guard once for all, since it is one layer over the API. Not a case: the same status for a different bad value. Exception: behaviour the server owns outright and nothing below it tests (the timer state machine, the git commit, pull and push flows) is tested fully there.
- *CLI binary, per command:* one invocation that reaches the operation and exits `0`; each flag once, proven by a flag that visibly changes the result; exit `1` on an operation error and `2` on a malformed invocation, once per command. Not a case: what the operation does, which core proves. The fixture is one shared default project in `crates/cli/tests/common/mod.rs`.
- *Unit, per function with an input space:* every input shape the function distinguishes, and each shape it refuses with its diagnostic. A block that builds a `Store` from files in a temp directory only to feed an in-memory function is still a unit block. Not a case: a function with one shape.
- *Web app:* pure-module unit tests in Node. Decision logic is pulled out of a stateful module into a pure function before it gets a test.

**Deliberately not done:** browser or component tests (the client is thin over tested endpoints); a coverage percentage as a target or a CI gate (it cannot tell a parser with fifty tested shapes from glue with one). Coverage is run by hand as a finder when someone wonders, then left alone.

**How CI notices a silent green:** `.github/scripts/check-test-run.sh` derives every test target from the tree and fails the build by name when the captured `cargo test --workspace` output did not run it, and checks that the Vitest run happened. Scoping the test step back to one crate turns red instead of green.

## Related reading

- [Schema guide](schema.md) — field types, validation rules, defaults, computed, aggregated and pull fields.
- [Views guide](views.md) — every view kind and its options.
- [Architecture Decision Records](adr/) — the *why* behind the decisions this page describes the *what* of.
