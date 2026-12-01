//! View data extraction.
//!
//! Reads work items + a view configuration and produces a [`ViewData`]
//! struct that both Markdown renderers and the live web server consume.
//! This is the single piece of business logic for visualization; formatters
//! and endpoints above this layer are pure presentation over the extracted
//! struct.
//!
//! Field references, slot/type mismatches, and `where`-clause syntax
//! are validated by `views_check`, and [`extract`] takes a
//! [`CheckedView`] rather than a bare view so that having run it is a
//! precondition the caller cannot skip. Extraction assumes those
//! invariants hold; violating them is a programming error and panics.
//! The `CheckedView` also carries the view's filter and order parsed,
//! so extractors never read the `where:` and `sort:` text themselves.
//!
//! Items that pass the filter but can't be turned into the view's natural
//! mark (a gantt bar, a chart point, a heatmap cell) end up in per-variant
//! `unplaced: Vec<UnplacedCard>` lists, carrying the reason. Renderers
//! decide whether to surface them in a separate section or ignore them.

mod aggregate;
pub mod bar_chart;
pub mod board;
pub mod color_legend;
pub mod common;
pub mod filter;
pub mod gantt;
pub mod gantt_by_depth;
pub mod gantt_by_initiative;
pub mod graph;
pub mod heatmap;
pub mod line_chart;
pub mod metric;
pub mod quick_filter;
pub mod table;
mod traverse;
pub mod tree;
pub mod treemap;
pub mod workload;

#[cfg(test)]
pub(crate) mod test_support;

use serde::Serialize;

use crate::model::calendar::WorkingCalendar;
use crate::model::diagnostic::Diagnostic;
use crate::model::resources::Resources;
use crate::model::schema::Schema;
use crate::model::schema::Severity;
use crate::model::views::{View, ViewKind};
use crate::query::parse::{parse_sort, parse_where};
use crate::query::types::{Predicate, SortSpec};
use crate::store::Store;

pub use bar_chart::{BarChartBar, BarChartData};
pub use board::{BoardColumn, BoardData};
pub use color_legend::{
    color_legend, ColorCount, ColorLegend, ColorMeaning, ConditionEntry, ValueEntry,
};
pub use common::{
    build_card, effective_fields, resolve_color_field, resolve_subtitle, resolve_title,
    resolved_background, Card, CardField, ChartValue, Column, ItemRef, SizeValue, UnplacedCard,
    UnplacedReason,
};
pub use gantt::{GanttBar, GanttData};
pub use gantt_by_depth::{GanttByDepthData, Level};
pub use gantt_by_initiative::{GanttByInitiativeData, Initiative};
pub use graph::{Edge, GraphData};
pub use heatmap::{HeatmapCell, HeatmapData};
pub use line_chart::{LineChartData, LinePoint, LineSeries};
pub use metric::{MetricData, MetricRowData};
pub use quick_filter::{QuickFilter, QuickFilterOption, QuickFilterPick};
pub use table::{TableData, TableRow};
pub use tree::{TreeData, TreeNode};
pub use treemap::{TreemapData, TreemapNode};
pub use workload::{WorkloadBucket, WorkloadData, WorkloadUnit};

/// Extracted, fully-resolved data for a single view.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ViewData {
    BarChart(BarChartData),
    Board(BoardData),
    Gantt(GanttData),
    GanttByDepth(GanttByDepthData),
    GanttByInitiative(GanttByInitiativeData),
    Graph(GraphData),
    Heatmap(HeatmapData),
    LineChart(LineChartData),
    Metric(MetricData),
    Table(TableData),
    Tree(TreeData),
    Treemap(TreemapData),
    Workload(WorkloadData),
}

