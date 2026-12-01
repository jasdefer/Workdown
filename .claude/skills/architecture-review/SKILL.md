---
name: architecture-review
description: Review a pull request or branch of this repository for architecture and structure - misplaced code, parallel structures, unclear definitions, needless complexity. Findings are written in German, in plain language without Rust knowledge. Use when the user asks for a review of a PR, a branch or the current changes in workdown.
argument-hint: "[PR number | branch | empty for the current branch against main]"
---

# Architecture review for workdown

## Who reads the review, and what they need

The reader is the project's owner. They decide the design of this tool and know its concepts well (work items, schema, fields, views, the web UI), but two things shape how the review has to be written:

- They do not read Rust. A finding that only makes sense to someone who knows traits, lifetimes, generics or ownership is lost on them. They do understand general software design: modules, responsibilities, data flow, duplication, layers.
- They work on the project sporadically and forget details between sessions. A finding that assumes they remember what a module does, or why something was built the way it was, will not be understood.

The review is their basis for deciding what gets changed before a merge. It is not a list of comments for another Rust developer.

## What the review looks for

The owner wants a code base that stays clean, easy to maintain and easy to extend. The review is about structure first. In order of importance:

1. **Code in the wrong place.** For every piece of new or moved code, it should be evident why it lives where it lives. `docs/architecture.md` describes the stages of the system and what each one owns; module headers describe what happens inside a stage. Logic that belongs to another stage, crate or layer (core, git, cli, server, ui) is a finding, as is business logic in the UI that the core already owns or should own.
2. **Parallel structures.** A second way of doing something the code base already does: a second representation of the same concept, a second code path with the same job, a near-copy of an existing function, a helper that duplicates an existing one, the same rule enforced in two places, the same list maintained twice. These are only visible outside the diff, so search for existing counterparts of everything the change introduces.
3. **Unclear definitions.** Concepts without a single clear meaning: a name used for two things, two names for one thing, a type or function whose responsibility cannot be stated in one sentence, a boundary between two modules that a reader has to guess.
4. **Needless complexity.** More machinery than the matter needs: abstraction with a single user, configurability nobody asked for, indirection that hides a simple fact, generality prepared for cases that do not exist. Simple facts should read as simple code. Premature optimisation belongs here: caching, cleverness or performance-driven structure without a measured need.
5. **Extension points that got harder.** Changes after which adding the next view kind, field type or exit would touch more places than before, or places that nothing enforces.
6. **Changes carried out incompletely.** A change that was applied in some places and forgotten in others: a renamed concept that keeps its old name elsewhere, a new option that the CLI knows but the web UI does not (or the reverse), a new field type or view kind missing from one of the places that list them, a default file, JSON Schema, user documentation or changelog that was not brought along, a removed feature whose remnants are still there. For a new view kind, check against the checklist in `docs/architecture.md`. Search for every place that should have changed together with the diff, and report the ones that did not.
7. **Documentation that no longer matches.** `docs/architecture.md`, the ADRs, `CLAUDE.md` and module headers describe the intended structure. Where the change departs from them, either the code or the document is wrong; say which one you think it is and argue from the merits of the design, not from the document's authority.

Correctness bugs are not the focus; the built-in `/code-review` covers them. If you come across one while reading, report it in a short separate section at the end.

## Standards to apply

