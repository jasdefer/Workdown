---
title: Choose what a link field shows for the items it names
status: to_do
parent: misc-work
tags: [web-ui, feature-request]
---

## In plain words

Feature idea, nothing decided.

A list of linked items, `depends_on` for example, shows each item by
its id. An id is not always the best name to read. The wish is to
choose what is shown instead: the title, a short name, or any other
field of the linked item.

## Requirement

Someone can choose which field of the linked item a link field shows,
instead of the id.

## Ideas (suggestions, not decisions)

The implementer decides all of this after thinking it through.

- Points to consider: where the choice is made (per field in
  `schema.yaml`, project-wide in `config.yaml`, per view, or in the web
  UI for the session), and whether it applies to the rendered Markdown
  files as well.
- What is shown when the chosen field is empty on a linked item, and
  how two items with the same value are told apart.
- `link-picker-item-names` is about the picker of the same fields,
  which shows the prettified filename rather than the title. The two
  may be settled by one answer to "how is a linked item named".
