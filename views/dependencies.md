# Graph: dependents

Directed graph of items connected through `dependents`, nested by `parent`. An arrow from A to B means B is in A's `dependents`.

```mermaid
flowchart TD
    subgraph burndown-chart ["A chart that shows progress over time (burndown or similar)"]
        burndown-chart-design["Decide where the burndown's time axis comes from"]
    end
    subgraph misc-work ["Miscellaneous improvements"]
        evaluation-date-single-read["One clock read per invocation, writes included"]
        filter-row-value-editor["The filter row builds its own value inputs instead of using the value editor"]
        item-editor-saves-while-typing["Editing a date in the item form saves after the first digit"]
        item-rename-everywhere["Rename a work item in one step, also from the web UI"]
        link-picker-item-names["A link field's picker shows items under an old name"]
        link-value-display-field["Choose what a link field shows for the items it names"]
        new-item-form-value-origin["The new-item form does not say which fields workdown fills in"]
        prepare-commit-msg-hook["Prefill terminal commits with the generated message"]
        project-load-cache["Cache the project load in the server (when it starts to hurt)"]
        recording-dot-extraction["Extract the recording indicator the six item-presenting views each rebuilt"]
        rule-comparison-reference-check["Check comparison references in rules at schema load"]
        ui-toolchain-upgrade["Major upgrades of the web UI's lint and SvelteKit toolchain"]
        view-description["A view cannot say what it is for"]
        views-schema-shared-slots["The slots every view kind takes are listed thirteen times in views.schema.json"]
    end
    subgraph multi-project-support ["Multi-project support"]
        multi-project-design["Design multi-project support — set decisions and break out follow-up work"]
    end
    subgraph schema-expressions ["Derived field expressions"]
        expression-logical-combinators["`and` / `or` / `not` in the expression grammar"]
        pull-copy-type-conversion["Copy into a field of a different type (`pull` over a `link` with conversion)"]
        pull-root-anchor["A project-level start for unanchored roots, without a synthetic milestone item"]
        rule-literal-comparisons["Compare a field with a literal in a rule's match block"]
        when-map-shorthand["`map:` — lookup-table shorthand over the `when:` evaluator"]
        when-then-value-expressions["`then:` values beyond literals — `$today`, fields, expressions"]
    end
    status-transition-dates["Fill in a date when a status changes, instead of typing it by hand"]
```