impl ViewData {
    /// The ids of the items the view draws one by one — a card, a row,
    /// a node, a bar — in the order it lists them, repeats included.
    /// Unplaced items are left out: they are listed below the view,
    /// not drawn in it. The chart kinds aggregate items and draw none.
    ///
    /// Exhaustive, so a new kind has to say which of its items it
    /// draws.
    pub fn drawn_item_ids(&self) -> Vec<&str> {
        match self {
            ViewData::Board(board) => board
                .columns
                .iter()
                .flat_map(|column| &column.cards)
                .map(|card| card.id.as_str())
                .collect(),
            ViewData::Gantt(gantt) => gantt.bars.iter().map(|bar| bar.card.id.as_str()).collect(),
            ViewData::GanttByDepth(gantt) => gantt
                .levels
                .iter()
                .flat_map(|level| &level.bars)
                .map(|bar| bar.card.id.as_str())
                .collect(),
            ViewData::GanttByInitiative(gantt) => gantt
                .initiatives
                .iter()
                .flat_map(|initiative| &initiative.bars)
                .map(|bar| bar.card.id.as_str())
                .collect(),
            // `groups` lays the same items out a second time.
            ViewData::Graph(graph) => graph.nodes.iter().map(|card| card.id.as_str()).collect(),
            ViewData::Table(table) => table.rows.iter().map(|row| row.id.as_str()).collect(),
            ViewData::Tree(tree) => {
                let mut ids = Vec::new();
                for root in &tree.roots {
                    collect_tree_ids(root, &mut ids);
                }
                ids
            }
            ViewData::Treemap(treemap) => {
                let mut ids = Vec::new();
                collect_treemap_ids(&treemap.root, &mut ids);
                ids
            }
            ViewData::BarChart(_)
            | ViewData::Heatmap(_)
            | ViewData::LineChart(_)
            | ViewData::Metric(_)
            | ViewData::Workload(_) => Vec::new(),
        }
    }
}

fn collect_tree_ids<'data>(node: &'data TreeNode, ids: &mut Vec<&'data str>) {
    ids.push(node.id.as_str());
    for child in &node.children {
        collect_tree_ids(child, ids);
    }
}

fn collect_treemap_ids<'data>(node: &'data TreemapNode, ids: &mut Vec<&'data str>) {
    if let Some(card) = &node.card {
        ids.push(card.id.as_str());
    }
    for child in &node.children {
        collect_treemap_ids(child, ids);
    }
}

/// A view as the web app's view page receives it: the extracted data
/// and what frames it. The legend sits beside the data rather than in
/// it because it is the same question for every kind that tints its
/// items, answered from the schema; an extractor has nothing to add.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct ViewPage {
    pub view: ViewData,
    /// What the view's tints mean; `None` when there is nothing to
    /// explain. See [`color_legend`](color_legend::color_legend).
    pub color_legend: Option<ColorLegend>,
    /// The view's quick filter: the values on offer and the pick this
    /// page was narrowed by. `None` when the view names none (or one
    /// that cannot be used). See [`quick_filter`].
    pub quick_filter: Option<QuickFilter>,
}

/// [`extract`], plus the frame the view page shows around the data.
///
/// `pick` is what the reader chose in the view's quick filter; the view
/// is narrowed by it before anything is extracted, so the data, the
/// legend's counts and the unplaced items all describe the same items.
/// A view without a quick filter ignores it.
pub fn extract_page(
    checked: &CheckedView<'_>,
    pick: &QuickFilterPick,
    store: &Store,
    schema: &Schema,
    resources: &Resources,
    config_calendar: &WorkingCalendar,
) -> ViewPage {
    let resolved = quick_filter::resolve(checked, pick, store, schema, resources);

    let narrowed = resolved
        .as_ref()
        .and_then(|resolved| resolved.narrowing.clone())
        .map(|condition| checked.narrowed_by(condition));
    let checked = narrowed.as_ref().unwrap_or(checked);

    let view = extract(checked, store, schema, config_calendar);
    let color_legend = color_legend(checked, &view, store, schema);
    ViewPage {
        view,
        color_legend,
        quick_filter: resolved.map(|resolved| resolved.quick_filter),
    }
}

/// A view that `views_check` has cleared for extraction.
///
/// The module's precondition, made structural. [`extract`] assumes the
/// check ran and pinned no error to this view — field references
/// resolve, the slot and the field's type are a legal pairing, the
/// `where:` clauses parse. Violating that is a programming error, and
/// it surfaces as a panic deep inside one of the variant extractors.
///
/// Wrapping is the only way to obtain [`extract`]'s first argument, so
/// the assumption is something the compiler asks about rather than
/// something a doc comment asks the caller to remember.
///
/// Clearing is also where the view's filter and order are read: the
/// `where:` clauses (the view's and each metric row's) and the `sort:`
/// keys are parsed here, once, and every extractor filters with the
/// result (`filter::filtered_items`). `views.yaml` keeps them as text;
/// nothing below this type reads that text again. A condition that
/// narrows the view at request time — the quick filter's pick — joins
/// the parsed ones as a condition, so it is not limited to what the
/// clause grammar can spell.
///
/// Reads as the [`View`] it cleared: `checked.kind`, `&checked.display`.
#[derive(Clone)]
pub struct CheckedView<'a> {
    view: &'a View,
    /// The view's `where:` clauses, plus whatever narrows it at request
    /// time. All of them must match.
    conditions: Vec<Predicate>,
    /// Each metric row's own `where:` clauses, by row position. Empty
    /// for every other kind.
    row_conditions: Vec<Vec<Predicate>>,
    /// The view's `sort:` keys.
    sort: Vec<SortSpec>,
}

