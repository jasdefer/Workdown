//! View configuration types.
//!
//! Deserialized from `.workdown/views.yaml`. Declares persisted views that
//! `workdown render` produces static files for, and that `workdown serve`
//! exposes as live bookmarks. See `docs/views.md` for the design note.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::weekday::Weekday;

/// A parsed and validated `views.yaml` file.
///
/// Produced by [`crate::parser::views::parse_views`]. Invalid shapes
/// (missing required slots, duplicate ids) are rejected at parse time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Views {
    /// Directory (relative to project root) where `workdown render`
    /// writes the rendered view files. Sourced from the optional
    /// `directory:` key in `views.yaml`; defaults to `"views"`.
    pub output_dir: PathBuf,
    pub views: Vec<View>,
}

/// The file `workdown render` produces for one view: `<output_dir>/<id>.md`.
///
/// The single home of the naming rule — the renderer writes through it and
/// the view-write housekeeping (delete/rename removing a stale file) removes
/// through it, so the two can never disagree about where a view renders to.
/// `output_dir` is passed resolved (absolute or relative to the caller's
/// working directory), exactly as each caller already holds it.
pub fn rendered_view_path(output_dir: &std::path::Path, view_id: &str) -> PathBuf {
    output_dir.join(format!("{view_id}.md"))
}

/// A single view entry: id, optional filters, and type-specific config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub id: String,

    /// AND-combined filter expressions. Each string uses the
    /// `workdown query --where` grammar, parsed by
    /// [`crate::query::parse::parse_where`].
    pub where_clauses: Vec<String>,

    /// The order the view lists its items in: sort keys in the
    /// `workdown query --sort` grammar (`field` or `field:desc`), parsed
    /// by [`crate::query::parse::parse_sort`] and applied left to right
    /// with the item id as the final tiebreaker. Empty means id order —
    /// what every view had before the slot existed. Which kinds show it
    /// in their body is [`ViewKind::lists_in_view_order`]; every kind's
    /// unplaced footer follows it.
    pub sort_keys: Vec<String>,

    /// The section the web UI's navigation lists this view under, or
    /// `None` for a view listed on its own. Views naming the same
    /// section share one menu. Purely navigational: no extractor and no
    /// renderer reads it. Stored trimmed and never blank — the parser
    /// refuses a blank name.
    pub section: Option<String>,

    /// The field the web UI's view page offers as a quick filter: the
    /// reader picks one of its values and the view narrows to it, on
    /// top of `where_clauses`. `None` for a view without one. The pick
    /// itself is never stored here — see
    /// [`crate::view_data::quick_filter`]. `workdown render` ignores
    /// the slot and writes the view unnarrowed.
    pub quick_filter: Option<String>,

    /// Cross-cutting display roles for this view. Roles left unset here
    /// inherit the project-wide defaults from `config.yaml` — see
    /// [`View::with_display_defaults`].
    pub display: DisplayConfig,

    pub kind: ViewKind,
}

/// The cross-cutting display-role vocabulary: which schema field fills
/// each presentation role. Every kind accepts the block and renders
/// the roles in its own idiom, ignoring roles it cannot place: board,
/// tree, table, graph, and the gantts render them directly, treemap
/// labels and tints its nodes, line_chart resolves point tooltips via
/// the title role, and the remaining aggregate kinds (bar_chart,
/// heatmap, metric, workload) surface roles only on their
/// unplaced-items footer.
///
/// Every role is optional. Resolution order per role: this per-view
/// config, then `defaults.display` in `config.yaml` (merged via
/// [`View::with_display_defaults`]), then the per-kind hardcoded
/// fallback (title → item id, fields → every schema field, color →
/// the first `color`-typed field in schema order).
///
/// This one struct is every serde boundary the roles cross: the
/// `display:` block in `views.yaml` (read and written back) and the
/// `defaults.display` block in `config.yaml` — plus the TS binding
/// for the UI. Adding a role here is a compile error at every merge/check
/// site that must handle it (they destructure exhaustively).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize, ts_rs::TS)]
#[serde(default, deny_unknown_fields)]
pub struct DisplayConfig {
    /// Field whose value is each item's display title on cards, rows,
    /// nodes, and bars. Fallback: the item id.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// Field rendered as each item's secondary line, where the kind has
    /// one (card second line, graph node subtitle). Fallback: none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subtitle: Option<String>,
    /// Ordered list of fields shown as the item's detail fields — card
    /// badges, table/tree columns, graph tooltip lines. `None` means
    /// unset: inherit, or fall back to every schema field in
    /// declaration order. `Some(vec![])` is an explicit "show no
    /// fields" — quiet cards, a zero-column table — and shadows lower
    /// rungs like any other set value.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fields: Option<Vec<String>>,
    /// Which `color`-typed field tints the item's surface, or
    /// [`ColorRole::None`] to render the view untinted. Unset means
    /// inherit, then fall back to the first `color`-typed field in
    /// schema order — the behavior views had before this role existed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "string")]
    pub color: Option<ColorRole>,
}

