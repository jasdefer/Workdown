---
title: The same view once per person fills up the navigation
status: in_progress
parent: misc-work
tags: [web-ui, views]
---

## In plain words

A team often wants the same board once per person: identical kind,
field and display, and only one filter value differs (`assignee=anna`,
`assignee=ben`, ...). The same happens with other fields, such as one
board per team or per sprint.

Today the only way to keep such a board is to create one view per
value. That works, but it has two costs:

- **The navigation bar fills up.** Every saved view is an entry in the
  header, so five people mean five near-identical entries next to the
  views that are really different.
- **The definitions are copies.** A change to the board (another
  display field, a different sort) has to be repeated in every copy,
  and a new person needs a new view.

## Requirement

A user can look at one view for different values of a filter (typically
per person) without one navigation entry and one copied definition per
value.

## Decisions taken (2026-11-30)

Decided with the user in a UX discussion. Sections in the navigation
(`view-organization`) do not settle this item: the copies leave the
header's row, but they stay copies.

The item is worked in two steps, and stays one item.

### Step 1: tidy the head of the view page

The page head keeps only what a reader needs while looking at a view.
Everything that defines the view moves into the view form.

- **The display bar goes.** It was a per-browser override that never
  reached `views.yaml`. The view form gains the roles it does not edit
  today (title, subtitle, color), next to `fields`.
- **The filter bar goes.** The filter is the view's `where:` and is
  edited in the view form, which already has the filter builder. The
  live preview and the shareable `?filter=` link of an unsaved filter
  are given up without a replacement. A preview in the form can come
  later if it is missed.
- **"Delete view" moves into the view form.** The page keeps
  "Edit view".
- **The color legend stays** as its own quiet row: it is information,
  not a control.

Decided for the implementation:

- **One "Display (optional)" section in the form for every kind**:
  title, subtitle, color (shown when the schema has a color field) and
  fields. A role left on default stays out of `views.yaml`. The
  "Columns" control of tree and table is gone; it was the `fields`
  role. The order of the fields stays the schema's order, as before.
- **The server paths nothing calls any more are removed**: `?filter=`
  and `?display=` on `GET /api/views/{id}`, `GET /api/views/{id}/filter`
  and `PATCH /api/views/{id}` with `set_view_filter` in core. An old
  link carrying one of the parameters shows the saved view. ADR-008
  loses its first rung, the per-session override.

Implemented and committed on the branch on 2026-11-30 (all CI gates
run locally, form and page clicked through in a browser).

The head after both steps:

```
Assignee [ All ] [ Alice ] [•Bob•] [ No value ]                         Edit view
Color by Status   ■ To do 4   ■ In progress 2   ■ Done 9
─────────────────────────────────────────────────────────────────────────────────
<view>
```

### Step 2: the quick filter

- **Declared per view.** A view names one field in `views.yaml` (also
  settable in the view form) that the page offers as a quick filter.
  One field per view; several were considered and left out until
  someone needs them.
- **Chips, a dropdown when there are many.** Up to about 6 values the
  values are chips in the first row of the head, one click per switch;
  above that a dropdown. Exactly one value is picked, no multi-select.
- **Which fields, and where the values come from:**
  - a field with `resource:`: the resource's entries, labelled with
    their `name`;
  - `choice` and `multichoice`: the `values` of the schema;
  - `boolean`: yes and no;
  - `link`, `links`, `list` and a free `string`: the values present in
    the items (a board per epic, per tag).
  - Numbers, dates, durations and colors are not allowed.
- **Two special entries:** "All", and "No value" for items that have
  none.
- **It narrows on top of the view's `where:`** (AND). It is never
  saved into the view.
- **URL and browser memory.** A click puts the choice into the URL, so
  "Ben's board" can be linked, and remembers it per view in the
  browser. Opening the view without the parameter applies the
  remembered choice, so Anna lands on her board without workdown
  knowing who "me" is. Opening somebody's link shows their choice and
  leaves one's own remembered choice alone. With nothing remembered,
  "All".
- **Browser memory follows the existing convention**, not a new
  mechanism: a pure load/save pair in its own module, a
  `workdown.`-prefixed key, a tolerant read that falls back to the
  default (`items/itemPlacement.ts`, `views/displayOverride.ts`; tests
  through `testing/storageStub.ts`). `displayOverride.ts` is the
  per-view precedent and leaves with the display bar in step 1.

Decided for the implementation:

- **The slot is `quick_filter:`**, on every view kind, charts and
  metrics included: the pick narrows the items before the view
  computes anything.
- **`workdown render` ignores the slot** and writes the whole view,
  the way it ignores `section:`. One file per value would be a topic
  of its own.
- **A slot that cannot be used is a warning.** An unknown field, or
  one of a type without values to pick from, leaves a view that
  renders as before; it is shown without a quick filter and the
  banner says why.
- **A pick that no longer exists shows the whole view.** A value the
  quick filter does not offer (a person who left the resource list)
  resolves to "All", and a remembered pick of that kind is forgotten.
- **The pick in the URL**: `?pick=ben` for a value, `?pick=` (empty)
  for the items without one, `?pick-all` for the whole view. "All"
  has a spelling of its own because a URL that says nothing means
  "what this browser remembers". Opening and closing an item keeps
  the pick in the URL.
- **Values taken from the items** come from the items the view's own
  `where:` lets through, so no entry is offered that is certain to be
  empty. A `resource:` without entries falls back to them too.
- **In the form**: "Quick filter (optional)" above the filter,
  offering the fields the slot takes.
- **The remembered pick** is `workdown.quickFilter.<view id>` in
  `views/quickFilter.ts`.

Left out, and not asked for: several fields per view, a count on
each entry, item titles instead of ids as the labels of a relation's
values.

Implemented on the branch on 2026-11-30 (all CI gates run locally,
the quick filter clicked through in a browser against a project with
people).

### After the architecture review (2026-12-01)

The branch was reviewed for structure before the pull request. Changed
as a result, still on this branch:

- **A pick is a condition, not filter text.** A view's `where:` and
  `sort:` are parsed once, when the view is cleared for extraction,
  and every view kind filters with the result. The pick joins as one
  more condition. Before, it was written as a clause (`assignee=ben`)
  and parsed again, which the grammar cannot do for every value: a tag
  such as `why?` read as a different clause. Any value an item holds
  can be picked now.
- **Where a field's values come from is one rule in core**
  (`value_source`): resource entries, declared values, yes and no, the
  project's items, or nothing. The quick filter, the check of resource
  references and the web app's filter builder follow it; the filter
  builder reads the answer from the server and no longer works it out
  from the field's type.
- **What fits a slot is one function** beside the slot table. The
  check's warning and the quick filter leaving itself out both ask it.
- **The view page's query string has one owner**
  (`views/viewPageQuery.ts`) for `?item=`, `?pick=` and `?pick-all`.
  `views/quickFilter.ts` keeps what a pick is and the browser's memory
  of it.
- **Tests moved to their owner.** What a pick does to a view is
  asserted in core at `extract_page`; the server keeps one contract
  test for the `pick` parameter.
- The form no longer carries unknown keys of a `display:` block
  through a save; core refuses such keys, so there were none.

Left for its own item: the shared slots in `views.schema.json`
(`views-schema-shared-slots`).
