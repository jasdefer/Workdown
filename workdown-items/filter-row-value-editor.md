---
title: The filter row builds its own value inputs instead of using the value editor
status: to_do
parent: misc-work
tags: [web-ui, refactoring]
---

## In plain words

The web UI has two sets of inputs for "a value of this field type". One
is `ValueEditor`, used by the item form, the create form and the schema
editor. The other is inside the filter row of the view form
(`FilterRow.svelte`), which builds its own.

Nobody has reported a problem with it. This is a structural finding
from the architecture review of `item-editor-saves-while-typing` on
2026-12-18: a rule for how a field type is entered has to be written
twice, and that review's fix was written once.

## What is doubled

`FilterRow.svelte` repeats, for the single comparison value:

- the picker over a `resource:` section, with labels shown and ids
  stored;
- the picker over a choice field's `values`;
- the picker over the items for a link field;
- the handling of a stored value the options no longer list (shown as
  "(unknown)" until something else is picked; its comment says "Same
  treatment as the item editor");
- the date and the number input.

## Where the two have already drifted

Since `item-editor-saves-while-typing`, a date and a number in
`ValueEditor` hand their value over on Enter or on leaving the input.
The filter row's date and number inputs still hand it over per step
(per valid date while typing, per arrow key). It writes to a draft, so
nothing is saved and nothing reloads; whether it is noticeable there
was not checked.

## Direction

The filter row uses `ValueEditor` for the single comparison value and
keeps what belongs to a filter alone: the choice of field and operator,
and the several values of "is any of" / "is none of".

## To settle first

- A filter's values are text (`row.value`, `row.values`); `ValueEditor`
  hands over typed values (a number, a boolean). Where the conversion
  sits.
- A boolean is a yes/no select in the filter row and a checkbox in
  `ValueEditor`. A checkbox cannot show "no value picked yet".
- The filter row offers "Value…" as a disabled first option; the value
  editor offers "—" for an optional field. What an unfinished condition
  looks like.
- Whether the multi-value widgets ("is any of") should become part of
  `ValueEditor` too, as the editors for `multichoice`, `links` and a
  resource-backed `list` already pick several from the same sets.

## Places

- `ui/src/lib/filters/FilterRow.svelte`: the value sources and stray
  values at the top of the script, the scalar widgets in the second
  half of the markup
- `ui/src/lib/values/ValueEditor.svelte`, `ui/src/lib/values/valueSpec.ts`
- `ui/src/lib/values/deferredCommit.ts`
