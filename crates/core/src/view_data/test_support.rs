//! Shared fixture builders for view_data extractor unit tests.

#![cfg(test)]

use std::collections::HashMap;
use std::path::PathBuf;

use indexmap::IndexMap;

use crate::model::schema::{FieldDefinition, FieldTypeConfig, Schema};
use crate::model::views::View;
use crate::model::{FieldValue, WorkItem, WorkItemId};
use crate::store::Store;
use crate::view_data::CheckedView;

/// Build a work item, including the `id` projection that `coerce_fields`
/// adds to every loaded item — so extractors are exercised against items
/// shaped the way production builds them.
pub(crate) fn make_item(id: &str, fields: Vec<(&str, FieldValue)>, body: &str) -> WorkItem {
    let mut map = HashMap::new();
    for (name, value) in fields {
        map.insert(name.to_owned(), value);
    }
    map.insert("id".to_owned(), FieldValue::String(id.to_owned()));
    WorkItem {
        id: WorkItemId::from(id.to_owned()),
        fields: map.into(),
        body: body.to_owned(),
        source_path: PathBuf::from(format!("{id}.md")),
    }
}

pub(crate) fn make_schema(fields: Vec<(&str, FieldTypeConfig)>) -> Schema {
    let mut map = IndexMap::new();
    for (name, config) in fields {
        map.insert(name.to_owned(), FieldDefinition::new(config));
    }
    Schema::new(map, vec![])
}

pub(crate) fn make_store(schema: &Schema, items: Vec<WorkItem>) -> Store {
    let temp_dir = tempfile::tempdir().expect("tempdir");
    let mut store = Store::load(temp_dir.path(), schema).expect("empty store loads");
    for item in items {
        store.insert(item);
    }
    store
}

/// Write Markdown files to a tempdir and return a Store with accurate
/// reverse links. Required for tests that rely on
/// [`Store::referring_items`] — [`make_store`] uses `insert()` which
/// skips reverse-link computation.
///
/// The returned [`tempfile::TempDir`] must be kept alive for the duration
/// of the test; dropping it deletes the underlying files.
pub(crate) fn make_store_with_files(
    schema: &Schema,
    files: Vec<(&str, &str)>,
) -> (tempfile::TempDir, Store) {
    let temp_dir = tempfile::tempdir().expect("tempdir");
    for (name, content) in files {
        std::fs::write(temp_dir.path().join(name), content).expect("write test file");
    }
    let store = Store::load(temp_dir.path(), schema).expect("store load");
    (temp_dir, store)
}

/// Clear a test's view for extraction, the way a view with no finding
/// pinned to it is cleared. Panics when its `where:` or `sort:` text
/// does not parse — a broken fixture, not a case under test.
pub(crate) fn checked(view: &View) -> CheckedView<'_> {
    CheckedView::new(view, &[]).expect("the test view's where and sort parse")
}
