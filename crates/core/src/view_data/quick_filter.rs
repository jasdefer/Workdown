//! The quick filter: one view, looked at once per value of a field.
//!
//! A view names a field in its `quick_filter:` slot. The web app's view
//! page then offers that field's values next to "All" and "No value",
//! and the reader's pick narrows the view on top of its `where:` — the
//! same board once per person, without a copy of the view per person.
//! Nothing about a pick is ever written to `views.yaml`.
//!
//! This module answers the two questions the page has: which values
//! there are to pick ([`QuickFilter::options`]), and what a pick means
//! for the view — one more condition beside its `where:` clauses,
//! evaluated by the same engine, so a pick filters exactly like
//! `field=value` (or `!field?`) written by a person. The condition is
//! built as a condition, never as clause text, so any value an item
//! holds can be picked, whatever characters it contains.
//!
//! Where the values come from is the field's [`value_source`], the
//! rule every value picker in the tool follows:
//!
//! - a resource section's entries, labelled with each entry's `name`;
//! - a `choice` or `multichoice` field's declared `values`;
//! - yes and no, for a `boolean`;
//! - for everything else — a relation, a tag list, a free string — the
//!   values the view's own items hold (what its `where:` lets through),
//!   sorted. A relation's source is every item of the project; a quick
//!   filter offers only the ones this view would show something for.
//!
//! A pick that is not among the options — a person who left the
//! resource list, an epic whose last item moved on — resolves to "All"
//! rather than to an empty view nobody can explain. The page reads the
//! resolved pick back from [`QuickFilter::picked`] and forgets a
//! remembered choice that no longer exists.
//!
//! A slot that names an unknown field, or one of a type that cannot be
//! picked from ([`view_slots::QUICK_FILTER`]), is a `views_check`
//! *warning*: the view itself is fine, so it renders, without a quick
//! filter. That is why resolution here returns `None` instead of
//! assuming the slot was validated. Both ask
//! [`SlotSpec::fit`](view_slots::SlotSpec::fit), so the warning and the
//! missing quick filter always go together.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::filter::filtered_items;
use super::CheckedView;
use crate::model::resources::Resources;
use crate::model::schema::{FieldDefinition, Schema};
use crate::model::view_slots;
use crate::query::types::{Comparison, FieldReference, Operand, Operator, Predicate};
use crate::store::Store;
use crate::value_source::{held_values, value_source, ValueSource};

/// What the reader picked in a view's quick filter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QuickFilterPick {
    /// No narrowing: the view as `views.yaml` defines it.
    #[default]
    All,
    /// Only the items that have no value in the field.
    NoValue,
    /// Only the items holding this value. For a multi-valued field
    /// (`multichoice`, `list`, `links`), the items that have it among
    /// their values.
    Value { value: String },
}

/// One value the quick filter offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct QuickFilterOption {
    /// The value as items store it, and as a pick names it.
    pub value: String,
    /// How the value reads on the page: a resource entry's `name`,
    /// otherwise the value itself.
    pub label: String,
}

/// A view's quick filter as the view page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct QuickFilter {
    /// The field the view switches by.
    pub field: String,
    /// The values on offer, in the order the page lists them. "All" and
    /// "No value" are not in here; the page always offers both.
    pub options: Vec<QuickFilterOption>,
    /// The pick this response was narrowed by — the requested one, or
    /// [`QuickFilterPick::All`] when that named a value not on offer.
    pub picked: QuickFilterPick,
}

/// A view's quick filter resolved against one request.
pub(super) struct Resolved {
    pub quick_filter: QuickFilter,
    /// The condition the pick adds to the view's own; `None` for "All".
    pub narrowing: Option<Predicate>,
}

