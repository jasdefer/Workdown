---
title: The slots every view kind takes are listed thirteen times in views.schema.json
status: to_do
parent: misc-work
tags: [tech-debt, views]
---

## In plain words

`views.schema.json` is the file an editor uses to autocomplete and
check `views.yaml`. It has one branch per view kind. Five slots are
allowed on every kind: `where`, `sort`, `display`, `section` and
`quick_filter`. Each of the thirteen branches lists all five by hand.

A test makes sure every kind accepts `display`
(`display_block_on_every_view_type_validates` in
`crates/core/tests/views_schema.rs`). Nothing checks the other four.
The checklist for a new view kind in `docs/architecture.md` (row 10)
does not mention the shared slots either.

## What goes wrong

A fourteenth view kind whose branch misses one of the shared slots is
not caught by any test. `workdown` itself accepts the file, because the
CLI does not read the JSON Schema, but the editor marks a valid
`views.yaml` as wrong. The same happens when a sixth shared slot is
added and one branch is forgotten.

Nobody has hit this yet. It was found in the architecture review of
`view-per-value-variants` (2026-12-01), which added the fifth shared
slot by editing all thirteen branches.

## Requirement

A view kind cannot be added, and a shared slot cannot be added, with
the JSON Schema accepting the shared slots on some kinds only, without
a test failing.

## Ideas (suggestions, not decisions)

- **Small:** widen the existing test from `display` to all five shared
  slots, driven by one list of them, and name the shared slots in row
  10 of the checklist.
- **Structural:** state the five slots once in the schema and let every
  branch include that one definition. Each branch closes itself against
  unknown slots today (`additionalProperties: false`), which does not
  see properties that come in through a reference. The schema declares
  draft 2020-12, whose `unevaluatedProperties` exists for this case.
  Whether the validator the tests use and the YAML extensions of the
  common editors support it has not been checked, and decides whether
  this option is open at all.
