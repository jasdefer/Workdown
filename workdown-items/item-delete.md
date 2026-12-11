---
title: Delete a work item from the CLI and the web UI
status: in_progress
parent: misc-work
tags: [cli, web-ui, feature-request]
---

## In plain words

Feature idea, nothing decided.

A work item can only be removed by deleting its file by hand. Neither
the CLI nor the web UI offers it, and whoever deletes the file has to
find the references other items hold to it themselves.

## Requirement

Someone can delete a work item from the CLI and from the web UI.

## Decisions taken

Taken with the user on 2026-12-11. Matthes asked for the feature.

1. **References are removed, and the person deleting can keep them.**
   By default every `link`/`links` value pointing at a deleted item is
   removed from the items that remain. The web dialog has one checkbox
   for it, on by default and shown only when references exist; the CLI
   flag is `--keep-references`. Kept references become broken links
   that validation reports, which is the point of keeping them: they
   mark the places where something else belongs.
2. **Items pointing at the deleted one can be deleted along, per link
   field.** The dialog shows one row per link field that has referrers,
   with a checkbox "delete these too", off by default; the CLI flag is
   `--cascade <field>`, repeatable. Deleting along means everything
   below, followed through the chosen fields, so nothing is left with
   a broken reference by accident. The dialog names the total and the
   button carries it. No field is treated as the hierarchy: children
   are referrers through a `link` field like any other, and without
   the cascade they lose the reference and become roots.
3. **Mentions outside link fields are listed, never rewritten:**
   bodies, `views.yaml`, config, resources, templates, the same scan
   `workdown rename` runs.
4. **Confirmation.** The web UI has one Delete button in the item
   detail and one dialog that holds the choices above. The CLI deletes
   without asking; `--dry-run` prints the plan first, as `rename` does.
5. **Git is ignored.** The project may not be in a repository at all.
   The dialog does not say whether the file was ever committed.
6. **A running timer blocks the deletion in the web UI.** The timer
   lives in the server's memory, so only the server can refuse. The
   CLI does not know about it.
7. **One pull request:** core, CLI and web, in separate commits, the
   cascade as its own commit so it can be split off.

Structure:

- The operation lives in core (`operations/delete.rs`) and deletes a
  set of items; one item is a set of one, and the cascade is a step
  before it that grows the set.
- Finding referrers and rewriting link fields is shared with `rename`
  instead of being written twice.
- The server offers `GET /api/items/{id}/usage` for the dialog and
  `DELETE /api/items/{id}`; the contract types sit in `mutation_data`.
- Files that do not parse have no id and stay a manual deletion.

## Ideas (suggestions, not decisions)

The implementer decides all of this after thinking it through.

- Points to consider: what happens to references from other items
  (`parent`, `depends_on` and any other `link`/`links` field): refuse,
  remove them, or leave them to validation; and what happens to the
  children of a deleted parent.
- A deletion is recoverable through git, but only if the file was
  committed. Points to consider: a confirmation, and what it names.
- `workdown rename` already finds every reference to an item
  (`crates/core/src/operations/rename.rs`); a deletion needs the same
  search.
- The web UI's view deletion (`view-edit-delete`) may be a model for the
  confirmation.
