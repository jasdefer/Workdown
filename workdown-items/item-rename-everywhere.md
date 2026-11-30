---
title: Rename a work item in one step, also from the web UI
status: to_do
parent: misc-work
tags: [cli, web-ui, feature-request]
---

## In plain words

Feature idea, nothing decided.

Giving a work item a new name touches three things: its title, its
filename (which is its id) and every reference other items hold to it.
Today `workdown rename` changes the id and rewrites the references; the
title is a separate edit, and the web UI offers no rename at all. The
wish is that renaming is one easy step, in the terminal and in the web
UI.

## Requirement

Someone can rename a work item, title, filename and all references to
it, in one step, from the CLI and from the web UI.

## Ideas (suggestions, not decisions)

The implementer decides all of this after thinking it through.

- `workdown rename` (`crates/core/src/operations/rename.rs`) already
  moves the file and rewrites `link`/`links` fields. Points to consider:
  whether it grows a way to set the title along, or a new command wraps
  both.
- Which field is the title is not fixed by name; only `id` is special.
- The web UI has no endpoint for a rename yet. Points to consider: where
  the option sits in the item detail, what the reader sees before
  confirming (the files that change), and what happens to the address of
  an item that is open while it is renamed.
- Whether the new id is derived from the new title or typed separately.