/// The wire/YAML spelling of [`ColorRole::None`]: the one string a
/// `color` role value can carry that is not a field name. Schema
/// validation reserves it as a field name (see `parser::schema`) so the
/// sentinel can never shadow a real field — this constant ties the
/// reservation, the parse, and the serialization to one definition.
pub const COLOR_NONE_SENTINEL: &str = "none";

/// The value of the `color` display role.
///
/// In YAML and on the wire this is a plain string: a
/// field name, or [`COLOR_NONE_SENTINEL`] to disable tinting outright.
/// The sentinel is parsed here, once, so downstream code matches on a
/// real variant instead of comparing against a magic string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorRole {
    /// Tint by this schema field (must be `color`-typed; enforced by
    /// `views_check` for view-level config and by `config_check` for
    /// the config defaults; a name that slips past both is skipped
    /// at extraction time).
    Field(String),
    /// The `none` sentinel: no tint for this view, regardless of what
    /// lower rungs or the schema would resolve to.
    None,
}

impl<'de> Deserialize<'de> for ColorRole {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Ok(if value == COLOR_NONE_SENTINEL {
            ColorRole::None
        } else {
            ColorRole::Field(value)
        })
    }
}

impl Serialize for ColorRole {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            ColorRole::None => serializer.serialize_str(COLOR_NONE_SENTINEL),
            ColorRole::Field(name) => serializer.serialize_str(name),
        }
    }
}

impl View {
    /// Fill unset display roles from project-wide defaults
    /// (`defaults.display` in `config.yaml`). Per-role: a role set on
    /// the view wins; an unset role inherits the default. Applied by
    /// read paths (render, serve) before extraction — never persisted
    /// back into `views.yaml`.
    #[must_use]
    pub fn with_display_defaults(mut self, defaults: &DisplayConfig) -> Self {
        self.display = self.display.or_inherit(defaults);
        self
    }
}

impl Views {
    /// [`View::with_display_defaults`] applied to every view — the
    /// whole-file form used by `workdown render`, which merges once up
    /// front; `serve` merges per request instead, after the session
    /// override.
    #[must_use]
    pub fn with_display_defaults(mut self, defaults: &DisplayConfig) -> Self {
        self.views = self
            .views
            .into_iter()
            .map(|view| view.with_display_defaults(defaults))
            .collect();
        self
    }
}

impl DisplayConfig {
    /// Per-role merge: roles set on `self` win, unset roles inherit
    /// from `base`. The building block of the resolution chain —
    /// runtime override › view `display:` › config defaults.
    ///
    /// Destructured so a role added to the struct fails to compile
    /// here rather than silently skipping inheritance.
    #[must_use]
    pub fn or_inherit(self, base: &DisplayConfig) -> Self {
        let DisplayConfig {
            title,
            subtitle,
            fields,
            color,
        } = self;
        DisplayConfig {
            title: title.or_else(|| base.title.clone()),
            subtitle: subtitle.or_else(|| base.subtitle.clone()),
            fields: fields.or_else(|| base.fields.clone()),
            color: color.or_else(|| base.color.clone()),
        }
    }
}

