//! End-to-end tests for `workdown_core::view_data::extract`.
//!
//! Builds a realistic multi-item project on disk, loads it through the
//! same parser / store stack as the CLI, and exercises the `extract`
//! entry point on one view per type. Unit tests cover per-variant
//! semantics in detail; this file catches wiring problems (module
//! boundaries, parser ↔ extractor contracts, lifetime or trait issues)
//! that in-module fixtures can miss.
//!
//! The second half does the same for `extract_page`, the view page's
//! entry point: what a quick filter's pick does to the data and its frame.

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use workdown_core::model::calendar::WorkingCalendar;
use workdown_core::model::resources::Resources;
use workdown_core::parser::schema::load_schema;
use workdown_core::parser::views::load_views;
use workdown_core::store::Store;
use workdown_core::view_data::{
    extract, extract_page, ChartValue, CheckedView, ColorMeaning, QuickFilterPick, ViewData,
    ViewPage,
};

const SCHEMA_YAML: &str = "\
fields:
  title:
    type: string
    required: false
  status:
    type: choice
    values: [open, in_progress, done]
    required: true
    default: open
  points:
    type: integer
    required: false
  deadline:
    type: date
    required: false
  start:
    type: date
    required: false
  end:
    type: date
    required: false
  effort:
    type: integer
    required: false
  parent:
    type: link
    required: false
    allow_cycles: false
    inverse: children
  depends_on:
    type: links
    required: false
    allow_cycles: false
";

const VIEWS_YAML: &str = "\
views:
  - id: status-board
    type: board
    field: status
    display:
      title: title
  - id: item-table
    type: table
    sort: points:desc
    display:
      fields: [id, title, status, points]
  - id: hierarchy
    type: tree
    field: parent
  - id: deps
    type: graph
    field: depends_on
  - id: timeline
    type: gantt
    start: start
    end: end
    group: status
  - id: open-count
    type: metric
    where:
      - status=open
    metrics:
      - aggregate: count
  - id: points-by-status
    type: bar_chart
    group_by: status
    value: points
    aggregate: sum
  - id: workload-view
    type: workload
    start: start
    end: end
    effort: effort
  - id: deadline-progress
    type: line_chart
    x: deadline
    y: points
  - id: status-by-assignee
    type: heatmap
    x: status
    y: status
    aggregate: count
  - id: epic-treemap
    type: treemap
    group: parent
    size: points
";

fn setup_project() -> (TempDir, PathBuf) {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path().to_path_buf();

    fs::create_dir_all(root.join(".workdown")).unwrap();
    fs::create_dir_all(root.join("workdown-items")).unwrap();
    fs::write(root.join(".workdown/schema.yaml"), SCHEMA_YAML).unwrap();
    fs::write(root.join(".workdown/views.yaml"), VIEWS_YAML).unwrap();

    let items = [
        (
            "epic-auth.md",
            "---\n\
             title: Auth Epic\n\
             status: in_progress\n\
             points: 13\n\
             ---\n",
        ),
        (
            "task-login.md",
            "---\n\
             title: Implement Login\n\
             status: open\n\
             points: 5\n\
             parent: epic-auth\n\
             start: 2026-04-01\n\
             end: 2026-04-05\n\
             effort: 8\n\
             deadline: 2026-04-10\n\
             ---\n",
        ),
        (
            "task-logout.md",
            "---\n\
             title: Implement Logout\n\
             status: done\n\
             points: 3\n\
             parent: epic-auth\n\
             start: 2026-04-02\n\
             end: 2026-04-03\n\
             effort: 4\n\
             deadline: 2026-04-08\n\
             depends_on: [task-login]\n\
             ---\n",
        ),
        (
            "task-reset.md",
            "---\n\
             title: Password Reset\n\
             status: open\n\
             points: 2\n\
             parent: epic-auth\n\
             ---\n",
        ),
    ];
    for (name, content) in items {
        fs::write(root.join("workdown-items").join(name), content).unwrap();
    }

    (tmp, root)
}

