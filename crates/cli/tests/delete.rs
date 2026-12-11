//! `workdown delete`: removes the file and the links pointing at it.

mod common;

use common::Project;

#[test]
fn delete_removes_the_file_and_the_link_to_it() {
    let project = Project::new();
    project
        .run(&["delete", "task-1"])
        .assert_code(0)
        .assert_stderr_contains("deleted task-1");
    assert!(!project.exists("workdown-items/task-1.md"));
    assert!(!project.item("task-2").contains("parent"));
}

#[test]
fn keep_references_flag_leaves_the_link_and_exits_one() {
    let project = Project::new();
    project
        .run(&["delete", "task-1", "--keep-references"])
        .assert_code(1)
        .assert_stderr_contains("still points at a deleted item");
    assert!(!project.exists("workdown-items/task-1.md"));
    assert!(project.item("task-2").contains("parent: task-1"));
}

#[test]
fn cascade_flag_deletes_the_items_pointing_at_it() {
    let project = Project::new();
    project
        .run(&["delete", "task-1", "--cascade", "parent"])
        .assert_code(0)
        .assert_stderr_contains("and 1 more item");
    assert!(!project.exists("workdown-items/task-1.md"));
    assert!(!project.exists("workdown-items/task-2.md"));
}

#[test]
fn dry_run_flag_leaves_the_files_alone() {
    let project = Project::new();
    project
        .run(&["delete", "task-1", "--dry-run"])
        .assert_code(0)
        .assert_stderr_contains("[dry run]");
    assert!(project.exists("workdown-items/task-1.md"));
    assert!(project.item("task-2").contains("parent: task-1"));
}

#[test]
fn unknown_item_exits_one() {
    Project::new()
        .run(&["delete", "nope"])
        .assert_code(1)
        .assert_stderr_contains("unknown work item 'nope'");
}

#[test]
fn missing_id_is_a_malformed_invocation() {
    Project::new().run(&["delete"]).assert_code(2);
}
