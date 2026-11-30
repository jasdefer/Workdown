# views.yaml design

`views.yaml` declares persisted views that `workdown render` produces static files for, and that `workdown serve` exposes as live bookmarks. It is the companion to `schema.yaml` (which defines fields) and `resources.yaml` (which defines named entities).

## Top-level shape

```yaml
directory: views    # optional, defaults to "views"
views:
  - { id: <unique>, type: <view-type>, ... }
  - { id: <unique>, type: <view-type>, ... }
```

- `views:` is a list. Order is preserved.
- Each entry has a unique `id` (used as the output filename and the web-app bookmark URL).
- Each entry has a `type` that discriminates the type-specific slots.
- `directory:` (optional) — output directory where `workdown render` writes view files, relative to project root. Defaults to `"views"`. See [Output paths](#output-paths).

Every view entry also accepts five optional cross-cutting slots: `where:` (filters), `sort:` (item order), `display:` (display roles), `section:` (where the web UI's navigation lists the view) and `quick_filter:` (the field the web UI's view page switches the view by). All five are described below.

Unknown top-level fields are rejected. Unknown per-view slots are rejected.

## View types (v1)

Every view type also accepts the cross-cutting optional slots `where:`, `sort:`, `display:`, `section:` and `quick_filter:` on top of what the table below lists.

`workdown render` writes one Markdown file per view (`<directory>/<id>.md`); the table lists what each renderer emits today.

| Type | Required slots | Optional slots | Renderer status | Output |
|---|---|---|---|---|
| `board` | `field` | — | shipped | Sectioned bullet list |
| `tree` | `field` | — | shipped | Nested bullet list |
| `graph` | `field` | `group_by` | shipped | Mermaid `flowchart TD` |
| `table` | — | — | shipped | GFM table (columns from the `fields` display role) |
| `gantt` | `start` + one of (`end`, `duration`, `after`+`duration`) | `group` | shipped | Mermaid `gantt` block |
| `gantt_by_initiative` | `start` + one input mode, `root_link` | — | shipped | One Mermaid `gantt` block per initiative |
| `gantt_by_depth` | `start` + one input mode, `depth_link` | — | shipped | One Mermaid `gantt` block per non-empty depth level |
| `bar_chart` | `group_by`, `aggregate` | `value` | shipped | Inline SVG (horizontal bars) + `## Values` table |
| `line_chart` | `x`, `y` | `group` | shipped | Inline SVG (multi-series points + lines) |
| `workload` | `start`, `end`, `effort` | `working_days` | shipped | Inline SVG (vertical bars, one per working day) + `## Values` table |
| `metric` | `metrics` (list of rows; each row needs `aggregate`, optionally `value`, `label`, `where`) | — | shipped | GFM table, one row per metric |
| `treemap` | `group`, `size` | — | shipped | Nested bullet list with size + share-of-parent annotations |
| `heatmap` | `x`, `y`, `aggregate` | `value`, `bucket` | shipped | Inline SVG (color grid + colorbar) + pivoted `## Values` table |

Slot semantics:
- **`field`** — a single schema field name. Type per view: `choice`/`multichoice`/`string` for board, `link` for tree, `link`/`links` for graph. A graph also takes the inverse name of a relation (see [Arrow direction in a graph](#arrow-direction-in-a-graph)).
- **`start` / `end`** — `date` fields. **`duration`** — `duration` field; mutually exclusive with `end`. **`after`** — `link`/`links` field naming each item's predecessors (predecessor mode); requires `duration`, forbids `end`. Predecessor fields must have `allow_cycles: false` and not be inverse names.
- **`group_by`** — categorical field for bar chart grouping; `link` field for graph subgraph nesting. **`group`** — field for in-chart sectioning (gantt only). **`root_link`** — single `link` field whose chain identifies each item's top-level ancestor (`gantt_by_initiative`). **`depth_link`** — single `link` field whose chain depth places each item in a level (`gantt_by_depth`). Both must have `allow_cycles: false` and not be inverse names.
- **`value`** — the field to aggregate: integer, float, or duration, plus date for `min`/`max`/`avg`. Must be omitted when `aggregate: count`; setting both is an error.
- **`aggregate`** — one of `count`, `sum`, `avg`, `min`, `max`.
- **`x` / `y`** — field names for axis values (numeric or date for line chart; categorical or date for heatmap).
- **`bucket`** — date bucketing for a heatmap axis bound to a date field: `day`, `week`, or `month`.
- **`metrics`** — list of stat rows for a metric view. Each row sets its own `aggregate` (required), `value` (numeric, date, or duration field — required for non-count aggregates), optional `label` (auto-derived from aggregate + field when omitted), and optional per-row `where` AND-combined with the view-level filter.
- **`working_days`** — list of weekday names (`monday`, `tuesday`, …, `sunday`; full lowercase, no abbreviations) that count as work days for a `workload` view. Effort spreads only across listed days inside `[start..=end]`; days outside the list never produce buckets, and items whose interval falls entirely outside them drop into the `## Unplaced` footer. Optional — when omitted, falls back to the project-level `working_days` from `config.yaml`, which itself defaults to `[monday, tuesday, wednesday, thursday, friday]` when not set there either.

Type compatibility between a slot and a schema field (e.g. `board.field` must resolve to a `choice` field) is checked in `workdown validate`. See the "Cross-file validation" section below for the full list of checks.

### Description line below the heading

Every shipped renderer emits a one-sentence caption between the `# Heading` and the chart/list/table content. The sentence is built from the view config and includes the schema field names it draws from, so a reader opening a rendered file in GitHub knows what they're looking at without flipping back to `views.yaml`. Renaming a field in the schema is reflected on the next render.

## Filters — `where:`

A list of strings. Each string is a single expression using the `workdown query --where` grammar (`core::query::parse::parse_where`). Multiple strings are AND-combined — identical to how the CLI combines multiple `--where` flags.

```yaml
where:
  - "type in milestone,epic"
  - "status!=removed"
  - "parent.status=in_progress"
```

The same grammar covers equality, inequality, list membership, numeric comparison, substring match, regex, presence, and single-hop relation traversal (`parent.status`). See the documentation of `parse_where` for the full expression reference.

Field references inside `where:` expressions are validated against `schema.yaml`: local field names must be defined in the schema (or be `id`), and relation names must resolve to a `link`/`links` field or a known inverse name (e.g. `children` resolving to the inverse of `parent`).

The **operands** are checked too — see [Operand checking](#operand-checking) below. A value that could never match any item is reported as a warning; the view still renders.

When the view renders, items are filtered by the combined predicate before any aggregation or extraction runs.

### Membership — `in` / `not in`

`status in open,in_progress` matches any of the listed values; `status not in done,removed` matches none of them. Members are separated by bare commas, and there is no escaping — a literal comma inside one member is not representable. To match a value that contains a comma, use `=`, which is always literal.

`=` and `!=` are always literal, commas included: `title=bug, crash` means the title *is* `bug, crash`. Membership has its own operator precisely so that a comma never silently changes what a comparison means.

The word operators are found only after every punctuation operator has missed, so `title=a in b` is an equality against `a in b`. Both tokens are whitespace-delimited.

### Operand checking

A clause that names a real field can still compare it against a value that no item could ever hold. `status=nonsense` on a `choice` field parses, validates, matches nothing, and renders an empty view with nothing to explain it. `workdown validate`, `workdown render`, the filter editor, and `workdown query --where` all report such an operand as a **warning** — the view still renders and a write still saves, per the save-with-warning convention in [ADR-001](adr/001-snapshot-validation.md).

Two things make an operand unmatchable:

| Field | Operand must be |
|---|---|
| `choice`, `multichoice` | one of the declared `values:` |
| a `resource:`-backed `string`/`list` | an entry of that section, or a value some item actually holds |
| `link`, `links` | an existing work item id, or a value some item actually holds |
| the virtual `id` | an existing work item id |
| `date` | a date in `YYYY-MM-DD` form |
| `integer`, `float`, `duration` | readable as that type |
| `boolean` | `true` or `false` |
| `color` | a hex color or palette name |
| `string`, plain `list` | *(anything — nothing to check)* |

Only the comparisons that test a whole value are checked: `=`, `!=`, and the `in` / `not in` forms that reduce to them, plus the ordering comparisons wherever the operand is *parsed* (numbers, durations, dates). Three deliberate exclusions:

- **`~` (contains) is never checked.** It reads as a substring test on every type, including per element of a collection, so a partial value is the point: `labels~end` legitimately matches `backend`.
- **Regex operands are never checked** — a pattern is not a value.
- **A field whose `resource:` section is missing or empty is skipped**, because `resources.yaml` validation already reports that cause once against `schema.yaml`; repeating it per clause would point at the wrong file.
- **Values items actually hold are never reported**, even when they fall outside the declared set. An unknown resource reference is a warning by design (the new hire assigned before `resources.yaml` caught up), and a broken link stays on its item — filtering for either finds those items, so such a clause is not dead.

A stale filter from before the `in` operator existed gets a targeted nudge: `type=milestone,epic` (once an implicit membership test, now a literal string comparison) reports *"did you mean `type in milestone,epic`?"*.

### Items with no value for the field

A field the item never set satisfies the negative comparisons (`!=`, `not in`) and fails every positive one (`=`, `in`, `~`, regex, the ordering comparisons). So `status != removed` includes an item carrying no `status`, on the reading that an item without a status is certainly not removed — and `status != done` and `status not in done` therefore always agree.

To exclude items with no value, AND the presence check as a second clause:

```yaml
where:
  - "status!=removed"
  - "status?"        # …and only items that actually have a status
```

OR nesting is not supported in v1 (`in` covers the common case). A structured `or:` branch can be added later without breaking existing configs.

## Navigation — `section:`

Where the web UI's navigation lists the view. A project with many views puts them into sections so the header stays readable:

```yaml
views:
  - id: status-board
    type: board
    field: status
  - id: items-by-status
    type: bar_chart
    group_by: status
    aggregate: count
    section: Charts
  - id: project-stats
    type: metric
    metrics: [{ aggregate: count }]
    section: Charts
```

- A view without `section:` is a link of its own in the header. Views naming the same section share one entry there, which opens a menu of them.
- There is no separate list of sections: a section exists as long as a view names it. Renaming one means changing the name on each of its views.
- The order is the file's: a section stands where its first view stands, and its menu lists its views in file order. The views of a section need not be next to each other.
- Names are compared exactly, so `Charts` and `charts` are two sections. Surrounding spaces are trimmed; a blank name is an error.
- One level only: a view is in at most one section, and sections do not nest.
- `workdown render` ignores the slot. It is not related to the `group:` slot of the gantt and line-chart types, which names a field.

## Quick filter — `quick_filter:`

One view, looked at once per value of a field. A team that wants the same board for every person names the field instead of keeping a copy of the view per person:

```yaml
views:
  - id: status-board
    type: board
    field: status
    quick_filter: assignee
```

The web UI's view page then lists the field's values next to "All" and "No value". One click narrows the view to the items holding that value, on top of the view's `where:`.

- **Where the values come from**, first match wins: the entries of the field's `resource:` (shown by their `name`); the `values` of a `choice` or `multichoice` field; yes and no for a `boolean`; otherwise the values the view's own items hold — a parent, a tag, a free string. A person added to `resources.yaml` appears without touching the view.
- **Which fields**: `choice`, `multichoice`, `string`, `list`, `link`, `links` and `boolean`. A number, date, duration or color has no set of values to pick from. A multi-valued field matches by membership: picking a tag shows the items that have it among their tags.
- **One field per view**, and every view kind takes it, charts and metrics included: the pick narrows the items before the view computes anything.
- **Up to six values are buttons; more become a dropdown.**
- **The pick is the reader's, not the view's.** It is never written to `views.yaml`. It is in the page's address (`?pick=ben`, `?pick=` for the items without a value, `?pick-all` for the whole view), so a narrowed view can be linked, and the browser remembers the last pick per view: opening the view from the navigation lands on it. Following somebody else's link shows their pick and leaves the remembered one alone.
- **A pick that no longer exists shows the whole view.** A person removed from the resource list, in a link or in a browser's memory, falls back to "All" rather than to an empty view.
- **A slot that cannot be used is a warning, not an error**: an unknown field, or one of another type. The view is shown without a quick filter and `workdown validate` reports the slot.
- `workdown render` ignores the slot and writes the whole view.

## Order — `sort:`

The order a view lists its items in. One sort key as a string, or several as a list, each in the `workdown query --sort` grammar: a field name, optionally followed by `:asc` or `:desc`.

```yaml
- id: recent
  type: table
  sort: created:desc            # newest first
- id: board
  type: board
  field: status
  sort: [priority:desc, created]  # highest priority first, oldest first within a priority
```

- Keys apply left to right: the second breaks ties the first leaves, and so on. The item `id` breaks whatever ties remain, so an absent `sort:` is plain id order — exactly what every view rendered before the slot existed.
- Comparison is by field type, as in `workdown query --sort`: numbers numerically, dates chronologically, durations by length, text alphabetically. Items with no value for a key sort last in either direction.
- Any schema field sorts, and so does the virtual `id`. `workdown validate` reports a key naming a field the schema does not declare, or a direction other than `asc`/`desc`, as an error — the view is skipped like any other misconfigured view.
- Where the order shows, per kind: board cards within a column (column order stays the schema's value order), table rows, tree roots and siblings at every level, graph nodes, and the `## Unplaced` footer of every kind. Gantt bars keep their own order (section, then start, then id) and treemap nodes stay size-descending; on those kinds `sort:` reaches only the footer.
- `workdown render` and `workdown serve` agree on the order: it is resolved once in the shared extraction layer. In the web app, clicking a table column header still sorts the rows for that session only; the configured order then acts as the secondary key, since the click sorts a list that is already in it. The view form edits the slot as rows of field and direction; like the filter, they cross the wire structured and the key grammar is written by core, never by the web app.
- A rendered board, tree, graph or table with a `sort:` says so in its caption: ``Ordered by `priority` descending, then `created`.``

## Display roles — `display:`

Which schema field fills each presentation role. One closed vocabulary across every view kind; each kind renders the roles in its own idiom and ignores roles it cannot place.

| Role | Meaning | Board | Table/Tree | Graph | Gantt |
|---|---|---|---|---|---|
| `title` | Primary label | card heading | row title | node label | bar label |
| `subtitle` | Secondary line | card second line | — | node second line | — |
| `fields` | Ordered detail fields | card badges | columns | tooltip lines | tooltip |
| `color` | Surface tint | card wash | row wash | node fill | bar fill |

```yaml
views:
  - id: status-board
    type: board
    field: status         # structural — defines the view
    display:              # presentation — decorates it
      title: title
      subtitle: assignee
      fields: [type, effort]
```

Resolution per role, first match wins:

1. The view's own `display:` block in `views.yaml` (in the web app: the Display section of the view form).
2. Project-wide `defaults.display` in `config.yaml` — define roles once instead of repeating them on every view.
3. Per-kind hardcoded fallback: `title` → the item `id`; `fields` → every schema field in declaration order; `subtitle` → nothing; `color` → the first `color`-typed field in schema order.

- Every role is optional everywhere; a view with no `display:` block inherits entirely.
- `fields` distinguishes absent from empty: omitting the key inherits down the ladder, while an explicit `fields: []` means "show no fields" (a quiet card, a zero-column table) and shadows lower rungs like any other set value.
- Role fields must resolve in `schema.yaml`. The text roles accept any field type — every value renders as text — and also the virtual `id`. The `color` role requires a `color`-typed field (`id` is rejected — it can never feed a tint), or the sentinel `none` to render the view untinted at any rung (`none` is reserved — `schema.yaml` rejects it as a field name).
- Every kind accepts the block and ignores roles it cannot place. `treemap` labels and tints its nodes and `line_chart` resolves point tooltips through the `title` role; the remaining aggregate kinds (`bar_chart`, `heatmap`, `metric`, `workload`) surface item-level roles only on their unplaced-items footer.
- `defaults.display` role fields are validated against the schema (surfaced through `workdown validate` and the serve banner, pointing at `config.yaml`). Unlike a per-view role error — which makes that one view unrenderable — a bad project-wide default is reported but non-blocking: every view keeps rendering on its fallback, since one config typo shouldn't blank all views at once.
- The field-role keys in `config.yaml` (`defaults.board_field`, `tree_field`, `graph_field`, and the optional `effort_field` the web UI's timer writes to) are checked the same way, but as warnings: each must name an existing schema field of a type that can play the role. `workdown validate` still exits zero on them — a typo there degrades one surface, not the rendered output.

### Color legend

The web app says what the tints of a view mean, in a row above the view, as far as the schema states it. What the row shows depends on how the color field is filled:

| Color field | Legend row |
|---|---|
| `when:`, every condition tests the same field for equality | "Color by Status", then each color the view's items wear, labelled with the values that field has on those items, and the number of items |
| `when:`, any other conditions | "Color", then each color with its conditions spelled out, and the number of items |
| `pull:` | Only the link the color is inherited over; the schema knows the source, not the meaning |
| No mechanism | No row |

- Only colors on screen are listed. Branches with the same `then` share an entry, and so does the `default`.
- The values are read off the items in the view, so a color the `default` shares with a branch names what is on screen rather than what the recipe allows.
- A color written by hand on an item is no condition's doing and is listed apart as "set by hand".
- Rendered Markdown files carry no legend.

## Output paths

Every view writes a single Markdown file. Filenames are `<id>.md`, written into the directory named by the top-level `directory:` key (default `"views"`):

```
<directory>/<id>.md
```

Filenames are not customizable — they always derive from `id`. The directory is. `workdown render` creates the directory if it does not exist. Re-running without item changes produces identical files (CI-diff clean) — unless the schema derives values from `$today`, in which case the output is a function of the calendar too; pin with `--as-of <YYYY-MM-DD>` for byte-identical renders.

The live server does not consume these files — it re-runs the renderers against the current working tree. Static files are for committed, shareable snapshots (READMEs, GitHub previews, CI artifacts).

## Arrow direction in a graph

An arrow in a graph always reads the same way: it runs from the item that has the relation to the item the relation names. With `field: depends_on`, an item that depends on another points at it:

```
type-conversion --> over-link      # type-conversion depends on over-link
```

That puts the item that has to wait above the one that has to be done first. To read the graph in the order of work, name the relation's inverse instead. Given

```yaml
# schema.yaml
depends_on:
  type: links
  inverse: dependents
```

a view with `field: dependents` draws the same links reversed:

```
over-link --> type-conversion      # over-link's dependents include type-conversion
```

The prerequisite is now on top and the arrow leads to what it unblocks. The same works for any relation: `field: children` (the inverse of `parent`) draws a parent above its children.

A relation can only be reversed if it declares an `inverse:` name in `schema.yaml`. The rendered file and the web UI both state the reading next to the graph: "An arrow from A to B means B is in A's `dependents`."

## Example

```yaml
views:
  - id: status-board
    type: board
    field: status
    where:
      - "type=issue"
      - "status!=removed"
  - id: hierarchy
    type: tree
    field: parent
  - id: deps
    type: graph
    field: depends_on
  - id: all-items
    type: table
    display:
      fields: [id, title, type, status, start_date, end_date]
  - id: roadmap
    type: gantt
    start: start_date
    end: end_date
    group: parent
  - id: roadmap-by-initiative
    type: gantt_by_initiative
    start: start_date
    end: end_date
    root_link: parent
  - id: roadmap-by-depth
    type: gantt_by_depth
    start: start_date
    end: end_date
    depth_link: parent
  - id: effort-by-status
    type: bar_chart
    group_by: status
    value: effort
    aggregate: sum
  - id: estimate-vs-actual
    type: line_chart
    x: estimate
    y: actual_effort
  - id: capacity
    type: workload
    start: start_date
    end: end_date
    effort: effort
  - id: project-stats
    type: metric
    where: ["status!=removed"]
    metrics:
      - label: Total
        aggregate: count
      - label: In progress
        aggregate: count
        where: ["status=in_progress"]
      - label: Sum points
        aggregate: sum
        value: points
  - id: effort-by-milestone
    type: treemap
    group: parent
    size: effort
  - id: activity
    type: heatmap
    x: end_date
    y: assignee
    aggregate: count
    bucket: week
```

## Cross-file validation

`workdown validate` runs a set of checks that compare `views.yaml` against `schema.yaml`, `resources.yaml`, and the work items.

Severity carries meaning. An **error** describes a view that cannot produce output, and `workdown render` and the server's per-view endpoint both skip such a view. A **warning** describes a view that renders fine but probably isn't what its author meant; it never suppresses the view and never fails `workdown validate`. Operand checking is the only warning today — every other finding below is an error.

- **Reference resolution** — every field name referenced by a view slot must exist in `schema.fields`. The virtual `id` field is accepted only where it can actually be resolved: the text display roles (`display.title`, `display.subtitle`, `display.fields[*]`) and `where:` clauses. Structural slots — the ones that shape the view, like `board.field`, `bar_chart.group_by`, heatmap axes, gantt date slots, and aggregate `value` slots — reject `id`: it is not stored in an item's fields, so such a view would always render empty.
- **Type compatibility** — the slot dictates the allowed field type(s). For example: `board.field` must be `choice`, `multichoice`, or `string`; `tree.field` must be `link`; `graph.field` must be `links`; `gantt.start`/`gantt.end` must be `date`, `gantt.duration` must be `duration`; numeric slots accept `integer` or `float`, plus `duration` where the renderer can format it (`treemap.size`, `line_chart.x`/`y`, `workload.effort`, and aggregation slots `bar_chart.value`, `heatmap.value`, `metric.value`). The text display roles (`display.title`, `display.subtitle`, `display.fields[*]`) are existence-only — any field type is accepted; `display.color` must name a `color`-typed field (or be the sentinel `none`).
- **Gantt input modes** — every gantt-family view (`gantt`, `gantt_by_initiative`, `gantt_by_depth`) must declare `start` plus exactly one of: `end`, `duration`, or `after`+`duration`. `end` and `duration` together is rejected; `after` requires `duration` and forbids `end`.
- **Predecessor / partition link slots** — `gantt.after`, `gantt_by_initiative.root_link`, and `gantt_by_depth.depth_link` must point at a `link`/`links` field (single-target only for `root_link`/`depth_link`) with `allow_cycles: false`, and not at an inverse relation name (e.g. `children` when `parent.inverse: children`).
- **Heatmap bucket coupling** — if `bucket:` is set, at least one of `x` or `y` must resolve to a `date` field.
- **Count + value** — `aggregate: count` combined with `value:` is an error wherever an aggregate lives: `bar_chart`, `heatmap`, and each row of a `metric` view (count counts items, so a value field is meaningless). One check enforces it at all three, and a diagnostic names its location — `slot 'value'` for a view-level slot, `slot 'metrics[2].value'` for a row. The `value` slot's contents are not judged further when this fires: a slot that shouldn't be there is not also reported as mistyped.
- **Sort keys** — each key in a view's `sort:` must parse as `field`, `field:asc` or `field:desc`, and the field must exist in `schema.yaml` (or be `id`). Any field type is accepted. The same rules apply to `workdown query --sort`, which refuses the same keys with the same reasons.
- **Where-clause parsing** — each string in a view's `where:` list must parse as a valid `--where` expression.
- **Where-clause field references** — local field names must exist in `schema.fields` (or be `id`); relation names (left side of a dot) must resolve to a `link`/`links` field or a known inverse name. `workdown query --where` refuses a clause that breaks either rule the same way, instead of matching nothing.
- **Where-clause operands** *(warning)* — the value a clause compares against must be one the field could actually hold. Applies to a view's `where:` and to a metric row's per-row `where:`. See [Operand checking](#operand-checking) for the rules and the exclusions.

Load-time failures surface through the same diagnostic stream: read/YAML errors reuse the generic `FileError` (pointing at `views.yaml`), while duplicate ids, missing required slots, and the legacy pre-display-role `title:`/`columns:` slots get dedicated variants (`ViewDuplicateId`, `ViewMissingSlot`, `ViewLegacyDisplaySlot`) so callers like the live server can highlight specific problems in the UI.

`views.yaml` is optional — if the file is absent, these checks are skipped and no view-level diagnostics are produced. The companion `views.schema.json` shipped with the CLI provides editor autocomplete only and is not loaded at validate-time; see [ADR-005](adr/005-json-schema-editor-only.md).

## Extensibility

Adding a new view type touches the parser, the checks, the extractor, both
renderers, the editor schema, the create form and this page's table. The
full list, with what enforces each entry, is the adding-a-view-kind
checklist in [architecture.md](architecture.md#adding-a-view-kind) — kept
there rather than restated here, because a checklist in two places is a
checklist that disagrees with itself.

Existing configurations are unaffected — the change is purely additive.

## Considered but deferred

- **`output:` customization** — fixed paths per view id keep v1 simple. Revisit if users need custom locations.
- **`dashboard`** — composition of multiple metrics / charts on a single page. Useful once `metric` has a few users.
- **`calendar`** — one event per item placed on a date. Not widely needed for engineering-project workflows; add when asked for.
- **OR nesting in `where`** — structured `or:`/`not:` branches. Today's AND-of-strings plus the `in` operator covers the common case.
- **Multi-hop relation traversal** — `grandparent.status` etc. Parser-level change, orthogonal to views.yaml shape.
