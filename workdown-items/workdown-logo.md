---
title: Workdown has no logo of its own
status: in_progress
parent: misc-work
tags: [web-ui]
---

## In plain words

The browser tab of `workdown serve` shows the Svelte logo. It is the
favicon the SvelteKit project template shipped with
(`ui/src/lib/assets/favicon.svg`, linked from
`ui/src/routes/+layout.svelte`) and it was never replaced. A reader with
several tabs open sees the mark of the framework, not of the tool, and
the header shows the name as plain text only.

## Requirement

Workdown has its own mark, and the web UI uses it wherever the Svelte
logo appears today. No trace of the template's logo is left in the
repository.

## Decisions taken (2026-11-30)

1. **Frame plus slot.** The logo is a fixed Workdown frame around a
   square slot. Workdown's own logo is the frame with the default inner
   mark; a project can put its own mark into the slot. One item covers
   both the Workdown logo and the project logo.
2. **The frame is a pair of square brackets**, as in the Markdown task
   `[x]`. The arms are long enough that the mark reads as a square.
3. **The default inner mark is a plain W.** Arrows, the Markdown `#`,
   board and burndown motifs were sketched and rejected.
4. **A project names its logo in `config.yaml`** (`project.logo`, a
   path to an SVG file such as `.workdown/logo.svg`). Without the key
   the default inner mark is used. No generated monogram.
5. **The project's SVG is never put into the page as markup.** It is
   only shown as an image (`<img>`, `<link rel="icon">`), and the
   server sends it with a strict `Content-Security-Policy` and a size
   limit.
6. **Fixed colors** that work on a light and a dark tab bar; the mark
   does not follow the UI theme. The brackets run from a light to a
   deep blue (the UI's accent hue), the W from amber to orange. A
   project's inner mark brings its own colors.
7. **No PNG or ICO fallback** for the web UI. The repository's social
   preview is a PNG exported by hand once.
8. **The tab icon shows the project's mark alone**, without the frame,
   when a project logo is set: it then has the full 16 pixels, and
   telling tabs apart is the icon's job. Otherwise it shows the full
   Workdown logo. The header shows the full logo with the frame on
   every page, the error page included, and so does the README. The
   server only serves the project's file and the UI lays it into the
   frame; nothing is composed into one SVG.
9. **The logo file is one of the workdown paths**, so the git controls
   commit it. It is left out of the paths the pre-commit hook watches,
   because no rendered view shows it.
10. **A logo that cannot be shown** (missing, not an `.svg`, over
    256 KiB) is named once by `workdown serve` when it starts; the UI
    falls back to Workdown's own mark.

Left for by hand: the repository's social preview on GitHub.

## Ideas (suggestions, not decisions)

The implementer decides all of this after thinking it through.

- An SVG that stays legible at 16×16 pixels and works on a light and a
  dark tab bar. A simple shape reads better at that size than a
  wordmark.
- Motifs that fit the tool: a Markdown mark (the `#` heading or the
  down arrow of the Markdown logo), a check box, a card on a board, or
  a combination of a document and a check mark.
- The same mark next to the name in the header (`.brand` in the
  layout), in the README, and as the repository's social preview.
- Points to consider: whether the mark follows the UI theme or has one
  fixed color, whether a PNG or ICO fallback is needed for browsers
  that do not take an SVG favicon, and whether the tour page and the
  error page should show it as well.
