# Workdown

Git-based project management CLI tool. Installed into user repos via `workdown init`. Work items are structured Markdown files (YAML frontmatter + freeform body). The repo is the single source of truth.

## Tech Stack

- **Language:** Rust
- **CLI framework:** clap
- **Serialization:** serde + serde_yaml

## This Repo vs Consumer Projects

This repo is the **tool itself** (Rust CLI). Consumer projects run `workdown init` which scaffolds:

```
.workdown/
  config.yaml          # Project config (from defaults/config.yaml)
  schema.yaml          # Field definitions and rules (from defaults/schema.yaml)
  resources.yaml       # Resource lists: people, teams, etc. (from defaults/resources.yaml)
  views.yaml           # Persisted view definitions (from defaults/views.yaml)
  templates/           # Work item templates
workdown-items/
  *.md                 # Work item files
```

## Configuration Files (consumer project)

- **`config.yaml`** — Entry point for the CLI. Defines project metadata (name, description, and the optional `project.logo`, an SVG the web UI shows as the tab icon and inside the Workdown brackets in its header), file paths (where work items live, where templates are, where resources are), and project-wide field roles: which field to use for board/tree/graph views, the optional `duration` field the web UI's effort timer writes to (`defaults.effort_field`, unset means no timer), plus display-role defaults (`defaults.display`) inherited by every view. A `serve:` section holds settings for the local web server: the port, and the opt-in `git_controls` flag that puts the git pill (commit & push behind a confirmation dialog, pull, push) in the web UI's header. The paths this file names, plus the file itself, are "the workdown paths" — the only files the git controls ever commit.
- **`schema.yaml`** — User-editable. Defines fields, their types, validation rules, defaults, and aggregate/compute behavior. This is what makes each project's work items structured differently. Fields can reference resources via `resource: <name>`.
- **`resources.yaml`** — User-editable. Named lists of entities (people, teams, sprints, etc.) that work item fields can reference. A field with `resource: people` only accepts values matching an `id` from the `people` section. The reserved `constants` section holds named typed scalars (a daily rate, work hours per day) that schema expressions reference as `$constants.<name>`.
- **`views.yaml`** — User-editable. Declares persisted views rendered by `workdown render` (board, tree, graph, table, gantt, charts, etc.). Each view references schema fields.
- **`schema.schema.json`** (shipped with CLI, not in consumer project) — JSON Schema that formally defines the structure of `schema.yaml`. Used by editors for autocomplete. Not loaded by the CLI at runtime — see ADR-005.
- **`resources.schema.json`** (shipped with CLI, not in consumer project) — JSON Schema that formally defines the structure of `resources.yaml`. Not user-editable.
- **`views.schema.json`** (shipped with CLI, not in consumer project) — JSON Schema that formally defines the structure of `views.yaml`. Used by editors for autocomplete. Not loaded by the CLI at runtime — see ADR-005.

## Work Item File Format

Each work item is exactly one `.md` file. Structure:

```markdown
---
title: Implement user login
type: task
status: open
parent: auth-epic
---

Freeform Markdown body. Description, notes, acceptance criteria — anything.
```

- Frontmatter: YAML between `---` delimiters. All structured metadata.
- Body: everything below the frontmatter. No structure enforced by the CLI.
- One work item per file. No multi-item files.

## Key Design Decisions

- **Generic type system:** Field types (not names) drive CLI behavior. Any `choice` field can be a board, any `link` field can be a tree, any `links` field can be a graph. No field name is "magic" except `id`. See ADR-002.
- **Built-in type system:** Types (string, choice, multichoice, integer, float, date, duration, color, boolean, list, link, links) are built into the CLI. Formally defined in `defaults/schema.schema.json`. Users define fields and pick types in their `schema.yaml`.
- **Snapshot-only validation:** The CLI validates current file state, not git history. No state transition enforcement. See ADR-001.
- **Hybrid ID:** `id` is the one special field — filename (minus `.md`) by default, frontmatter `id` overrides it. Uniqueness enforced.
- **Title fallback:** `title` is optional. Falls back to prettified filename.
- **Default generators:** Fields can have generated defaults (`$filename`, `$filename_pretty`, `$uuid`, `$today`, `$max_plus_one`) applied at `workdown add` time.
- **Aggregated fields:** Fields with an `aggregate` config are set manually on leaf items and computed automatically up the parent chain (cross-item, same field). Two items in the same ancestor chain both setting manually is a validation error. See ADR-003.
- **Computed fields:** Fields with a `compute` expression derive their value from the same item's other fields and `$constants.<name>` (same item, cross-field), type-checked at load against a closed algebra. Never written to files; a hand-written value always wins. Combined with `aggregate`, compute fills leaves and the rollup fills ancestors. See ADR-009.
- **Relations are generic:** `link`/`links` fields with `allow_cycles` config. Default relations: `parent`, `depends_on`, `related_to`, `duplicates`. Inverses are derived by the CLI.
- **Display roles:** A closed vocabulary (`title`, `subtitle`, `fields`, `color`) controls what item-presenting views show, resolved per role: session override › view `display:` › `defaults.display` in config.yaml › per-kind fallback. See ADR-008.
- **Configuration writes re-serialize the file:** the web app's writes to `views.yaml` and `schema.yaml` keep content exactly and drop formatting and comments; last write wins per entry, no hash, no conflict check. See ADR-015.
- **Flat structure:** All work items in a single directory (default: `workdown-items/`).
- **Validation:** Broken references and cycle detection (where `allow_cycles: false`).

## Project Structure (this repo)

```
crates/
  core/                # Shared business logic (model, parser, operations)
    src/               # Rust source
    defaults/          # Default files for `workdown init`
      config.yaml      # Default project config
      schema.yaml      # Default field definitions and validation rules
      resources.yaml   # Default resource lists (people, teams, etc.)
      views.yaml       # Default persisted view definitions
      schema.schema.json    # JSON Schema: formal definition of schema.yaml structure (not user-editable)
      resources.schema.json # JSON Schema: formal definition of resources.yaml structure (not user-editable)
      views.schema.json     # JSON Schema: formal definition of views.yaml structure (not user-editable)
    tests/             # Integration tests for the core crate
  git/                 # The git layer: runs the user's own `git`, scoped to the workdown paths (used by cli and server)
  cli/                 # CLI binary (clap)
  server/              # Local web server (`workdown serve`)
docs/
  architecture.md      # How work flows through the system, and the add-a-view-kind checklist
  adr/                 # Architecture Decision Records
```

## Architecture

`docs/architecture.md` is the map between the stages: the shared load spine (config → schema → store load → derive → checks) and the four exits (render, validate, serve, mutations). It owns the ordering and hand-off contracts *between* stages — what happens inside a stage stays in that module's header, which the page links. Its second half is the checklist of everything adding a view kind touches, with what enforces each entry.

## Architecture Decision Records

Key design decisions are recorded in `docs/adr/`. Create new ADRs for fundamental architectural decisions only, keep them slim.

## Conventions

- Work item filenames: kebab-case, e.g. `implement-login.md`
- References use the ID (filename without `.md`), e.g. `parent: implement-auth-epic`
- One work item per file
- Frontmatter = structure, Markdown body = freeform content
- Tests: three layers, a behaviour asserted once at its owner's public entry point; which cases each layer gets and where a new test goes is the "Testing" section of `docs/architecture.md`