/// Type-specific configuration. Each variant carries only the slots valid
/// for that view type — invalid combinations are unrepresentable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewKind {
    Board {
        field: String,
    },
    Tree {
        field: String,
    },
    Graph {
        field: String,
        /// Optional `Link` field whose chain becomes Mermaid `subgraph`
        /// nesting when the renderer emits the view. Cardinality must be
        /// single-target (one parent per item) so each item lives in
        /// exactly one box. Inverse names are rejected by `views_check`.
        group_by: Option<String>,
    },
    /// Columns come from the `fields` display role — see
    /// [`DisplayConfig::fields`].
    Table,
    Gantt {
        start: String,
        /// Date field naming the bar's end. Mutually exclusive with
        /// `duration`: exactly one is set per view, enforced by
        /// `views_check`.
        end: Option<String>,
        /// Duration field used to compute the bar's end as
        /// `start + duration`. Mutually exclusive with `end`.
        duration: Option<String>,
        /// Optional links-typed field naming each item's predecessors.
        /// When set, the view runs in after-mode: each item's start is
        /// `max(start_field?, max(pred.end))`. Requires `duration`,
        /// forbids `end`. Field must be `Link` or `Links` with
        /// `allow_cycles: false`. Cross-checked in `views_check`.
        after: Option<String>,
        group: Option<String>,
    },
    /// Gantt partitioned by initiative: one chart per top-level ancestor
    /// of `root_link`. Per-bar resolution mirrors `Gantt` (same three
    /// input recipes); items are bucketed by walking `root_link` upward
    /// against the full store, so chains span filter boundaries. No
    /// per-chart `group` slot — each chart is already scoped to one
    /// initiative.
    GanttByInitiative {
        start: String,
        end: Option<String>,
        duration: Option<String>,
        after: Option<String>,
        /// Single-target `Link` field whose chain is walked upward to
        /// find each item's initiative root. Must have
        /// `allow_cycles: false` and not be an inverse name. Validated
        /// in `views_check`.
        root_link: String,
    },
    /// Gantt partitioned by depth: one chart per non-empty depth level
    /// of `depth_link` (level 0 = roots, level 1 = direct children, etc.).
    /// Per-bar resolution mirrors `Gantt` (same three input recipes);
    /// each item's depth is computed by walking `depth_link` upward
    /// against the full store, so chains span filter boundaries. No
    /// per-chart `group` slot — each chart is already scoped to one
    /// level.
    GanttByDepth {
        start: String,
        end: Option<String>,
        duration: Option<String>,
        after: Option<String>,
        /// Single-target `Link` field whose chain is walked upward to
        /// determine each item's depth. Must have `allow_cycles: false`
        /// and not be an inverse name. Validated in `views_check`.
        depth_link: String,
    },
    BarChart {
        group_by: String,
        value: Option<String>,
        aggregate: Aggregate,
    },
    LineChart {
        x: String,
        y: String,
        /// Optional categorical or link field that splits points into
        /// multiple series. Items missing the value plot in a synthetic
        /// `(no <field>)` series. Field type must be `choice`,
        /// `multichoice`, `string`, `list`, `link`, or `links`,
        /// validated in `views_check`.
        group: Option<String>,
    },
    Workload {
        start: String,
        end: String,
        effort: String,
        /// Per-view override of the project's working calendar. When
        /// `None`, the extractor uses the project-level calendar from
        /// `config.yaml` (or its Monday–Friday default).
        working_days: Option<Vec<Weekday>>,
    },
    /// One file per metric view, containing a stat-row table. Each
    /// [`MetricRow`] is one labelled aggregate. Per-row `where` clauses
    /// AND-combine with the view-level filter so different rows can
    /// scope to different item subsets.
    Metric {
        metrics: Vec<MetricRow>,
    },
    Treemap {
        group: String,
        size: String,
    },
    Heatmap {
        x: String,
        y: String,
        value: Option<String>,
        aggregate: Aggregate,
        bucket: Option<Bucket>,
    },
}

/// One row within a metric view: a labelled aggregate over a (possibly
/// further-filtered) subset of the view's items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricRow {
    /// Display label for the row. When `None`, the extractor generates
    /// one from the aggregate and value field (e.g. `"Sum of points"`,
    /// or `"Count"` when there's no value field).
    pub label: Option<String>,
    pub aggregate: Aggregate,
    /// Field whose values are aggregated. Required for sum/avg/min/max,
    /// forbidden for count (cross-checked in `views_check`).
    pub value: Option<String>,
    /// Per-row filter expressions, AND-combined with the view-level
    /// `where_clauses` before aggregation.
    pub where_clauses: Vec<String>,
}

/// Compact descriptor for a configured view — the wire shape
/// `GET /api/views` returns. Carries only what a navigation list needs:
/// the id, an optional display title (naming the view itself, distinct
/// from the per-item `title` display role), and the [`ViewType`]
/// discriminant. Excludes per-kind config so the wire response doesn't
/// track internal model evolution.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct ViewSummary {
    pub id: String,
    /// View-level display title. Currently always `None` — no source
    /// in `views.yaml` yet; UI prettifies `id` when this is unset. A
    /// future `display_title:` field could populate it without changing
    /// the wire shape.
    pub title: Option<String>,
    pub kind: ViewType,
    /// The view's `section:`, by which the navigation gathers views
    /// into one menu; `None` for a view listed on its own.
    pub section: Option<String>,
}

impl View {
    /// Compact summary of this view for navigation-list responses.
    pub fn summary(&self) -> ViewSummary {
        ViewSummary {
            id: self.id.clone(),
            title: None,
            kind: self.kind.view_type(),
            section: self.section.clone(),
        }
    }
}

