---
title: Editing a date in the item form saves after the first digit
status: in_progress
parent: misc-work
tags: [web-ui, bug]
---

## In plain words

Reported by a colleague on 2026-12-18: changing a date in the web UI is
hard. Typing "12" into the day saves the item after the "1", the form
is loaded again, and the "2" goes nowhere.

## What happens

Three things add up.

1. **A date input reports a change per digit.** The editor saves on the
   browser's `change` event. A text input fires it when it is left; a
   date input fires it as soon as its segments form a valid date, so on
   a field that already holds a date the "1" of "12" is a change.
2. **Saving disables every editor.** A disabled input loses the focus,
   so the next key has no input to land in.
3. **Every save rebuilds the form, twice over.** The item is set to
   "loading" while it is fetched again, which removes every editor and
   builds new ones. And the save changes a file, the server announces
   the change, the page reloads its data, and the editor takes that for
   a switch to another item and empties itself once more.

2 and 3 are not specific to dates: after an edit in any field the
focus is gone. Changing a title and tabbing on to the next field loses
the cursor the same way.

## The other field types

Checked on 2026-12-18, in the item form:

| Type | Saves | Affected |
|---|---|---|
| date | per valid date while typing | yes, the report |
| integer, float | typed text on leaving; each arrow key, spinner click and wheel tick at once | yes, per step |
| string, duration | on leaving or Enter | only by 2 and 3 |
| color (text) | on leaving or Enter | only by 2 and 3 |
| color (swatch, native picker) | per click; the picker when it closes | no |
| choice, link, links, resource pickers | per selection | only by 2 and 3, with the keyboard |
| boolean, multichoice | per click | only by 2 and 3, with the keyboard |
| list | on Enter | only by 2 and 3 |

The same editors in the schema editor and on the create form write to a
draft, not to a file, so nothing reloads there. The filter row has its
own date and number inputs with the same per-step `change`; whether
that is noticeable there was not checked.

## Decisions taken

Taken by the implementer on 2026-12-18; the user asked for the fix and
for the check of the other types.

1. **A date and a number commit on Enter or on leaving the input,** as
   a text input does. Nothing is committed unless the value was edited,
   so tabbing through a field never writes.
2. **A date picked from the calendar popup commits at once.** It is one
   deliberate step. The popup reports nothing of its own, so a change
   counts as picked when no key was pressed since the pointer last
   touched the input.
3. **The item form stays enabled and mounted while it saves.** Saves
   run one after another in the order they were made, each against the
   item it was made on; the refetch replaces the values under the
   editors. A reload of the page's data for the item already shown is
   a refresh in place, so a file changed elsewhere still shows up.
4. **No own date picker.** The native input already has one.
5. The decision when to commit is a pure function with unit tests
   (`ui/src/lib/values/deferredCommit.ts`); the wiring is in
   `ValueEditor.svelte`, the queue in `ItemEditor.svelte`.

## Checked

Clicked through headless Chromium on the standalone item page on
2026-12-18: typing a date saves nothing until Enter or leaving, arrow
keys in a number likewise, the focus survives a save in the same field
and in the field tabbed on to, and passing through a date saves
nothing. The calendar popup does not open headless; its events were
sent by hand. The item dialog and the docked panel use the same editor
and were not clicked separately.

## Left open

- An edit that was typed and not yet left is dropped when the dialog is
  closed with Escape. Before, a date was already saved by then.
- The filter row's date and number inputs (`FilterRow.svelte`).
