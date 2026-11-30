---
title: A link field's picker shows items under an old name
status: to_do
parent: misc-work
tags: [web-ui, bug]
---

## In plain words

Reported by a user on 2026-11-30: they renamed an item, and in the
input for `depends_on` it still appeared under the old name.

The picker of a `link` or `links` field in the web UI lists the other
items. Two things make an item appear there under a name it no longer
has:

- **The picker does not show the title.** It shows the item's id, the
  filename, made to look like a title (`fix-login` becomes "Fix
  Login"). Cards, rows and the item detail show the `title` field.
  Someone who changes an item's title sees the new title everywhere
  except in the picker, where the item keeps the name of its file. This
  is most likely what the user ran into.
- **The list of items is fetched once and kept.** It is refreshed only
  after an item is created in the web UI's own form. An item that is
  created, renamed (`workdown rename`) or deleted elsewhere, in the
  terminal, in an editor, by a `git pull` or in another tab, does not
  reach the picker until the page is reloaded, although the rest of the
  page updates live.

Both were found by reading the code (`ValueEditor.svelte`,
`schema.svelte.ts`, the event handler in `+layout.svelte`); neither has
been reproduced in a browser yet.

## Requirement

The picker of a link field names each item the way the rest of the web
UI names it, and it lists the items that exist now, without a page
reload.

## Ideas (suggestions, not decisions)

The implementer decides all of this after thinking it through.

- Which field is an item's title is a display role, not a fixed field
  name, so the picker would have to resolve it the way the views do.
- Two items can have the same title; the id may need to stay visible
  beside it to tell them apart.
- The item index travels with the schema payload (`GET /api/schema`)
  as bare ids. Points to consider: whether it carries titles too or
  becomes a payload of its own, and whether the file-change ping that
  already refreshes the page should refresh it.
- The filter builder offers items as values too and may share the
  problem.
