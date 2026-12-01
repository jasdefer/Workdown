//! Filter wiring: produces the filtered, ordered item set for a view.
//!
//! Reuses the query engine so every view sees the same filter and sort
//! semantics as `workdown query --where` and `--sort`. Items come back in
//! the view's order — its `sort:` keys applied left to right, the id as
//! the final tiebreaker, or plain id order when the slot is absent — and
//! that is the one place the order is decided: per-variant extractors
//! preserve it (board cards within a column, table rows, graph nodes),
//! re-derive it for items they discover elsewhere (tree children, via
//! `ViewOrder` in the `common` module), or replace it where the kind has an
//! intrinsic order of its own (gantt bars by time, treemap nodes by size).
//!
//! Nothing here parses: the conditions and the sort keys arrive parsed
//! in the [`CheckedView`], which read them once when it cleared the view.

use crate::model::schema::Schema;
use crate::model::WorkItem;
use crate::query::engine::filter_and_sort;
use crate::query::types::{Predicate, QueryRequest};
use crate::store::Store;

use super::CheckedView;

/// Return the items meeting the view's conditions, in the view's order.
pub fn filtered_items<'store>(
    view: &CheckedView<'_>,
    store: &'store Store,
    schema: &Schema,
) -> Vec<&'store WorkItem> {
    run_filter(view, &[], store, schema)
}

/// Like [`filtered_items`], narrowed further by the `where:` clauses of
/// the metric row at `row_index` — each row of a metric view scopes to
/// its own subset of the view's items.
///
/// Panics when the view has no such row: the caller iterates the rows
/// the `CheckedView` was built from.
pub fn filtered_items_of_row<'store>(
    view: &CheckedView<'_>,
    row_index: usize,
    store: &'store Store,
    schema: &Schema,
) -> Vec<&'store WorkItem> {
    run_filter(view, &view.row_conditions[row_index], store, schema)
}

fn run_filter<'store>(
    view: &CheckedView<'_>,
    row_conditions: &[Predicate],
    store: &'store Store,
    schema: &Schema,
) -> Vec<&'store WorkItem> {
    let mut conditions: Vec<Predicate> = view.conditions.clone();
    conditions.extend(row_conditions.iter().cloned());
    let predicate = match conditions.len() {
        0 => None,
        1 => conditions.pop(),
        _ => Some(Predicate::And(conditions)),
    };
    let request = QueryRequest {
        predicate,
        search: vec![],
        sort: view.sort.clone(),
        fields: vec![],
    };
    // The sorter breaks every remaining tie by id, so no keys at all is
    // plain id order — nothing to add here.
    let (_columns, items) = filter_and_sort(&request, store, schema)
        .expect("views_check validates where clauses before extraction");
    items
}

// ── Tests ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    use crate::model::schema::FieldTypeConfig;
    use crate::model::views::{Aggregate, DisplayConfig, MetricRow, View, ViewKind};
    use crate::model::FieldValue;
    use crate::view_data::test_support::{checked, make_item, make_schema, make_store};

    fn table_view(sort: Vec<&str>) -> View {
        View {
            id: "t".into(),
            where_clauses: vec![],
            sort_keys: sort.into_iter().map(str::to_owned).collect(),
            section: None,
            quick_filter: None,
            display: DisplayConfig::default(),
            kind: ViewKind::Table,
        }
    }

    fn date(day: u32) -> FieldValue {
        FieldValue::Date(NaiveDate::from_ymd_opt(2026, 10, day).unwrap())
    }

    /// Three items whose id order (a, b, c) disagrees with their
    /// `created` order (b, c, a) and whose `points` tie in pairs, so each
    /// assertion below can tell one order from the other.
    fn store() -> (crate::model::schema::Schema, Store) {
        let schema = make_schema(vec![
            ("created", FieldTypeConfig::Date),
            (
                "points",
                FieldTypeConfig::Integer {
                    min: None,
                    max: None,
                },
            ),
        ]);
        let store = make_store(
            &schema,
            vec![
                make_item(
                    "a",
                    vec![("created", date(30)), ("points", FieldValue::Integer(1))],
                    "",
                ),
                make_item(
                    "b",
                    vec![("created", date(10)), ("points", FieldValue::Integer(2))],
                    "",
                ),
                make_item(
                    "c",
                    vec![("created", date(20)), ("points", FieldValue::Integer(2))],
                    "",
                ),
            ],
        );
        (schema, store)
    }

    fn ids(items: &[&WorkItem]) -> Vec<String> {
        items
            .iter()
            .map(|item| item.id.as_str().to_owned())
            .collect()
    }

    #[test]
    fn absent_sort_is_id_order() {
        let (schema, store) = store();
        let items = filtered_items(&checked(&table_view(vec![])), &store, &schema);
        assert_eq!(ids(&items), ["a", "b", "c"]);
    }

    #[test]
    fn sort_key_orders_by_the_field_with_direction() {
        let (schema, store) = store();
        let ascending = filtered_items(&checked(&table_view(vec!["created"])), &store, &schema);
        assert_eq!(ids(&ascending), ["b", "c", "a"]);
        let descending =
            filtered_items(&checked(&table_view(vec!["created:desc"])), &store, &schema);
        assert_eq!(ids(&descending), ["a", "c", "b"]);
    }

    #[test]
    fn later_keys_break_ties_and_id_breaks_the_last() {
        let (schema, store) = store();
        let items = filtered_items(
            &checked(&table_view(vec!["points:desc", "created:desc"])),
            &store,
            &schema,
        );
        // b and c tie on points; created:desc puts c first; a trails.
        assert_eq!(ids(&items), ["c", "b", "a"]);
        let by_points_only =
            filtered_items(&checked(&table_view(vec!["points:desc"])), &store, &schema);
        // Same tie, no second key: the id decides.
        assert_eq!(ids(&by_points_only), ["b", "c", "a"]);
    }

    #[test]
    fn a_metric_rows_own_clauses_narrow_further_and_keep_the_view_order() {
        let (schema, store) = store();
        let view = View {
            kind: ViewKind::Metric {
                metrics: vec![MetricRow {
                    label: None,
                    aggregate: Aggregate::Count,
                    value: None,
                    where_clauses: vec!["points=2".to_owned()],
                }],
            },
            ..table_view(vec!["created:desc"])
        };
        let items = filtered_items_of_row(&checked(&view), 0, &store, &schema);
        assert_eq!(ids(&items), ["c", "b"]);
    }
}