/// Resolve `view`'s quick filter for the pick a request carries.
///
/// `None` when the view has no quick filter, or names a field the slot
/// does not take (see the module docs).
pub(super) fn resolve(
    view: &CheckedView<'_>,
    requested: &QuickFilterPick,
    store: &Store,
    schema: &Schema,
    resources: &Resources,
) -> Option<Resolved> {
    let field = view.quick_filter.as_deref()?;
    // The same question `views_check` words its warning from, asked of
    // the same rule — a slot the check warned about is left out here.
    view_slots::QUICK_FILTER.fit(field, schema).ok()?;
    let definition = schema.fields.get(field)?;

    let options = options_for(view, field, definition, store, schema, resources);
    let picked = match requested {
        QuickFilterPick::Value { value }
            if !options.iter().any(|option| &option.value == value) =>
        {
            QuickFilterPick::All
        }
        on_offer => on_offer.clone(),
    };
    let narrowing = condition_of(&picked, field);

    Some(Resolved {
        quick_filter: QuickFilter {
            field: field.to_owned(),
            options,
            picked,
        },
        narrowing,
    })
}

/// The condition a pick puts on the view's items; `None` for "All".
/// The same two shapes the `where:` grammar reads `field=value` and
/// `!field?` as.
fn condition_of(pick: &QuickFilterPick, field: &str) -> Option<Predicate> {
    let field = FieldReference::Local(field.to_owned());
    match pick {
        QuickFilterPick::All => None,
        QuickFilterPick::NoValue => Some(Predicate::Not(Box::new(Predicate::Comparison(
            Comparison {
                field,
                operator: Operator::IsSet,
                operand: Operand::Value(String::new()),
            },
        )))),
        QuickFilterPick::Value { value } => Some(Predicate::Comparison(Comparison {
            field,
            operator: Operator::Equal,
            operand: Operand::Value(value.clone()),
        })),
    }
}

fn options_for(
    view: &CheckedView<'_>,
    field: &str,
    definition: &FieldDefinition,
    store: &Store,
    schema: &Schema,
    resources: &Resources,
) -> Vec<QuickFilterOption> {
    match value_source(definition, resources) {
        ValueSource::Resource(entries) => entries
            .iter()
            .map(|entry| QuickFilterOption {
                value: entry.id.clone(),
                label: entry.label().to_owned(),
            })
            .collect(),
        ValueSource::Declared(values) => values.iter().map(|value| plain_option(value)).collect(),
        ValueSource::Boolean => vec![
            QuickFilterOption {
                value: "true".to_owned(),
                label: "Yes".to_owned(),
            },
            QuickFilterOption {
                value: "false".to_owned(),
                label: "No".to_owned(),
            },
        ],
        ValueSource::Items | ValueSource::Open => {
            let present: BTreeSet<String> = filtered_items(view, store, schema)
                .into_iter()
                .flat_map(|item| held_values(item, field))
                .collect();
            present.iter().map(|value| plain_option(value)).collect()
        }
    }
}

fn plain_option(value: &str) -> QuickFilterOption {
    QuickFilterOption {
        value: value.to_owned(),
        label: value.to_owned(),
    }
}

