//! Integration tests for `workdown delete`.
//!
//! Each test builds a throwaway project, deletes through the public
//! operation, and asserts on the outcome and the files on disk.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use workdown_core::model::config::Config;
use workdown_core::model::WorkItemId;
use workdown_core::operations::delete::{run_delete, DeleteError, DeleteOptions, DeleteOutcome};
use workdown_core::model::config::PathRole;
use workdown_core::operations::references::MentionPlace;
use workdown_core::parser::config::load_config;

const TEST_SCHEMA: &str = "\
fields:
  title:
    type: string
    required: false
  status:
    type: choice
    values: [open, in_progress, done]
    required: true
    default: open
  parent:
    type: link
    required: false
    allow_cycles: false
    inverse: children
  depends_on:
    type: links
    required: false
    allow_cycles: false
    inverse: dependents
  related_to:
    type: links
    required: false
    allow_cycles: true
";

const TEST_CONFIG: &str = "\
project:
  name: Test Project
  description: ''
paths:
  work_items: workdown-items
  templates: .workdown/templates
  resources: .workdown/resources.yaml
  views: .workdown/views.yaml
schema: .workdown/schema.yaml
defaults:
  board_field: status
  tree_field: parent
  graph_field: depends_on
";

fn setup_project() -> (TempDir, PathBuf, Config) {
    let directory = TempDir::new().unwrap();
    let root = directory.path().to_path_buf();
    fs::create_dir_all(root.join(".workdown/templates")).unwrap();
    fs::create_dir_all(root.join("workdown-items")).unwrap();
    fs::write(root.join(".workdown/config.yaml"), TEST_CONFIG).unwrap();
    fs::write(root.join(".workdown/schema.yaml"), TEST_SCHEMA).unwrap();
    let config = load_config(&root.join(".workdown/config.yaml")).unwrap();
    (directory, root, config)
}

/// An item with the given extra frontmatter lines (each ending in a
/// newline) and a body naming the item.
fn write_item(root: &Path, id: &str, frontmatter: &str) {
    fs::write(
        root.join(format!("workdown-items/{id}.md")),
        format!("---\nstatus: open\n{frontmatter}---\nbody of {id}\n"),
    )
    .unwrap();
}

fn read_item(root: &Path, id: &str) -> String {
    fs::read_to_string(root.join(format!("workdown-items/{id}.md"))).unwrap()
}

fn item_exists(root: &Path, id: &str) -> bool {
    root.join(format!("workdown-items/{id}.md")).exists()
}

fn delete(
    config: &Config,
    root: &Path,
    id: &str,
    options: DeleteOptions,
) -> Result<DeleteOutcome, DeleteError> {
    run_delete(
        config,
        root,
        Path::new(".workdown/config.yaml"),
        &WorkItemId::from(id.to_owned()),
        options,
    )
}

fn deleted_ids(outcome: &DeleteOutcome) -> Vec<&str> {
    outcome
        .deleted
        .iter()
        .map(|item| item.id.as_str())
        .collect()
}

fn cascade(fields: &[&str]) -> DeleteOptions {
    DeleteOptions {
        cascade_fields: fields.iter().map(|field| (*field).to_owned()).collect(),
        ..DeleteOptions::default()
    }
}

// ── Errors ───────────────────────────────────────────────────────────

#[test]
fn unknown_item_errors() {
    let (_directory, root, config) = setup_project();
    let error = delete(&config, &root, "nope", DeleteOptions::default()).unwrap_err();
    assert!(matches!(error, DeleteError::UnknownItem { id } if id == "nope"));
}

#[test]
fn unknown_cascade_field_errors_before_anything_is_touched() {
    let (_directory, root, config) = setup_project();
    write_item(&root, "epic", "");
    let error = delete(&config, &root, "epic", cascade(&["children"])).unwrap_err();
    assert!(matches!(error, DeleteError::UnknownCascadeField { field } if field == "children"));
    assert!(item_exists(&root, "epic"));
}