#[test]
fn extract_exercises_every_variant() {
    let (_tmp, root) = setup_project();
    let schema = load_schema(&root.join(".workdown/schema.yaml")).unwrap();
    let views = load_views(&root.join(".workdown/views.yaml")).unwrap();
    let store = Store::load(&root.join("workdown-items"), &schema).unwrap();

    assert_eq!(store.len(), 4);

    let calendar = WorkingCalendar::default_business_week();
    for view in &views.views {
        // The fixture is a known-good views.yaml, so an empty
        // diagnostic list clears every view in it.
        let checked = CheckedView::new(view, &[]).expect("fixture views are valid");
        let data = extract(&checked, &store, &schema, &calendar);
        match (view.id.as_str(), &data) {
            ("status-board", ViewData::Board(board)) => {
                assert_eq!(board.field, "status");
                // Synthetic "no value" column is always appended.
                assert!(board.columns.last().unwrap().value.is_none());
                // Every item has a status, so the synthetic column is empty.
                assert!(board.columns.last().unwrap().cards.is_empty());
                let total: usize = board.columns.iter().map(|c| c.cards.len()).sum();
                assert_eq!(total, 4);
            }
            ("item-table", ViewData::Table(table)) => {
                let column_names: Vec<&str> = table
                    .columns
                    .iter()
                    .map(|column| column.name.as_str())
                    .collect();
                assert_eq!(column_names, vec!["id", "title", "status", "points"]);
                assert_eq!(table.rows.len(), 4);
                // `sort: points:desc` — 13, 5, 3, 2 — not the id order.
                let row_ids: Vec<&str> = table.rows.iter().map(|row| row.id.as_str()).collect();
                assert_eq!(
                    row_ids,
                    vec!["epic-auth", "task-login", "task-logout", "task-reset"]
                );
                // id column always produces a non-None cell.
                for row in &table.rows {
                    assert!(row.cells[0].is_some());
                }
            }
            ("hierarchy", ViewData::Tree(tree)) => {
                // Only epic-auth is a root; the three tasks are children.
                assert_eq!(tree.roots.len(), 1);
                assert_eq!(tree.roots[0].id.as_str(), "epic-auth");
                assert_eq!(tree.roots[0].children.len(), 3);
            }
            ("deps", ViewData::Graph(graph)) => {
                assert_eq!(graph.nodes.len(), 4);
                // task-logout → task-login is the only edge.
                assert_eq!(graph.edges.len(), 1);
                assert_eq!(graph.edges[0].from.as_str(), "task-logout");
                assert_eq!(graph.edges[0].to.as_str(), "task-login");
            }
            ("timeline", ViewData::Gantt(gantt)) => {
                // Two items have start+end; the rest land in unplaced.
                assert_eq!(gantt.bars.len(), 2);
                assert_eq!(gantt.unplaced.len(), 2);
            }
            ("open-count", ViewData::Metric(metric)) => {
                // where status=open → 2 items (task-login, task-reset).
                assert_eq!(metric.rows.len(), 1);
                match metric.rows[0].value {
                    Some(ChartValue::Number(n)) => assert_eq!(n, 2.0),
                    other => panic!("expected Number(2), got {other:?}"),
                }
            }
            ("points-by-status", ViewData::BarChart(bar)) => {
                // Sum of points per status: open = 5 + 2 = 7; in_progress = 13; done = 3.
                let open = bar.bars.iter().find(|b| b.group == "open").unwrap();
                assert!(matches!(open.value, ChartValue::Number(n) if (n - 7.0).abs() < 1e-9));
                let in_progress = bar.bars.iter().find(|b| b.group == "in_progress").unwrap();
                assert!(
                    matches!(in_progress.value, ChartValue::Number(n) if (n - 13.0).abs() < 1e-9)
                );
            }
            ("workload-view", ViewData::Workload(workload)) => {
                // task-login + task-logout contribute; range spans Apr 1..Apr 5.
                assert!(!workload.buckets.is_empty());
            }
            ("deadline-progress", ViewData::LineChart(line)) => {
                // task-login and task-logout have both deadline and points.
                // Ungrouped view: one no-group series holding both points.
                assert_eq!(line.series.len(), 1);
                assert_eq!(line.series[0].group, None);
                assert_eq!(line.series[0].points.len(), 2);
            }
            ("status-by-assignee", ViewData::Heatmap(heatmap)) => {
                // 3 distinct statuses, same on both axes.
                assert_eq!(heatmap.x_labels, vec!["done", "in_progress", "open"]);
                assert!(!heatmap.cells.is_empty());
            }
            ("epic-treemap", ViewData::Treemap(treemap)) => {
                // epic-auth is the only root; it has three child items with
                // points [5, 3, 2] = 10 total.
                assert_eq!(treemap.root.children.len(), 1);
                let epic = &treemap.root.children[0];
                assert_eq!(epic.card.as_ref().unwrap().id.as_str(), "epic-auth");
                let sum: f64 = epic.children.iter().map(|child| child.size.as_f64()).sum();
                assert!((sum - 10.0).abs() < 1e-9);
            }
            (id, data) => panic!("unexpected view/variant pair: id={id}, data={data:?}"),
        }
    }
}