impl ViewKind {
    /// The [`ViewType`] discriminant for this view configuration.
    pub fn view_type(&self) -> ViewType {
        match self {
            Self::Board { .. } => ViewType::Board,
            Self::Tree { .. } => ViewType::Tree,
            Self::Graph { .. } => ViewType::Graph,
            Self::Table => ViewType::Table,
            Self::Gantt { .. } => ViewType::Gantt,
            Self::GanttByInitiative { .. } => ViewType::GanttByInitiative,
            Self::GanttByDepth { .. } => ViewType::GanttByDepth,
            Self::BarChart { .. } => ViewType::BarChart,
            Self::LineChart { .. } => ViewType::LineChart,
            Self::Workload { .. } => ViewType::Workload,
            Self::Metric { .. } => ViewType::Metric,
            Self::Treemap { .. } => ViewType::Treemap,
            Self::Heatmap { .. } => ViewType::Heatmap,
        }
    }

    /// Whether this kind lists its items in the view's order — the
    /// `sort_keys`, or id order when there are none — as the filter stage
    /// hands them over: board cards within a column, table rows, tree
    /// roots and siblings, graph nodes.
    ///
    /// False for a kind whose items have an intrinsic order of their own
    /// (gantt bars by time, treemap nodes by size) or no item list at all
    /// (charts, workload, metric aggregate), where the order reaches only
    /// the unplaced footer. The caption that names the order is written
    /// for the kinds that answer true, so a reader of the rendered file
    /// is never told about an order the body does not show.
    ///
    /// An exhaustive match, so a new kind has to answer the question.
    pub fn lists_in_view_order(&self) -> bool {
        match self {
            Self::Board { .. } | Self::Tree { .. } | Self::Graph { .. } | Self::Table => true,
            Self::Gantt { .. }
            | Self::GanttByInitiative { .. }
            | Self::GanttByDepth { .. }
            | Self::BarChart { .. }
            | Self::LineChart { .. }
            | Self::Workload { .. }
            | Self::Metric { .. }
            | Self::Treemap { .. }
            | Self::Heatmap { .. } => false,
        }
    }
}

/// The v1 view types.
///
/// `VariantArray` supplies `ViewType::VARIANTS`, the list the drift
/// guards for `views.schema.json` and the views guide compare against.
/// Derived rather than written out, so a fourteenth kind reaches every
/// guard without being added anywhere.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, ts_rs::TS, strum::VariantArray,
)]
#[serde(rename_all = "snake_case")]
pub enum ViewType {
    Board,
    Tree,
    Graph,
    Table,
    Gantt,
    GanttByInitiative,
    GanttByDepth,
    BarChart,
    LineChart,
    Workload,
    Metric,
    Treemap,
    Heatmap,
}

impl std::fmt::Display for ViewType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Board => "board",
            Self::Tree => "tree",
            Self::Graph => "graph",
            Self::Table => "table",
            Self::Gantt => "gantt",
            Self::GanttByInitiative => "gantt_by_initiative",
            Self::GanttByDepth => "gantt_by_depth",
            Self::BarChart => "bar_chart",
            Self::LineChart => "line_chart",
            Self::Workload => "workload",
            Self::Metric => "metric",
            Self::Treemap => "treemap",
            Self::Heatmap => "heatmap",
        };
        f.write_str(s)
    }
}

/// Aggregation functions used by chart / metric views.
///
/// `VariantArray` supplies `Aggregate::VARIANTS`, which
/// `model::view_slots` iterates to check that the `value:` slot offers
/// every type some function accepts.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, ts_rs::TS, strum::VariantArray,
)]
#[serde(rename_all = "lowercase")]
pub enum Aggregate {
    Count,
    Sum,
    Avg,
    Min,
    Max,
}

impl std::fmt::Display for Aggregate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Count => "count",
            Self::Sum => "sum",
            Self::Avg => "avg",
            Self::Min => "min",
            Self::Max => "max",
        };
        f.write_str(s)
    }
}

/// Date bucketing for heatmap axes bound to date fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, ts_rs::TS)]
#[serde(rename_all = "lowercase")]
pub enum Bucket {
    Day,
    Week,
    Month,
}

impl std::fmt::Display for Bucket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
        };
        f.write_str(s)
    }
}