// ── Tests ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use indexmap::IndexMap;

    use crate::model::resources::ResourceEntry;
    use crate::model::schema::FieldTypeConfig;
    use crate::model::views::{DisplayConfig, View, ViewKind};
    use crate::model::{FieldValue, WorkItemId};
    use crate::view_data::test_support::{checked, make_item, make_schema, make_store};

    fn schema() -> Schema {
        let mut schema = make_schema(vec![
            (
                "status",
                FieldTypeConfig::Choice {
                    values: vec!["open".into(), "done".into()],
                },
            ),
            ("assignee", FieldTypeConfig::String { pattern: None }),
            ("tags", FieldTypeConfig::List),
            (
                "parent",
                FieldTypeConfig::Link {
                    allow_cycles: Some(false),
                    inverse: None,
                },
            ),
            ("urgent", FieldTypeConfig::Boolean),
            (
                "estimate",
                FieldTypeConfig::Integer {
                    min: None,
                    max: None,
                },
            ),
        ]);
        schema
            .fields
            .get_mut("assignee")
            .expect("assignee is declared")
            .resource = Some("people".to_owned());
        schema
    }

    fn people() -> Resources {
        let mut sections = IndexMap::new();
        sections.insert(
            "people".to_owned(),
            vec![
                ResourceEntry {
                    id: "anna".into(),
                    name: Some("Anna Arnold".into()),
                },
                ResourceEntry {
                    id: "ben".into(),
                    name: None,
                },
            ],
        );
        Resources {
            sections,
            constants: IndexMap::new(),
            document_loaded: true,
        }
    }

    fn store(schema: &Schema) -> Store {
        make_store(
            schema,
            vec![
                make_item(
                    "epic",
                    vec![("status", FieldValue::Choice("open".into()))],
                    "",
                ),
                make_item(
                    "task-anna",
                    vec![
                        ("status", FieldValue::Choice("open".into())),
                        ("assignee", FieldValue::String("anna".into())),
                        ("tags", FieldValue::List(vec!["ui".into(), "bug".into()])),
                        (
                            "parent",
                            FieldValue::Link(WorkItemId::from("epic".to_owned())),
                        ),
                        ("urgent", FieldValue::Boolean(true)),
                    ],
                    "",
                ),
                make_item(
                    "task-ben",
                    vec![
                        ("status", FieldValue::Choice("done".into())),
                        ("assignee", FieldValue::String("ben".into())),
                        ("tags", FieldValue::List(vec!["docs".into()])),
                    ],
                    "",
                ),
            ],
        )
    }

    fn view(quick_filter: Option<&str>, where_clauses: Vec<&str>) -> View {
        View {
            id: "t".into(),
            where_clauses: where_clauses.into_iter().map(str::to_owned).collect(),
            sort_keys: vec![],
            section: None,
            quick_filter: quick_filter.map(str::to_owned),
            display: DisplayConfig::default(),
            kind: ViewKind::Table,
        }
    }

    fn value(value: &str) -> QuickFilterPick {
        QuickFilterPick::Value {
            value: value.to_owned(),
        }
    }

    fn resolve_for(
        quick_filter: Option<&str>,
        where_clauses: Vec<&str>,
        pick: &QuickFilterPick,
    ) -> Option<Resolved> {
        let schema = schema();
        let store = store(&schema);
        resolve(
            &checked(&view(quick_filter, where_clauses)),
            pick,
            &store,
            &schema,
            &people(),
        )
    }

    fn option_values(resolved: &Resolved) -> Vec<&str> {
        resolved
            .quick_filter
            .options
            .iter()
            .map(|option| option.value.as_str())
            .collect()
    }

    /// The ids a resolved pick leaves in the view.
    fn narrowed_ids(quick_filter: &str, pick: &QuickFilterPick) -> Vec<String> {
        let schema = schema();
        let store = store(&schema);
        let view = view(Some(quick_filter), vec![]);
        ids_after_pick(&checked(&view), pick, &store, &schema)
    }

    fn ids_after_pick(
        view: &CheckedView<'_>,
        pick: &QuickFilterPick,
        store: &Store,
        schema: &Schema,
    ) -> Vec<String> {
        let resolved =
            resolve(view, pick, store, schema, &people()).expect("quick filter resolves");
        let narrowed = match resolved.narrowing {
            Some(condition) => view.narrowed_by(condition),
            None => view.clone(),
        };
        filtered_items(&narrowed, store, schema)
            .into_iter()
            .map(|item| item.id.as_str().to_owned())
            .collect()
    }

    #[test]
    fn a_view_without_the_slot_has_no_quick_filter() {
        assert!(resolve_for(None, vec![], &QuickFilterPick::All).is_none());
    }

    #[test]
    fn an_unknown_field_or_an_unpickable_type_resolves_to_none() {
        assert!(resolve_for(Some("ghost"), vec![], &QuickFilterPick::All).is_none());
        assert!(resolve_for(Some("estimate"), vec![], &QuickFilterPick::All).is_none());
    }

    #[test]
    fn a_resource_field_offers_its_entries_labelled_by_name() {
        let resolved = resolve_for(Some("assignee"), vec![], &QuickFilterPick::All).unwrap();
        assert_eq!(
            resolved.quick_filter.options,
            vec![
                QuickFilterOption {
                    value: "anna".into(),
                    label: "Anna Arnold".into()
                },
                QuickFilterOption {
                    value: "ben".into(),
                    label: "ben".into()
                },
            ]
        );
        assert!(resolved.narrowing.is_none());
    }

    #[test]
    fn a_choice_field_offers_its_declared_values_in_declared_order() {
        let resolved = resolve_for(Some("status"), vec![], &QuickFilterPick::All).unwrap();
        assert_eq!(option_values(&resolved), ["open", "done"]);
    }

    #[test]
    fn a_boolean_offers_yes_and_no() {
        let resolved = resolve_for(Some("urgent"), vec![], &QuickFilterPick::All).unwrap();
        assert_eq!(option_values(&resolved), ["true", "false"]);
        assert_eq!(resolved.quick_filter.options[0].label, "Yes");
    }

    #[test]
    fn a_free_field_offers_the_values_its_items_hold_sorted() {
        let tags = resolve_for(Some("tags"), vec![], &QuickFilterPick::All).unwrap();
        assert_eq!(option_values(&tags), ["bug", "docs", "ui"]);

        let parents = resolve_for(Some("parent"), vec![], &QuickFilterPick::All).unwrap();
        assert_eq!(option_values(&parents), ["epic"]);
    }

    #[test]
    fn values_from_items_follow_the_views_own_filter() {
        let resolved =
            resolve_for(Some("tags"), vec!["status=open"], &QuickFilterPick::All).unwrap();
        assert_eq!(option_values(&resolved), ["bug", "ui"]);
    }

    #[test]
    fn a_resource_without_entries_falls_back_to_the_values_in_the_items() {
        let schema = schema();
        let store = store(&schema);
        let resolved = resolve(
            &checked(&view(Some("assignee"), vec![])),
            &QuickFilterPick::All,
            &store,
            &schema,
            &Resources::default(),
        )
        .unwrap();
        assert_eq!(option_values(&resolved), ["anna", "ben"]);
    }

    #[test]
    fn a_picked_value_keeps_the_items_holding_it() {
        assert_eq!(narrowed_ids("assignee", &value("anna")), ["task-anna"]);
        assert_eq!(narrowed_ids("status", &value("done")), ["task-ben"]);
        assert_eq!(narrowed_ids("parent", &value("epic")), ["task-anna"]);
        assert_eq!(narrowed_ids("urgent", &value("true")), ["task-anna"]);
    }

    #[test]
    fn a_picked_value_of_a_list_matches_membership() {
        assert_eq!(narrowed_ids("tags", &value("bug")), ["task-anna"]);
    }

    #[test]
    fn no_value_keeps_the_items_without_one() {
        assert_eq!(
            narrowed_ids("assignee", &QuickFilterPick::NoValue),
            ["epic"]
        );
    }

    #[test]
    fn all_adds_no_clause() {
        assert_eq!(
            narrowed_ids("assignee", &QuickFilterPick::All),
            ["epic", "task-anna", "task-ben"]
        );
    }

    #[test]
    fn a_value_that_is_not_on_offer_resolves_to_all() {
        let resolved = resolve_for(Some("assignee"), vec![], &value("carla")).unwrap();
        assert_eq!(resolved.quick_filter.picked, QuickFilterPick::All);
        assert!(resolved.narrowing.is_none());
    }

    /// A pick is a condition, not clause text: values the `where:`
    /// grammar would read as something else (`tags=why?` is a presence
    /// check on a field named `tags=why`) are picked like any other.
    #[test]
    fn a_value_the_clause_grammar_cannot_spell_is_picked_like_any_other() {
        let schema = schema();
        let store = make_store(
            &schema,
            vec![
                make_item(
                    "question",
                    vec![("tags", FieldValue::List(vec!["why?".into()]))],
                    "",
                ),
                make_item(
                    "comparison",
                    vec![("tags", FieldValue::List(vec!["a!=b".into()]))],
                    "",
                ),
            ],
        );
        let view = view(Some("tags"), vec![]);
        let view = checked(&view);

        assert_eq!(
            ids_after_pick(&view, &value("why?"), &store, &schema),
            ["question"]
        );
        assert_eq!(
            ids_after_pick(&view, &value("a!=b"), &store, &schema),
            ["comparison"]
        );
    }

    #[test]
    fn the_resolved_pick_is_reported_back() {
        let resolved = resolve_for(Some("assignee"), vec![], &value("ben")).unwrap();
        assert_eq!(resolved.quick_filter.picked, value("ben"));
        assert_eq!(resolved.quick_filter.field, "assignee");
    }
}
