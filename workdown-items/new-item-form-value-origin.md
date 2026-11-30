---
title: The new-item form does not say which fields workdown fills in
status: to_do
parent: misc-work
tags: [web-ui, feature-request]
---

## In plain words

Feature request.

The detail of an existing item shows a badge next to every field a fill
mechanism is responsible for: computed, conditional, pulled or
aggregated (`item-value-origin`). The form for a new item shows no such
badge. All fields look alike there, so someone creating an item cannot
tell which fields they are expected to fill in and which ones workdown
would fill in for them. A value typed into such a field becomes an
override without the form saying so.

## Requirement

Someone creating an item sees, for each field, whether workdown derives
its value and by which mechanism, the same as in the detail of an
existing item.

## Ideas (suggestions, not decisions)

The implementer decides all of this after thinking it through.

- The badge of the item detail is worded in `valueOrigin.ts` from a
  per-item answer of the server (`ItemDetail.derivations`). A new item
  has no such answer yet; the mechanism of a field is known from the
  schema alone.
- Points to consider: what the badge says before any value exists
  (nothing is derived yet), whether typing into such a field should
  mark it as an override right away, and whether derived fields should
  start out collapsed or set apart from the ones to fill in.