#[test]
fn cascade_over_a_field_that_is_no_link_errors() {
    let (_directory, root, config) = setup_project();
    write_item(&root, "epic", "");
    let error = delete(&config, &root, "epic", cascade(&["status"])).unwrap_err();
    assert!(matches!(error, DeleteError::CascadeFieldNotALink { field } if field == "status"));
    assert!(item_exists(&root, "epic"));
}

// ── One item ─────────────────────────────────────────────────────────

/// Per field: the remaining referrers, then the ones deleted along.
fn references(outcome: &DeleteOutcome) -> Vec<(&str, Vec<&str>, Vec<&str>)> {
    fn ids(ids: &[WorkItemId]) -> Vec<&str> {
        ids.iter().map(WorkItemId::as_str).collect()
    }
    outcome
        .references
        .iter()
        .map(|references| {
            (
                references.field.as_str(),
                ids(&references.remaining),
                ids(&references.deleted),
            )
        })
        .collect()
}

#[test]
fn removes_the_file_of_an_item_nobody_points_at() {
    let (_directory, root, config) = setup_project();
    write_item(&root, "lonely", "");
    write_item(&root, "other", "");

    let outcome = delete(&config, &root, "lonely", DeleteOptions::default()).unwrap();

    assert!(!item_exists(&root, "lonely"));
    assert!(item_exists(&root, "other"));
    assert_eq!(deleted_ids(&outcome), ["lonely"]);
    assert!(outcome.references.is_empty());
    assert!(outcome.rewritten_files.is_empty());
    assert!(!outcome.mutation_caused_warning);
}

#[test]
fn removes_references_from_the_items_that_remain() {
    let (_directory, root, config) = setup_project();
    write_item(&root, "api", "");
    write_item(&root, "store", "");
    write_item(&root, "child", "parent: api\n");
    write_item(&root, "form", "depends_on: [api, store]\n");
    write_item(&root, "only", "depends_on: [api]\n");

    let outcome = delete(&config, &root, "api", DeleteOptions::default()).unwrap();

    assert!(!item_exists(&root, "api"));
    // A `link` field loses its key, a `links` field its entry; the
    // list that lost its last entry stays as an empty list.
    assert!(!read_item(&root, "child").contains("parent"));
    assert!(read_item(&root, "child").contains("body of child"));
    assert!(read_item(&root, "form").contains("depends_on:\n- store\n"));
    assert!(read_item(&root, "only").contains("depends_on: []"));

    assert_eq!(
        references(&outcome),
        [
            ("parent", vec!["child"], vec![]),
            ("depends_on", vec!["form", "only"], vec![])
        ]
    );
    assert!(!outcome.references_kept);
    assert_eq!(outcome.rewritten_files.len(), 3);
    assert!(!outcome.mutation_caused_warning);
}

#[test]
fn kept_references_leave_the_files_alone_and_warn() {
    let (_directory, root, config) = setup_project();
    write_item(&root, "api", "");
    write_item(&root, "child", "parent: api\n");
    let child_before = read_item(&root, "child");

    let outcome = delete(
        &config,
        &root,
        "api",
        DeleteOptions {
            keep_references: true,
            ..DeleteOptions::default()
        },
    )
    .unwrap();

    assert!(!item_exists(&root, "api"));
    assert_eq!(read_item(&root, "child"), child_before);
    assert!(outcome.references_kept);
    assert_eq!(outcome.references.len(), 1);
    assert!(outcome.rewritten_files.is_empty());
    // The broken link is new, and this deletion made it.
    assert!(outcome.mutation_caused_warning);
}

#[test]
fn deletes_an_item_whose_id_is_not_its_filename() {
    let (_directory, root, config) = setup_project();
    write_item(&root, "some-file", "id: real-id\n");
    write_item(&root, "child", "parent: real-id\n");

    let outcome = delete(&config, &root, "real-id", DeleteOptions::default()).unwrap();

    assert!(!item_exists(&root, "some-file"));
    assert!(!read_item(&root, "child").contains("parent"));
    assert_eq!(deleted_ids(&outcome), ["real-id"]);
}

