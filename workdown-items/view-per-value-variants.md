---
title: The same view once per person fills up the navigation
status: to_do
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

## Ideas (suggestions, not decisions)

The implementer decides all of this after thinking it through.

- A view with a parameter: one definition, and a picker on the view
  page chooses the value (a person from the resource the field
  references). The choice could live in the URL so a person's board can
  still be bookmarked and linked.
- A quick filter on the view page that is not saved at all, so the one
  general board is narrowed to a person on the fly.
- Points to consider: where the list of values comes from (resource,
  the field's `values`, the values present in the items), whether "me"
  can be a value, and what `workdown render` produces for such a view.

### Where the discussion stood on 2026-11-30

Talked through while `view-organization` was designed. These are still
ideas: nothing here was decided, and whoever picks the item up is free
to arrive somewhere else.

- **Sections do not settle this item.** `view-organization` shipped
  sections in the navigation (`section:` on a view). Per-person copies
  can be put into one section, which takes them out of the header's
  row. The copied definitions remain, and a new person still needs a
  new view. Sections stay the answer where the variants really differ
  (other columns or fields per person).
- **The direction favoured: a picker on the view itself.** A view names
  one field to switch by, and the view page shows a dropdown for it:

  ```
  Status board          Assignee: [ Anna ▾ ]         Edit view · Delete view
                                   All
                                   Anna
                                   Ben
  ```

  - The values come from the field without anyone listing them: the
    entries of the resource it references, or a choice field's
    `values`. A person added to `resources.yaml` appears by themselves.
  - It is generic like everything else: any such field (team, sprint,
    status) and any view kind, not only people. Technically the choice
    is one filter clause on that field.
  - The choice is remembered in the browser, per view, the way the
    display override is (`displayOverride.ts`). Anna's browser then
    opens the board on Anna without workdown knowing who "me" is.
  - The choice is also in the URL, so "Ben's board" can be linked; the
    URL wins over the remembered choice.
  - "All" is the start value while nothing was chosen.
- **Open, with the leaning at the time:**
  - Declared per view in `views.yaml` (and settable in the view form),
    or offered on every view? Leaning: declared, so the project decides
    which views switch and the dropdown shows only where it means
    something.
  - One field per view or several (person and sprint at once)? Leaning:
    one to begin with.
  - What `workdown render` writes for such a view. Not discussed;
    the unfiltered view is the obvious candidate.
- **What exists already:** the filter bar on the view page narrows a
  view for the moment through `?filter=` without saving. It does the
  job in several clicks; the picker would do it in one. The two should
  not end up as two unrelated ways to filter: how a picked value and a
  `?filter=` preview combine needs an answer.