// ── extract_page: the view page's frame ──────────────────────────────
//
// What a quick filter's pick does to a view is decided here, in core:
// the data, the legend's counts and the pick reported back all describe
// the same items. The server only passes the pick through.

const PAGE_SCHEMA_YAML: &str = "\
fields:
  status:
    type: choice
    values: [open, done]
  tint:
    type: color
    when:
      - if: status == \"done\"
        then: green
    default: gray
";

const PAGE_VIEWS_YAML: &str = "\
views:
  - id: switched
    type: table
    quick_filter: status
    display:
      fields: [id, status]
  - id: plain
    type: table
    display:
      fields: [id, status]
";

/// The view page of `view_id` for `pick`, over two done items, one open
/// item and one without a status.
fn page_of(view_id: &str, pick: &QuickFilterPick) -> ViewPage {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path();
    fs::create_dir_all(root.join("workdown-items")).unwrap();
    fs::write(root.join("schema.yaml"), PAGE_SCHEMA_YAML).unwrap();
    fs::write(root.join("views.yaml"), PAGE_VIEWS_YAML).unwrap();
    for (name, frontmatter) in [
        ("done-1.md", "status: done\n"),
        ("done-2.md", "status: done\n"),
        ("open-1.md", "status: open\n"),
        ("bare.md", ""),
    ] {
        fs::write(
            root.join("workdown-items").join(name),
            format!("---\n{frontmatter}---\n"),
        )
        .unwrap();
    }

    let schema = load_schema(&root.join("schema.yaml")).unwrap();
    let views = load_views(&root.join("views.yaml")).unwrap();
    let store = Store::load(&root.join("workdown-items"), &schema).unwrap();
    let view = views
        .views
        .iter()
        .find(|view| view.id == view_id)
        .expect("the fixture has the view");
    let checked = CheckedView::new(view, &[]).expect("fixture views are valid");

    extract_page(
        &checked,
        pick,
        &store,
        &schema,
        &Resources::default(),
        &WorkingCalendar::default_business_week(),
    )
}

fn row_ids(page: &ViewPage) -> Vec<&str> {
    match &page.view {
        ViewData::Table(table) => table.rows.iter().map(|row| row.id.as_str()).collect(),
        other => panic!("expected a table, got {other:?}"),
    }
}

/// How many items the legend counts, over all of its colors.
fn legend_item_count(page: &ViewPage) -> usize {
    let legend = page.color_legend.as_ref().expect("the view has a legend");
    match &legend.meaning {
        ColorMeaning::ByValue {
            entries, written, ..
        } => {
            entries.iter().map(|entry| entry.count).sum::<usize>()
                + written.iter().map(|entry| entry.count).sum::<usize>()
        }
        other => panic!("expected a by-value legend, got {other:?}"),
    }
}

fn value_pick(value: &str) -> QuickFilterPick {
    QuickFilterPick::Value {
        value: value.to_owned(),
    }
}

#[test]
fn a_pick_narrows_the_data_and_the_legend_together_and_is_reported_back() {
    let page = page_of("switched", &value_pick("done"));

    assert_eq!(row_ids(&page), ["done-1", "done-2"]);
    assert_eq!(legend_item_count(&page), 2);

    let quick_filter = page.quick_filter.as_ref().expect("the view has the slot");
    assert_eq!(quick_filter.field, "status");
    let offered: Vec<&str> = quick_filter
        .options
        .iter()
        .map(|option| option.value.as_str())
        .collect();
    assert_eq!(offered, ["open", "done"]);
    assert_eq!(quick_filter.picked, value_pick("done"));
}

#[test]
fn the_no_value_pick_keeps_the_items_without_one() {
    let page = page_of("switched", &QuickFilterPick::NoValue);

    assert_eq!(row_ids(&page), ["bare"]);
    assert_eq!(
        page.quick_filter.as_ref().unwrap().picked,
        QuickFilterPick::NoValue
    );
}

#[test]
fn a_pick_that_is_not_on_offer_shows_the_whole_view_and_says_so() {
    let page = page_of("switched", &value_pick("archived"));

    assert_eq!(row_ids(&page).len(), 4);
    assert_eq!(legend_item_count(&page), 4);
    assert_eq!(
        page.quick_filter.as_ref().unwrap().picked,
        QuickFilterPick::All
    );
}

#[test]
fn a_view_without_the_slot_ignores_a_pick() {
    let page = page_of("plain", &value_pick("done"));

    assert_eq!(row_ids(&page).len(), 4);
    assert!(page.quick_filter.is_none());
}
