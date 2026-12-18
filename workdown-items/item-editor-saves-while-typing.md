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

Taken by the user on 2026-12-18, after the architecture review of the
branch:

6. **The form refreshes on a signal of its own, the same in every
   host.** Decision 3 held on the standalone page only, and there by a
   side effect: the page hands the item id over again each time its
   data is reloaded, and the form took that as its cue. In the dialog
   and the panel the id comes from the address and nothing arrived.
   Now the layout announces the file-change ping
   (`ui/src/lib/stores/projectChanges.ts`) and the form listens. It
   empties only when another item is shown.
7. **A save is announced by the file-change ping alone.** The
   `onmutate` callback, through which the form told the view behind it
   to reload, is gone: the save writes a file, the server pings, the
   view reloads. Once per save where it was twice, about 200 ms later
   than before.
8. **Escape cancels.** An edit that was typed and neither confirmed
   with Enter nor left is not saved when the dialog or the panel is
   closed with Escape. That holds for text, date and number alike.
   Closing by a click leaves the input first and saves.

## Checked

Clicked through headless Chromium on the standalone item page on
2026-12-18: typing a date saves nothing until Enter or leaving, arrow
keys in a number likewise, the focus survives a save in the same field
and in the field tabbed on to, and passing through a date saves
nothing. The calendar popup does not open headless; its events were
sent by hand.

Clicked again after decisions 6 to 8, on a scratch project, standalone
page and dialog: a date saves on Enter and the inputs are the same
ones afterwards, focus included; a file changed outside shows in the
form in both hosts without the form being rebuilt; a status picked in
the dialog reloads the board behind once; Escape closes the dialog
and a date typed before it is not saved; opening another item loads
it. The docked panel was not clicked separately.

## Left open

- The filter row's date and number inputs: `filter-row-value-editor`.
- After a save the item is fetched twice, once by the form and once on
  the ping. The form's own fetch stays, because a save that changes
  nothing writes no file and pings nobody.
