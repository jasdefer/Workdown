//! Where a field's values come from.
//!
//! Several parts of the tool need to know what a field can be set to or
//! compared with: a value picker has to offer something, a `where:`
//! operand is worth a warning when nothing could ever equal it, a
//! resource reference is worth checking only when there is a list to
//! check against. Which source applies to a field is one rule, stated
//! here once:
//!
//! 1. the entries of the field's `resource:` section, when the field is
//!    a `string` or a `list` and the section has entries;
//! 2. the declared `values` of a `choice` or `multichoice`;
//! 3. yes and no, for a `boolean`;
//! 4. the project's items, for a `link` or `links`;
//! 5. otherwise nothing: the value is typed in.
//!
//! Who asks:
//!
//! - [`crate::resources_check`] — rung 1 decides which fields have their
//!   values checked against a section;
//! - [`crate::view_data::quick_filter`] — what a view's quick filter
//!   offers to pick;
//! - [`crate::schema_data`] — reports the rung per field
//!   ([`ValueSourceKind`]), so the web app's filter builder picks its
//!   value widget from the answer instead of working the rule out again;
//! - [`crate::where_check`] shares [`held_values`], the other half of
//!   the question: what the items actually hold.
//!
//! A missing or empty section is not rung 1. The field then falls to
//! its type's rung, which for the two types that take a `resource:` is
//! "typed in" — the same situation in which the store stops checking
//! the field's values.

use serde::Serialize;

use crate::model::resources::{ResourceEntry, Resources};
use crate::model::schema::{FieldDefinition, FieldType, FieldTypeConfig};
use crate::model::{FieldValue, WorkItem};

/// The source of one field's values. See the module docs for the rule.
#[derive(Debug, Clone, Copy)]
pub enum ValueSource<'a> {
    /// The entries of the field's resource section; never empty.
    Resource(&'a [ResourceEntry]),
    /// The `values` a `choice` or `multichoice` declares, in declared
    /// order.
    Declared(&'a [String]),
    /// `true` and `false`.
    Boolean,
    /// The ids of the project's work items.
    Items,
    /// No set to pick from.
    Open,
}

impl ValueSource<'_> {
    /// Which rung this is, without its values — the part that travels
    /// to the web app.
    pub fn kind(&self) -> ValueSourceKind {
        match self {
            ValueSource::Resource(_) => ValueSourceKind::Resource,
            ValueSource::Declared(_) => ValueSourceKind::Declared,
            ValueSource::Boolean => ValueSourceKind::Boolean,
            ValueSource::Items => ValueSourceKind::Items,
            ValueSource::Open => ValueSourceKind::Open,
        }
    }
}

/// A [`ValueSource`] by name. The values themselves reach the web app
/// through the lists it already holds: a field's `values`, the resource
/// lists, the item ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
pub enum ValueSourceKind {
    Resource,
    Declared,
    Boolean,
    Items,
    Open,
}

/// The source of the values of the field `definition` describes.
pub fn value_source<'a>(
    definition: &'a FieldDefinition,
    resources: &'a Resources,
) -> ValueSource<'a> {
    if let Some(entries) = usable_section(definition, resources) {
        return ValueSource::Resource(entries);
    }
    match &definition.type_config {
        FieldTypeConfig::Choice { values } | FieldTypeConfig::Multichoice { values } => {
            ValueSource::Declared(values)
        }
        FieldTypeConfig::Boolean => ValueSource::Boolean,
        FieldTypeConfig::Link { .. } | FieldTypeConfig::Links { .. } => ValueSource::Items,
        _ => ValueSource::Open,
    }
}

/// The entries of the field's resource section, when it has any. The
/// schema parser allows `resource:` only on `string` and `list`; the
/// type test keeps the answer right regardless.
fn usable_section<'a>(
    definition: &FieldDefinition,
    resources: &'a Resources,
) -> Option<&'a [ResourceEntry]> {
    if !matches!(definition.field_type(), FieldType::String | FieldType::List) {
        return None;
    }
    let section = definition.resource.as_deref()?;
    resources
        .section(section)
        .filter(|entries| !entries.is_empty())
}