- **Effort does not count.** If a restructuring is clearly better, recommend it, however large. Do not soften a finding into a small patch because the proper fix is big, and do not drop it because the pull request is otherwise fine. Still state the size of each fix so the owner can decide whether it happens in this pull request or as its own work item.
- **No backwards compatibility.** There are only a few, internal users. Judge every design as if it were planned on a green field. Compatibility shims, deprecated aliases, fallbacks for old formats and migration paths kept in code are findings, not virtues. When a recommendation changes a file format or a config key, name which existing files would need to be edited by hand (including this repository's own `.workdown/` and `workdown-items/`).
- **The pull request is the occasion, not the boundary.** The owner wants everything improved that the review comes across. A structural problem in code the pull request did not touch is reported with the same weight and the same detail as one it introduced; "this was already like that" is never a reason to leave it out. Mark each finding as new in this pull request or as already present before it, so the owner can tell what the change caused.
- **Only clear improvements.** A finding needs a concrete cost that the current structure causes: what becomes harder, where a future change would have to be made twice, what a reader would get wrong. Matters of taste, and alternatives that are merely different, are not findings.
- **Only `id` is special.** Field names such as title or status come from the schema. Code that hardcodes a field name or a path is a structural finding.
- **Say when something is hypothetical.** If a problem only shows in a corner case nobody has hit, say so plainly rather than presenting it with the same weight as a structural problem.

## How to work

1. Determine the target from the argument: a pull request number (`gh pr view`, `gh pr diff`), a branch, or with no argument the current branch against `main`. Read the description and the commits to learn what the change is meant to achieve. If a work item in `workdown-items/` belongs to it, read that too, including any recorded decisions.
2. Read `docs/architecture.md` in full, and the ADRs and module headers that touch the changed areas.
3. Read the changed files whole, not only the changed lines, and then the code around them: callers, siblings in the same module, and the counterparts in other crates and in `ui/`. Most structural problems are a relationship between the change and code the diff does not show.
4. For each thing the change introduces (a type, a function, a config key, an endpoint, a UI component, a concept), search the code base for something that already does the same or nearly the same.
5. Then step back and ask the green-field question: knowing what this change needed, how would the affected area be laid out if it were designed today? Where the answer differs clearly from what is there, that is a finding, even when the cause is older than this pull request. Report anything else you notice in the surrounding code while reading, too.
6. Verify every finding against the code before reporting it. A finding that rests on an assumption about code you have not opened is not ready.

Do not change code, do not post anything to GitHub and do not create work items as part of the review. The review is a report: it ends with the list of findings and does not offer to implement them. The owner reads it, discusses the points and decides what follows.

## How to write the report

Write the report in German. Keep code identifiers, file names and the project's own terms (work item, view, schema, field) as they are.

Start with a verdict of two or three sentences: what the pull request does, in the owner's terms, and whether its structure is sound, sound with corrections, or should be reworked. Then list the findings, most important first, numbered so the owner can refer to them.

Each finding has:

- **A heading** that states the problem as a plain sentence, followed by the mark "neu in diesem PR" or "bestand schon vorher".
- **Context ("Worum es geht").** What this part of the system is and does, and how it relates to what the owner sees as a user of the tool. Write it for someone who last looked at this area months ago. Two to four sentences are usually enough.
- **The problem ("Was nicht stimmt").** What is where, and why that is the wrong structure, described through responsibilities and data flow. No Rust vocabulary: say "the definition of what a filter is exists twice, once in the part that loads the views and once in the web server" rather than naming language constructs. Where an example makes it concrete, use one from the tool's behaviour or its YAML files, not a code excerpt.
- **The consequence ("Was das kostet").** The concrete cost: what the next change in this area would have to do twice, what can drift apart, what a reader would misunderstand.
- **The recommendation ("Vorschlag").** The target structure, described as where things would live and who would own what. Give its size honestly (small / medium / large) and whether it fits into this pull request or deserves its own work item.
- **Where ("Stellen").** The files and lines as `path:line`, so the finding can be handed to whoever implements it. This line may be technical; it is a reference, not part of the explanation.

Close with:

- **Gut gelöst** - briefly, the structural decisions in the pull request that are right and should stay, so they are not undone by later changes. Only when there is something specific to say.
- **Nebenbei gefunden** - bugs or small issues outside the review's focus, one line each.
- **Offene Fragen** - points where the right structure depends on an intention only the owner knows.

Report every finding that meets the standards above; do not cap the list, and do not pad it. A review with no findings says so in one sentence.
