//! One-line view descriptions for rendered Markdown files.
//!
//! Builds a short prose caption that goes between a rendered view's
//! `# Heading` and its content (chart, table, list). The caption tells
//! a reader what the view is showing — including the schema field names
//! it draws from — without having to flip back to `views.yaml`.
//!
//! Strings are computed from the view configuration, so renaming a
//! field in `views.yaml` is reflected in rendered descriptions the next
//! time `workdown render` runs.
//!
//! Renderers that don't need a description (e.g. `table`, where column
//! headers already convey the field names) can be omitted from this
//! module — callers tolerate an empty string.

use workdown_core::model::views::{Aggregate, View, ViewKind};
use workdown_core::query::parse::parse_sort;
use workdown_core::query::types::SortDirection;

/// Build the caption for a view, ready to be emitted right under the
/// rendered `# Heading`. Returns an empty string for view kinds that
/// don't need a description (currently only `table`).
///
/// A view with `sort:` keys gets its order appended as a second
/// sentence on the kinds that list items in that order
/// ([`ViewKind::lists_in_view_order`] — board, tree, graph, and the
/// otherwise caption-less table), so a reader of the rendered file can
/// tell `created:desc` from alphabetical.
pub fn description_for(view: &View) -> String {
    let caption = kind_description(view);
    match order_sentence(view) {
        Some(order) if caption.is_empty() => order,
        Some(order) => format!("{caption} {order}"),
        None => caption,
    }
}

/// The sort keys as prose: `Ordered by \`priority\` descending, then
/// \`created\`.` — or `None` when the kind does not show the order in
/// its body, or there are no keys.
///
/// Reads each key with the one real parser; the keys were validated
/// before the view reached a renderer, so a key that fails here is a
/// programming error, not a user's typo.
fn order_sentence(view: &View) -> Option<String> {
    if !view.kind.lists_in_view_order() || view.sort_keys.is_empty() {
        return None;
    }
    let keys: Vec<String> = view
        .sort_keys
        .iter()
        .map(|key| {
            let spec = parse_sort(key).expect("views_check validates sort keys before rendering");
            match spec.direction {
                SortDirection::Ascending => format!("`{}`", spec.field),
                SortDirection::Descending => format!("`{}` descending", spec.field),
            }
        })
        .collect();
    Some(format!("Ordered by {}.", keys.join(", then ")))
}

fn kind_description(view: &View) -> String {
    match &view.kind {
        ViewKind::Board { field } => {
            format!("Cards grouped into columns by `{field}`.")
        }
        ViewKind::Tree { field, .. } => {
            format!("Hierarchical outline following `{field}` upward to roots.")
        }
        ViewKind::Graph { field, group_by } => {
            // The second sentence is the legend: the same reading holds
            // for a field and for its inverse name, so it needs no schema.
            let legend = format!("An arrow from A to B means B is in A's `{field}`.");
            match group_by {
                Some(group) => format!(
                    "Directed graph of items connected through `{field}`, nested by `{group}`. {legend}"
                ),
                None => format!("Directed graph of items connected through `{field}`. {legend}"),
            }
        }
        ViewKind::Table | ViewKind::Metric { .. } => String::new(),
        ViewKind::Gantt {
            start,
            end,
            duration,
            after,
            group,
        } => {
            let prefix = gantt_input_mode_prefix(
                start,
                end.as_deref(),
                duration.as_deref(),
                after.as_deref(),
            );
            let mut out = format!("{prefix}.");
            if let Some(group) = group {
                out.pop();
                out.push_str(&format!(", grouped by `{group}`."));
            }
            out
        }
        ViewKind::GanttByInitiative {
            start,
            end,
            duration,
            after,
            root_link,
        } => {
            let prefix = gantt_input_mode_prefix(
                start,
                end.as_deref(),
                duration.as_deref(),
                after.as_deref(),
            );
            format!("{prefix}, partitioned by top-level ancestor in `{root_link}` — one chart per initiative.")
        }
        ViewKind::GanttByDepth {
            start,
            end,
            duration,
            after,
            depth_link,
        } => {
            let prefix = gantt_input_mode_prefix(
                start,
                end.as_deref(),
                duration.as_deref(),
                after.as_deref(),
            );
            format!("{prefix}, partitioned by depth in `{depth_link}` — one chart per level (0 = roots, 1 = children, ...).")
        }
        ViewKind::Treemap { group, size } => {
            format!("Hierarchical breakdown of `{size}` summed up the `{group}` chain.")
        }
        ViewKind::LineChart { x, y, group } => match group {
            Some(group) => format!("Points of `{y}` over `{x}`, split into series by `{group}`."),
            None => format!("Points of `{y}` over `{x}`."),
        },
        ViewKind::BarChart {
            group_by,
            value,
            aggregate,
        } => match (aggregate, value) {
            (Aggregate::Count, _) => format!("Bars showing item count by `{group_by}`."),
            (agg, Some(value)) => {
                format!("Bars showing {agg} of `{value}` by `{group_by}`.")
            }
            (agg, None) => format!("Bars showing {agg} by `{group_by}`."),
        },
        ViewKind::Workload {
            start, end, effort, ..
        } => {
            format!(
                "Daily workload: `{effort}` distributed uniformly across each item's working days in `{start}`–`{end}`, summed per day."
            )
        }
        ViewKind::Heatmap {
            x,
            y,
            value,
            aggregate,
            ..
        } => match (aggregate, value) {
            (Aggregate::Count, _) => {
                format!("Cell intensity is the count of items grouped by `{x}` × `{y}`.")
            }
            (agg, Some(value)) => {
                format!("Cell intensity is the {agg} of `{value}` grouped by `{x}` × `{y}`.")
            }
            (agg, None) => format!("Cell intensity is the {agg} grouped by `{x}` × `{y}`."),
        },
    }
}