impl<'a> CheckedView<'a> {
    /// Clear `view` for extraction, or `None` when the check pinned an
    /// error to it.
    ///
    /// `diagnostics` must be everything [`crate::views_check::evaluate`]
    /// produced for the file `view` came from: a caller that passes a
    /// narrowed list would clear a view whose error it simply left out.
    /// A *warning* pinned to the view clears — it describes a view that
    /// renders perfectly well.
    ///
    /// A `where:` clause or `sort:` key that does not parse withholds
    /// clearance too, whatever `diagnostics` says: the check reports
    /// each as an error, so this only ever catches a caller that left
    /// that error out.
    pub fn new(view: &'a View, diagnostics: &[Diagnostic]) -> Option<Self> {
        let withheld = diagnostics.iter().any(|diagnostic| {
            diagnostic.severity == Severity::Error && diagnostic.view_id() == Some(view.id.as_str())
        });
        if withheld {
            return None;
        }

        let row_conditions = match &view.kind {
            ViewKind::Metric { metrics } => metrics
                .iter()
                .map(|row| parse_clauses(&row.where_clauses))
                .collect::<Option<Vec<_>>>()?,
            _ => Vec::new(),
        };
        let sort = view
            .sort_keys
            .iter()
            .map(|key| parse_sort(key).ok())
            .collect::<Option<Vec<_>>>()?;

        Some(Self {
            view,
            conditions: parse_clauses(&view.where_clauses)?,
            row_conditions,
            sort,
        })
    }

    /// The view this cleared.
    pub fn view(&self) -> &'a View {
        self.view
    }

    /// The same view with one more condition its items must meet.
    fn narrowed_by(&self, condition: Predicate) -> Self {
        let mut narrowed = self.clone();
        narrowed.conditions.push(condition);
        narrowed
    }
}

impl std::ops::Deref for CheckedView<'_> {
    type Target = View;

    fn deref(&self) -> &View {
        self.view
    }
}

fn parse_clauses(clauses: &[String]) -> Option<Vec<Predicate>> {
    clauses
        .iter()
        .map(|clause| parse_where(clause).ok())
        .collect()
}

/// Extract view data for rendering or JSON serialization.
///
/// Infallible by design — structural problems (invalid slot, bad field
/// reference, malformed `where` clause) are caught by `views_check`,
/// which is what a [`CheckedView`] attests to; data-level problems
/// (missing dates, invalid ranges, non-numeric aggregate inputs) live
/// in each variant's `unplaced` list.
///
/// `config_calendar` is the project-wide working calendar from
/// `config.yaml`. Workload views fall back to it when they don't set
/// their own `working_days:` override; other view kinds ignore it.
pub fn extract(
    view: &CheckedView<'_>,
    store: &Store,
    schema: &Schema,
    config_calendar: &WorkingCalendar,
) -> ViewData {
    match &view.kind {
        ViewKind::BarChart { .. } => {
            ViewData::BarChart(bar_chart::extract_bar_chart(view, store, schema))
        }
        ViewKind::Board { .. } => ViewData::Board(board::extract_board(view, store, schema)),
        ViewKind::Gantt { .. } => ViewData::Gantt(gantt::extract_gantt(view, store, schema)),
        ViewKind::GanttByDepth { .. } => {
            ViewData::GanttByDepth(gantt_by_depth::extract_gantt_by_depth(view, store, schema))
        }
        ViewKind::GanttByInitiative { .. } => ViewData::GanttByInitiative(
            gantt_by_initiative::extract_gantt_by_initiative(view, store, schema),
        ),
        ViewKind::Graph { .. } => ViewData::Graph(graph::extract_graph(view, store, schema)),
        ViewKind::Heatmap { .. } => {
            ViewData::Heatmap(heatmap::extract_heatmap(view, store, schema))
        }
        ViewKind::LineChart { .. } => {
            ViewData::LineChart(line_chart::extract_line_chart(view, store, schema))
        }
        ViewKind::Metric { .. } => ViewData::Metric(metric::extract_metric(view, store, schema)),
        ViewKind::Table => ViewData::Table(table::extract_table(view, store, schema)),
        ViewKind::Tree { .. } => ViewData::Tree(tree::extract_tree(view, store, schema)),
        ViewKind::Treemap { .. } => {
            ViewData::Treemap(treemap::extract_treemap(view, store, schema))
        }
        ViewKind::Workload { .. } => ViewData::Workload(workload::extract_workload(
            view,
            store,
            schema,
            config_calendar,
        )),
    }
}

