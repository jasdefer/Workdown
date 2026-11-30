---
title: Delete a work item from the CLI and the web UI
status: to_do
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