/// Pick the input-mode phrase shared by every gantt-family renderer.
///
/// Three modes, mirroring the validated combinations in `views_check`:
/// `start+end`, `start+duration`, `start+after+duration`. Caller appends
/// any partition or grouping suffix.
fn gantt_input_mode_prefix(
    start: &str,
    end: Option<&str>,
    duration: Option<&str>,
    after: Option<&str>,
) -> String {
    match (end, duration, after) {
        (Some(end), None, None) => {
            format!("Timeline of items from `{start}` to `{end}`")
        }
        (None, Some(duration), None) => {
            format!("Timeline of items starting at `{start}` for `{duration}` each")
        }
        (None, Some(duration), Some(after)) => {
            format!(
                "Timeline of items starting at `max({start}, predecessor end)` for `{duration}` each; predecessors from `{after}`"
            )
        }
        // Other combinations are rejected by `views_check`; reachable only
        // if validation was bypassed. Best-effort fallback.
        _ => format!("Timeline of items anchored at `{start}`"),
    }
}

// ── Tests ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use workdown_core::model::views::{DisplayConfig, View, ViewKind};

    fn view(kind: ViewKind) -> View {
        View {
            id: "v".into(),
            where_clauses: vec![],
            sort_keys: vec![],
            section: None,
            quick_filter: None,
            display: DisplayConfig::default(),
            kind,
        }
    }

    #[test]
    fn board_describes_grouping_field() {
        let v = view(ViewKind::Board {
            field: "status".into(),
        });
        assert_eq!(
            description_for(&v),
            "Cards grouped into columns by `status`."
        );
    }

    #[test]
    fn sort_keys_append_an_order_sentence_where_items_follow_them() {
        let mut board = view(ViewKind::Board {
            field: "status".into(),
        });
        board.sort_keys = vec!["priority:desc".into(), "created".into()];
        assert_eq!(
            description_for(&board),
            "Cards grouped into columns by `status`. Ordered by `priority` descending, then `created`."
        );

        let mut table = view(ViewKind::Table);
        table.sort_keys = vec!["created:desc".into()];
        assert_eq!(description_for(&table), "Ordered by `created` descending.");

        let mut gantt = view(ViewKind::Gantt {
            start: "start".into(),
            end: Some("end".into()),
            duration: None,
            after: None,
            group: None,
        });
        gantt.sort_keys = vec!["created".into()];
        assert_eq!(
            description_for(&gantt),
            "Timeline of items from `start` to `end`."
        );
    }

    #[test]
    fn tree_describes_link_field() {
        let v = view(ViewKind::Tree {
            field: "parent".into(),
        });
        assert_eq!(
            description_for(&v),
            "Hierarchical outline following `parent` upward to roots."
        );
    }

    #[test]
    fn graph_without_group_by_omits_nesting_phrase() {
        let v = view(ViewKind::Graph {
            field: "depends_on".into(),
            group_by: None,
        });
        assert_eq!(
            description_for(&v),
            "Directed graph of items connected through `depends_on`. An arrow from A to B means B is in A's `depends_on`."
        );
    }

    #[test]
    fn graph_with_group_by_appends_nesting_phrase() {
        let v = view(ViewKind::Graph {
            field: "depends_on".into(),
            group_by: Some("parent".into()),
        });
        assert_eq!(
            description_for(&v),
            "Directed graph of items connected through `depends_on`, nested by `parent`. An arrow from A to B means B is in A's `depends_on`."
        );
    }

    #[test]
    fn table_returns_empty() {
        let v = view(ViewKind::Table);
        assert_eq!(description_for(&v), "");
    }

    #[test]
    fn gantt_start_end_mode() {
        let v = view(ViewKind::Gantt {
            start: "start_date".into(),
            end: Some("end_date".into()),
            duration: None,
            after: None,
            group: None,
        });
        assert_eq!(
            description_for(&v),
            "Timeline of items from `start_date` to `end_date`."
        );
    }

    #[test]
    fn gantt_start_duration_mode() {
        let v = view(ViewKind::Gantt {
            start: "start_date".into(),
            end: None,
            duration: Some("duration".into()),
            after: None,
            group: None,
        });
        assert_eq!(
            description_for(&v),
            "Timeline of items starting at `start_date` for `duration` each."
        );
    }

    #[test]
    fn gantt_after_mode() {
        let v = view(ViewKind::Gantt {
            start: "start_date".into(),
            end: None,
            duration: Some("duration".into()),
            after: Some("depends_on".into()),
            group: None,
        });
        assert_eq!(
            description_for(&v),
            "Timeline of items starting at `max(start_date, predecessor end)` for `duration` each; predecessors from `depends_on`."
        );
    }

    #[test]
    fn gantt_with_group_appends_grouped_by() {
        let v = view(ViewKind::Gantt {
            start: "start_date".into(),
            end: Some("end_date".into()),
            duration: None,
            after: None,
            group: Some("type".into()),
        });
        assert_eq!(
            description_for(&v),
            "Timeline of items from `start_date` to `end_date`, grouped by `type`."
        );
    }

    #[test]
    fn gantt_by_initiative_partition_phrase() {
        let v = view(ViewKind::GanttByInitiative {
            start: "start_date".into(),
            end: Some("end_date".into()),
            duration: None,
            after: None,
            root_link: "parent".into(),
        });
        assert_eq!(
            description_for(&v),
            "Timeline of items from `start_date` to `end_date`, partitioned by top-level ancestor in `parent` — one chart per initiative."
        );
    }

    #[test]
    fn line_chart_without_group() {
        let v = view(ViewKind::LineChart {
            x: "estimate".into(),
            y: "actual".into(),
            group: None,
        });
        assert_eq!(description_for(&v), "Points of `actual` over `estimate`.");
    }

    #[test]
    fn line_chart_with_group_appends_split_phrase() {
        let v = view(ViewKind::LineChart {
            x: "estimate".into(),
            y: "actual".into(),
            group: Some("team".into()),
        });
        assert_eq!(
            description_for(&v),
            "Points of `actual` over `estimate`, split into series by `team`."
        );
    }

    #[test]
    fn treemap_describes_size_and_group_fields() {
        let v = view(ViewKind::Treemap {
            group: "parent".into(),
            size: "effort".into(),
        });
        assert_eq!(
            description_for(&v),
            "Hierarchical breakdown of `effort` summed up the `parent` chain."
        );
    }

    #[test]
    fn gantt_by_depth_partition_phrase() {
        let v = view(ViewKind::GanttByDepth {
            start: "start_date".into(),
            end: Some("end_date".into()),
            duration: None,
            after: None,
            depth_link: "parent".into(),
        });
        assert_eq!(
            description_for(&v),
            "Timeline of items from `start_date` to `end_date`, partitioned by depth in `parent` — one chart per level (0 = roots, 1 = children, ...)."
        );
    }

    #[test]
    fn bar_chart_count_form() {
        let v = view(ViewKind::BarChart {
            group_by: "status".into(),
            value: None,
            aggregate: Aggregate::Count,
        });
        assert_eq!(description_for(&v), "Bars showing item count by `status`.");
    }

    #[test]
    fn bar_chart_aggregate_with_value_form() {
        let v = view(ViewKind::BarChart {
            group_by: "status".into(),
            value: Some("points".into()),
            aggregate: Aggregate::Sum,
        });
        assert_eq!(
            description_for(&v),
            "Bars showing sum of `points` by `status`."
        );
    }

    #[test]
    fn workload_describes_effort_and_date_window() {
        let v = view(ViewKind::Workload {
            start: "start_date".into(),
            end: "end_date".into(),
            effort: "effort".into(),
            working_days: None,
        });
        assert_eq!(
            description_for(&v),
            "Daily workload: `effort` distributed uniformly across each item's working days in `start_date`–`end_date`, summed per day."
        );
    }

    #[test]
    fn heatmap_count_form() {
        let v = view(ViewKind::Heatmap {
            x: "status".into(),
            y: "team".into(),
            value: None,
            aggregate: Aggregate::Count,
            bucket: None,
        });
        assert_eq!(
            description_for(&v),
            "Cell intensity is the count of items grouped by `status` × `team`."
        );
    }

    #[test]
    fn heatmap_aggregate_with_value_form() {
        let v = view(ViewKind::Heatmap {
            x: "status".into(),
            y: "team".into(),
            value: Some("points".into()),
            aggregate: Aggregate::Sum,
            bucket: None,
        });
        assert_eq!(
            description_for(&v),
            "Cell intensity is the sum of `points` grouped by `status` × `team`."
        );
    }
}