#[cfg(test)]
mod checked_view_tests {
    use super::*;

    use std::path::PathBuf;

    use crate::model::diagnostic::{ConfigDiagnosticKind, ViewLocation};
    use crate::model::views::{DisplayConfig, ViewKind};

    /// Only the id matters here — clearance is decided by which
    /// diagnostics name the view, never by what it renders.
    fn view_named(id: &str) -> View {
        View {
            id: id.to_owned(),
            where_clauses: Vec::new(),
            sort_keys: vec![],
            section: None,
            quick_filter: None,
            display: DisplayConfig::default(),
            kind: ViewKind::Table,
        }
    }

    fn view_diagnostic(severity: Severity, kind: ConfigDiagnosticKind) -> Diagnostic {
        Diagnostic::config(severity, PathBuf::from("views.yaml"), kind)
    }

    /// A view whose config cannot produce output is not cleared.
    #[test]
    fn an_error_withholds_clearance() {
        let diagnostics = [view_diagnostic(
            Severity::Error,
            ConfigDiagnosticKind::ViewUnknownField {
                location: ViewLocation::view("board", "field"),
                field_name: "nonexistent".to_owned(),
            },
        )];
        assert!(CheckedView::new(&view_named("board"), &diagnostics).is_none());
    }

    /// …but a warning must not. A `where:` operand that can never match
    /// is worth reporting and no reason to withhold the view — hiding it
    /// would be a worse version of the silent empty view the warning
    /// exists to explain.
    #[test]
    fn a_warning_still_clears() {
        let diagnostics = [view_diagnostic(
            Severity::Warning,
            ConfigDiagnosticKind::ViewWhereUnknownValue {
                location: ViewLocation::view("board", "where"),
                raw: "status=nonsense".to_owned(),
                field_name: "status".to_owned(),
                detail: "'nonsense' is not one of: done, open".to_owned(),
            },
        )];
        assert!(CheckedView::new(&view_named("board"), &diagnostics).is_some());
    }

    /// A view carrying both is withheld on the error's account; the
    /// warning neither rescues it nor is lost from the report.
    #[test]
    fn an_error_wins_over_a_warning_on_the_same_view() {
        let diagnostics = [
            view_diagnostic(
                Severity::Warning,
                ConfigDiagnosticKind::ViewWhereUnknownValue {
                    location: ViewLocation::view("board", "where"),
                    raw: "status=nonsense".to_owned(),
                    field_name: "status".to_owned(),
                    detail: "…".to_owned(),
                },
            ),
            view_diagnostic(
                Severity::Error,
                ConfigDiagnosticKind::ViewGanttEndOrDurationRequired {
                    view_id: "board".to_owned(),
                },
            ),
        ];
        assert!(CheckedView::new(&view_named("board"), &diagnostics).is_none());
    }

    /// The filter is read when the view is cleared, so a clause that
    /// does not parse withholds clearance even from a caller that left
    /// the check's error out of `diagnostics`.
    #[test]
    fn an_unparseable_clause_withholds_clearance_on_its_own() {
        let mut view = view_named("board");
        view.where_clauses = vec!["no operator here".to_owned()];
        assert!(CheckedView::new(&view, &[]).is_none());
    }

    /// An error pinned to a *different* view says nothing about this one.
    #[test]
    fn another_views_error_does_not_withhold_clearance() {
        let diagnostics = [view_diagnostic(
            Severity::Error,
            ConfigDiagnosticKind::ViewGanttEndOrDurationRequired {
                view_id: "roadmap".to_owned(),
            },
        )];
        assert!(CheckedView::new(&view_named("board"), &diagnostics).is_some());
    }
}
