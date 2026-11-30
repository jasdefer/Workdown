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

Implemented on the branch on 2026-11-30 (all CI gates run locally,
form and page clicked through in a browser), not yet committed.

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

### Still open

- The name of the slot in `views.yaml` (`switch_by`, `quick_filter`,
  ...; `group` and `group_by` are taken).
- The name of the URL parameter.
- What `workdown render` writes for such a view. The unfiltered view is
  the obvious candidate.