#[test]
fn dry_run_returns_the_plan_without_writing() {
    let (_directory, root, config) = setup_project();
    write_item(&root, "api", "");
    write_item(&root, "child", "parent: api\n");

    let outcome = delete(
        &config,
        &root,
        "api",
        DeleteOptions {
            dry_run: true,
            ..DeleteOptions::default()
        },
    )
    .unwrap();

    assert!(item_exists(&root, "api"));
    assert!(read_item(&root, "child").contains("parent: api"));
    assert!(outcome.dry_run);
    assert_eq!(deleted_ids(&outcome), ["api"]);
    assert_eq!(outcome.rewritten_files.len(), 1);
    assert!(outcome.warnings.is_empty());
}

// ── Cascade ──────────────────────────────────────────────────────────

#[test]
fn cascade_deletes_everything_below_and_cleans_up_around_it() {
    let (_directory, root, config) = setup_project();
    write_item(&root, "epic", "");
    write_item(&root, "story", "parent: epic\n");
    write_item(&root, "task", "parent: story\n");
    write_item(&root, "sibling-epic", "");
    // Outside the subtree, pointing into it through another field.
    write_item(&root, "watcher", "depends_on: [task, sibling-epic]\n");

    let outcome = delete(&config, &root, "epic", cascade(&["parent"])).unwrap();

    assert!(!item_exists(&root, "epic"));
    assert!(!item_exists(&root, "story"));
    assert!(!item_exists(&root, "task"));
    assert!(item_exists(&root, "sibling-epic"));
    // The requested item goes last, so an interrupted run can be repeated.
    assert_eq!(deleted_ids(&outcome), ["story", "task", "epic"]);
    assert!(read_item(&root, "watcher").contains("depends_on:\n- sibling-epic\n"));
    // Per field: who stays and loses the reference, who goes along.
    assert_eq!(
        references(&outcome),
        [
            ("parent", vec![], vec!["story", "task"]),
            ("depends_on", vec!["watcher"], vec![])
        ]
    );
    assert!(!outcome.mutation_caused_warning);
}

#[test]
fn cascade_follows_only_the_named_fields() {
    let (_directory, root, config) = setup_project();
    write_item(&root, "epic", "");
    write_item(&root, "child", "parent: epic\n");
    write_item(&root, "dependent", "depends_on: [epic]\n");

    let outcome = delete(&config, &root, "epic", cascade(&["depends_on"])).unwrap();

    assert_eq!(deleted_ids(&outcome), ["dependent", "epic"]);
    assert!(item_exists(&root, "child"));
    assert!(!read_item(&root, "child").contains("parent"));
}

#[test]
fn cascade_through_a_reference_cycle_ends() {
    let (_directory, root, config) = setup_project();
    write_item(&root, "one", "related_to: [two]\n");
    write_item(&root, "two", "related_to: [one]\n");

    let outcome = delete(&config, &root, "one", cascade(&["related_to"])).unwrap();

    assert_eq!(deleted_ids(&outcome), ["two", "one"]);
    assert!(!item_exists(&root, "one"));
    assert!(!item_exists(&root, "two"));
}

// ── Textual mentions ─────────────────────────────────────────────────

#[test]
fn mentions_in_remaining_files_are_reported_and_left_alone() {
    let (_directory, root, config) = setup_project();
    // Its own body names it; that file is going away.
    write_item(&root, "api", "");
    fs::write(
        root.join("workdown-items/notes.md"),
        "---\nstatus: open\n---\nsee api for details\n",
    )
    .unwrap();
    fs::write(
        root.join(".workdown/views.yaml"),
        "views:\n  - id: below-api\n    type: table\n    where: [\"parent = api\"]\n",
    )
    .unwrap();

    let outcome = delete(&config, &root, "api", DeleteOptions::default()).unwrap();

    let places: Vec<MentionPlace> = outcome
        .textual_matches
        .iter()
        .map(|textual_match| textual_match.place)
        .collect();
    assert_eq!(
        places,
        [
            MentionPlace::ItemBody,
            MentionPlace::Definition(PathRole::Views)
        ]
    );
    assert!(outcome
        .textual_matches
        .iter()
        .all(|textual_match| textual_match.id.as_str() == "api"));
    assert!(read_item(&root, "notes").contains("see api for details"));
}