/// Every whole value `item` holds in `field_name` — the strings an
/// equality comparison is made against: one for a single-valued field,
/// each member of a `multichoice`, `list` or `links`. Empty when the
/// item has no value, and for the types nobody picks whole values of
/// (numbers, dates, durations, booleans).
///
/// Values outside a field's source are legal data — a person missing
/// from the resource list, a broken link — and stay on their item, so
/// "what the items hold" can be wider than what [`value_source`] names.
pub fn held_values(item: &WorkItem, field_name: &str) -> Vec<String> {
    match item.fields.get(field_name) {
        Some(FieldValue::String(value) | FieldValue::Choice(value) | FieldValue::Color(value)) => {
            vec![value.clone()]
        }
        Some(FieldValue::Link(target)) => vec![target.as_str().to_owned()],
        Some(FieldValue::Multichoice(members) | FieldValue::List(members)) => members.clone(),
        Some(FieldValue::Links(targets)) => targets
            .iter()
            .map(|target| target.as_str().to_owned())
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use indexmap::IndexMap;

    fn definition(config: FieldTypeConfig, resource: Option<&str>) -> FieldDefinition {
        let mut definition = FieldDefinition::new(config);
        definition.resource = resource.map(str::to_owned);
        definition
    }

    fn resources() -> Resources {
        let mut sections = IndexMap::new();
        sections.insert(
            "people".to_owned(),
            vec![ResourceEntry {
                id: "anna".into(),
                name: None,
            }],
        );
        sections.insert("nobody".to_owned(), Vec::new());
        Resources {
            sections,
            constants: IndexMap::new(),
            document_loaded: true,
        }
    }

    fn kind_of(config: FieldTypeConfig, resource: Option<&str>) -> ValueSourceKind {
        value_source(&definition(config, resource), &resources()).kind()
    }

    fn string() -> FieldTypeConfig {
        FieldTypeConfig::String { pattern: None }
    }

    #[test]
    fn a_section_with_entries_backs_a_string_or_a_list() {
        assert_eq!(kind_of(string(), Some("people")), ValueSourceKind::Resource);
        assert_eq!(
            kind_of(FieldTypeConfig::List, Some("people")),
            ValueSourceKind::Resource
        );
    }

    #[test]
    fn an_empty_or_missing_section_leaves_the_field_open() {
        assert_eq!(kind_of(string(), Some("nobody")), ValueSourceKind::Open);
        assert_eq!(kind_of(string(), Some("ghosts")), ValueSourceKind::Open);
        assert_eq!(kind_of(string(), None), ValueSourceKind::Open);
    }

    #[test]
    fn each_type_without_a_section_has_its_own_source() {
        let choice = FieldTypeConfig::Choice {
            values: vec!["open".into()],
        };
        assert_eq!(kind_of(choice, None), ValueSourceKind::Declared);
        assert_eq!(
            kind_of(FieldTypeConfig::Boolean, None),
            ValueSourceKind::Boolean
        );
        let link = FieldTypeConfig::Link {
            allow_cycles: Some(false),
            inverse: None,
        };
        assert_eq!(kind_of(link, None), ValueSourceKind::Items);
        assert_eq!(kind_of(FieldTypeConfig::Date, None), ValueSourceKind::Open);
    }

    /// The parser refuses `resource:` on other types; a definition
    /// built past it still answers by its type.
    #[test]
    fn a_section_does_not_back_a_field_of_another_type() {
        let choice = FieldTypeConfig::Choice {
            values: vec!["open".into()],
        };
        assert_eq!(kind_of(choice, Some("people")), ValueSourceKind::Declared);
    }
}