// ── Tests ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use strum::VariantArray;

    #[test]
    fn color_role_deserializes_sentinel_and_field() {
        // JSON deserializes through the same derive as views.yaml — the
        // sentinel is parsed at this boundary, once.
        let config: DisplayConfig = serde_json::from_str(r#"{"color": "none"}"#).unwrap();
        assert_eq!(config.color, Some(ColorRole::None));

        let config: DisplayConfig = serde_json::from_str(r#"{"color": "team_color"}"#).unwrap();
        assert_eq!(config.color, Some(ColorRole::Field("team_color".into())));

        let config: DisplayConfig = serde_json::from_str(r#"{"color": null}"#).unwrap();
        assert_eq!(config.color, None, "null means unset, not the sentinel");
    }

    #[test]
    fn or_inherit_color_unset_inherits_and_none_shadows() {
        let base = DisplayConfig {
            color: Some(ColorRole::Field("team_color".into())),
            ..DisplayConfig::default()
        };

        let unset = DisplayConfig::default().or_inherit(&base);
        assert_eq!(unset.color, Some(ColorRole::Field("team_color".into())));

        // An explicit `color: none` is a set value — it must shadow an
        // inherited field, not be treated as "nothing here, inherit".
        let off = DisplayConfig {
            color: Some(ColorRole::None),
            ..DisplayConfig::default()
        }
        .or_inherit(&base);
        assert_eq!(off.color, Some(ColorRole::None));
    }

    #[test]
    fn or_inherit_text_roles_unset_inherit_and_set_wins() {
        let base = DisplayConfig {
            title: Some("title".into()),
            subtitle: Some("status".into()),
            ..DisplayConfig::default()
        };

        let unset = DisplayConfig::default().or_inherit(&base);
        assert_eq!(unset.title.as_deref(), Some("title"));
        assert_eq!(unset.subtitle.as_deref(), Some("status"));

        let own_title = DisplayConfig {
            title: Some("assignee".into()),
            ..DisplayConfig::default()
        }
        .or_inherit(&base);
        assert_eq!(own_title.title.as_deref(), Some("assignee"));
        assert_eq!(
            own_title.subtitle.as_deref(),
            Some("status"),
            "unset roles inherit independently of set ones"
        );
    }

    #[test]
    fn views_with_display_defaults_merges_per_view() {
        // The whole-file merge `workdown render` applies once up front:
        // each view inherits per role, so a view with its own title
        // keeps it while a bare view picks up the default.
        let bare = View {
            id: "bare".into(),
            where_clauses: vec![],
            sort_keys: vec![],
            section: None,
            quick_filter: None,
            display: DisplayConfig::default(),
            kind: ViewKind::Table,
        };
        let own = View {
            id: "own".into(),
            where_clauses: vec![],
            sort_keys: vec![],
            section: None,
            quick_filter: None,
            display: DisplayConfig {
                title: Some("assignee".into()),
                ..DisplayConfig::default()
            },
            kind: ViewKind::Table,
        };
        let views = Views {
            output_dir: std::path::PathBuf::from("views"),
            views: vec![bare, own],
        };

        let defaults = DisplayConfig {
            title: Some("title".into()),
            ..DisplayConfig::default()
        };
        let merged = views.with_display_defaults(&defaults);

        assert_eq!(merged.views[0].display.title.as_deref(), Some("title"));
        assert_eq!(merged.views[1].display.title.as_deref(), Some("assignee"));
    }

    #[test]
    fn or_inherit_fields_unset_inherits_and_empty_shadows() {
        let base = DisplayConfig {
            fields: Some(vec!["status".into()]),
            ..DisplayConfig::default()
        };

        let unset = DisplayConfig::default().or_inherit(&base);
        assert_eq!(unset.fields, Some(vec!["status".into()]));

        // An explicit `fields: []` means "show no fields" — a set value
        // that shadows the inherited list, not an unset marker.
        let none_shown = DisplayConfig {
            fields: Some(vec![]),
            ..DisplayConfig::default()
        }
        .or_inherit(&base);
        assert_eq!(none_shown.fields, Some(vec![]));
    }

    #[test]
    fn view_type_display_matches_its_serde_name() {
        // Two hand-written name lists: `#[serde(rename_all)]` reads and
        // writes `views.yaml`, the `Display` impl names the kind in
        // diagnostics. Nothing but this test stops them drifting apart —
        // and the drift guards for the JSON schema and the views guide
        // read the names through `Display`.
        for &kind in ViewType::VARIANTS {
            let written = kind.to_string();
            let parsed = serde_json::to_value(kind).expect("a view type serializes");
            assert_eq!(
                parsed.as_str(),
                Some(written.as_str()),
                "ViewType::{kind:?} serializes as {parsed} but displays as `{written}`"
            );
        }
    }
}
