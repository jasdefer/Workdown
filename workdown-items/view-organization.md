---
title: Many views are hard to find one's way through
status: done
parent: misc-work
tags: [web-ui, views]
---

## In plain words

The web UI lists every view as one flat row of links in the header, in
the order of `views.yaml`. With a handful of views that is fine. A
project with many views gets several wrapped rows of names with no
structure, and finding the one view someone wants means reading all of
them.

Grouping views was left out when the navigation was built
(`app-shell-navigation`), to be picked up once it was needed.

## Requirement

A project with many views stays easy to find one's way through: the
views can be put into an order or structure that makes sense to the
project, and a reader finds a view without scanning the whole list.

## Decisions taken

UX, agreed 2026-11-30. The navigation stays in the header; views can be
put into sections.

1. **A section is a name on the view.** A view carries an optional
   `section: <name>` in `views.yaml`. The word is "section" in the key
   and in the form, not "group": `group` is already the gantt and
   line-chart slot that names a field. A section exists as long as a
   view names it; there is no separate list of sections and no empty
   section. Renaming a section means changing the name on each of its
   views.
2. **One level.** A view belongs to at most one section. No nesting.
3. **A view without a section stays a pill of its own**, as today. A
   section is one pill that opens a menu of its views.
4. **Order follows `views.yaml`.** A section sits where its first view
   sits; inside the menu the views keep the file's order. The views of
   a section need not be adjacent in the file.
5. **The menu opens on click**, not on hover. It closes on choosing a
   view, on a click outside and on Escape, and works with the keyboard.
6. **The active view shows on the section's pill.** When the current
   view is in a section, the pill is filled and names the view
   (`Charts: Project stats ▾`).
7. **A section with one view is still a menu.**
8. **The section is set in the view form** (create and edit): a field
   that suggests the existing section names and takes a new one by
   typing. Empty means no section. No drag and drop.
9. **Entries keep the view kind's icon** in the menu. The section's
   pill has a name and `▾`, no icon. "＋ New view" stays the last pill.
10. **No search** in the navigation.

The same view once per value (per person) is not settled by sections;
it gets a picker on the view itself, see `view-per-value-variants`.

## Ideas (suggestions, not decisions)

This item is only the feature idea. The implementer decides all details
after thinking them through.

- Point to consider: `view-per-value-variants` describes one cause of a
  full navigation, the same view saved once per person. A structure
  chosen here (groups, for instance) might settle that item's
  navigation half as well.
