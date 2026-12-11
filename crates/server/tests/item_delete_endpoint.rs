//! Contract tests for `DELETE /api/items/:id` and
//! `GET /api/items/:id/deletion`.
//!
//! What a deletion does to the files is core's to prove
//! (`crates/core/tests/delete.rs`). These pin the status codes and the
//! answer's shape, plus the one refusal the server owns: a deletion
//! while the timer runs on an item it would remove.

use std::fs;
use std::path::PathBuf;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

use workdown_core::parser::config::parse_config;
use workdown_server::{router, AppState};

const CONFIG: &str = "\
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
  graph_field: parent
  effort_field: effort
";

const SCHEMA: &str = "\
fields:
  status:
    type: choice
    values: [open, done]
    required: true
    default: open
  parent:
    type: link
    required: false
    allow_cycles: false
    inverse: children
  effort:
    type: duration
    required: false
";

/// Throwaway project: `epic` with the child `task-a`, whose body
/// mentions the epic. The returned `TempDir` must be held for the
/// test's lifetime.
fn temp_project() -> (TempDir, PathBuf, AppState) {
    let directory = TempDir::new().unwrap();
    let root = directory.path().to_path_buf();
    fs::create_dir_all(root.join(".workdown/templates")).unwrap();
    fs::create_dir_all(root.join("workdown-items")).unwrap();
    fs::write(root.join(".workdown/config.yaml"), CONFIG).unwrap();
    fs::write(root.join(".workdown/schema.yaml"), SCHEMA).unwrap();
    fs::write(
        root.join("workdown-items/epic.md"),
        "---\nstatus: open\n---\n",
    )
    .unwrap();
    fs::write(
        root.join("workdown-items/task-a.md"),
        "---\nstatus: open\nparent: epic\n---\npart of epic\n",
    )
    .unwrap();

    let state = AppState::new(
        root.clone(),
        parse_config(CONFIG).expect("parse config"),
        PathBuf::from(".workdown/config.yaml"),
        None,
    );
    (directory, root, state)
}

async fn send(
    state: AppState,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let builder = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(body) => builder
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&body).unwrap())),
        None => builder.body(Body::empty()),
    }
    .unwrap();
    let response = router(state).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("collect body");
    (
        status,
        serde_json::from_slice(&bytes).expect("body parses as JSON"),
    )
}

#[tokio::test]
async fn delete_answers_200_with_what_it_did() {
    let (_directory, root, state) = temp_project();

    let (status, envelope) = send(state, "DELETE", "/api/items/epic", None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        envelope["data"],
        json!({
            "id": "epic",
            "deleted": ["epic"],
            "references": [{ "field": "parent", "remaining": ["task-a"], "deleted": [] }],
            "references_kept": false,
            "mentions": [{
                "id": "epic",
                "path": "workdown-items/task-a.md",
                "line": 1,
                "role": "items",
                "unparseable": false,
            }],
            "mutation_caused_warning": false,
        })
    );
    assert!(envelope["diagnostics"].is_array());
    assert!(!root.join("workdown-items/epic.md").exists());
}

#[tokio::test]
async fn the_query_carries_the_choices() {
    let (_directory, root, state) = temp_project();

    let (status, envelope) = send(
        state.clone(),
        "DELETE",
        "/api/items/epic?cascade=parent",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(envelope["data"]["deleted"], json!(["task-a", "epic"]));
    assert!(!root.join("workdown-items/task-a.md").exists());
}

#[tokio::test]
async fn keep_references_reports_the_warning_it_caused() {
    let (_directory, _root, state) = temp_project();

    let (status, envelope) = send(
        state,
        "DELETE",
        "/api/items/epic?keep_references=true",
        None,
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(envelope["data"]["references_kept"], true);
    assert_eq!(envelope["data"]["mutation_caused_warning"], true);
    assert!(!envelope["diagnostics"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn the_deletion_question_answers_200_and_deletes_nothing() {
    let (_directory, root, state) = temp_project();

    let (status, envelope) = send(
        state,
        "GET",
        "/api/items/epic/deletion?cascade=parent",
        None,
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(envelope["data"]["deleted"], json!(["task-a", "epic"]));
    assert!(root.join("workdown-items/epic.md").exists());
    assert!(root.join("workdown-items/task-a.md").exists());
}

#[tokio::test]
async fn unknown_item_is_404_on_both_routes() {
    let (_directory, _root, state) = temp_project();

    let (status, _) = send(state.clone(), "DELETE", "/api/items/nope", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send(state, "GET", "/api/items/nope/deletion", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_cascade_field_that_is_no_link_is_422() {
    let (_directory, root, state) = temp_project();

    let (status, envelope) = send(state, "DELETE", "/api/items/epic?cascade=status", None).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(envelope["error"].as_str().unwrap().contains("status"));
    assert!(root.join("workdown-items/epic.md").exists());
}

#[tokio::test]
async fn a_running_timer_blocks_the_deletion_of_its_item() {
    let (_directory, root, state) = temp_project();
    let (status, _) = send(
        state.clone(),
        "POST",
        "/api/timer/start",
        Some(json!({ "item": "task-a", "mode": "stopwatch" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Directly, and as part of a cascade from its parent.
    let (status, envelope) = send(state.clone(), "DELETE", "/api/items/task-a", None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(envelope["error"].as_str().unwrap().contains("task-a"));
    let (status, _) = send(
        state.clone(),
        "DELETE",
        "/api/items/epic?cascade=parent",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(root.join("workdown-items/task-a.md").exists());
    assert!(root.join("workdown-items/epic.md").exists());

    // An item the timer does not run on is free to go.
    let (status, _) = send(state, "DELETE", "/api/items/epic", None).await;
    assert_eq!(status, StatusCode::OK);
}
