---
title: Many views are hard to find one's way through
status: to_do
parent: misc-work
tags: [web-ui, views]
---

## In plain words

The web UI lists every view as one flat row of links in the header, in
the order of `views.yaml`. With a handful of views that is fine. A
project with many views gets several wrapped rows of names with no
structure, and finding the one view someone wants means reading all of
them.

Grouping views was left out when the navigation was built
(`app-shell-navigation`), to be picked up once it was needed.

## Requirement

A project with many views stays easy to find one's way through: the
views can be put into an order or structure that makes sense to the
project, and a reader finds a view without scanning the whole list.

## Ideas (suggestions, not decisions)

This item is only the feature idea. The implementer decides all details
after thinking them through.

- Point to consider: `view-per-value-variants` describes one cause of a
  full navigation, the same view saved once per person. A structure
  chosen here (groups, for instance) might settle that item's
  navigation half as well.
