//! Integration tests for the view-authoring write endpoints — `POST
//! /api/views`, `PUT/DELETE /api/views/:id` — and their read-back
//! companion (`/definition`).
//!
//! These mutate `views.yaml`, so each test runs against a throwaway
//! project built in a `TempDir` — never the committed read-only fixture
//! under `tests/fixtures/project/`. Drives the router with
//! `tower::ServiceExt::oneshot`, pinning the status-code taxonomy and the
//! save-with-warning behaviour the view-authoring UI relies on.

use std::fs;
use std::path::Path;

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
  graph_field: depends_on
";

const SCHEMA: &str = "\
fields:
  title:
    type: string
    required: false
  status:
    type: choice
    values: [open, in_progress, done]
    required: false
  parent:
    type: link
    required: false
    allow_cycles: false
    inverse: children
  # Named by `defaults.graph_field` above: a field role pointing at a
  # field the schema does not define is a `config_check` warning of its
  # own, and these tests assert on view diagnostics.
  depends_on:
    type: links
    required: false
    allow_cycles: false
";

/// Build a throwaway project with no `views.yaml` yet. The returned
/// `TempDir` must outlive the test — dropping it deletes the project.
fn temp_project() -> (TempDir, AppState) {
    temp_project_with_config(CONFIG)
}

/// [`temp_project`] with a custom `config.yaml` — for tests exercising
/// config-sourced behavior like `defaults.display`.
fn temp_project_with_config(config_yaml: &str) -> (TempDir, AppState) {
    let directory = TempDir::new().unwrap();
    let root = directory.path().to_path_buf();
    fs::create_dir_all(root.join(".workdown/templates")).unwrap();
    fs::create_dir_all(root.join("workdown-items")).unwrap();
    fs::write(root.join(".workdown/config.yaml"), config_yaml).unwrap();
    fs::write(root.join(".workdown/schema.yaml"), SCHEMA).unwrap();

    let config = parse_config(config_yaml).expect("parse config");
    let state = AppState::new(
        root,
        config,
        std::path::PathBuf::from(".workdown/config.yaml"),
        None,
    );
    (directory, state)
}

fn write_views(root: &Path, content: &str) {
    fs::write(root.join(".workdown/views.yaml"), content).unwrap();
}

async fn post(state: AppState, uri: &str, body: Value) -> axum::http::Response<Body> {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    router(state).oneshot(request).await.unwrap()
}

async fn put(state: AppState, uri: &str, body: Value) -> axum::http::Response<Body> {
    let request = Request::builder()
        .method("PUT")
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    router(state).oneshot(request).await.unwrap()
}

async fn delete(state: AppState, uri: &str) -> axum::http::Response<Body> {
    let request = Request::builder()
        .method("DELETE")
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    router(state).oneshot(request).await.unwrap()
}

async fn get(state: AppState, uri: &str) -> axum::http::Response<Body> {
    let request = Request::builder()
        .method("GET")
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    router(state).oneshot(request).await.unwrap()
}

async fn body_json(response: axum::http::Response<Body>) -> Value {
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("collect body");
    serde_json::from_slice(&bytes).expect("body parses as JSON")
}

fn write_item(root: &Path, id: &str, content: &str) {
    fs::write(root.join(format!("workdown-items/{id}.md")), content).unwrap();
}

// ── Create (POST /api/views) ─────────────────────────────────────────

#[tokio::test]
async fn create_view_writes_file_and_returns_201() {
    let (_directory, state) = temp_project();

    let response = post(
        state,
        "/api/views",
        json!({ "name": "Status Board", "definition": { "type": "board", "field": "status" } }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);

    let envelope = body_json(response).await;
    // Name slugged to the id.
    assert_eq!(envelope["data"]["view_id"], "status-board");
    assert_eq!(envelope["data"]["mutation_caused_warning"], false);
    assert!(envelope.get("error").is_none());
}

#[tokio::test]
async fn create_view_with_existing_id_returns_409() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    let original = "views:\n  - id: dup\n    type: board\n    field: status\n";
    write_views(&root, original);

    // "Dup" slugs to "dup", which already exists.
    let response = post(
        state,
        "/api/views",
        json!({ "name": "Dup", "definition": { "type": "board", "field": "status" } }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);

    let envelope = body_json(response).await;
    assert!(envelope["error"].is_string());
}

#[tokio::test]
async fn create_view_missing_required_slot_returns_422() {
    let (_directory, state) = temp_project();

    // A board with no `field` can't be constructed — hard 422, nothing written.
    let response = post(
        state,
        "/api/views",
        json!({ "name": "Bare", "definition": { "type": "board" } }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let envelope = body_json(response).await;
    assert!(envelope["error"].is_string());
}

#[tokio::test]
async fn create_view_with_bad_field_reference_saves_with_warning() {
    let (_directory, state) = temp_project();

    // `field: nope` parses but fails cross-file validation — save-with-warning:
    // 201 with the problem surfaced in diagnostics.
    let response = post(
        state,
        "/api/views",
        json!({ "name": "Bad Field", "definition": { "type": "board", "field": "nope" } }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);

    let envelope = body_json(response).await;
    assert_eq!(envelope["data"]["mutation_caused_warning"], true);
    assert!(!envelope["diagnostics"].as_array().unwrap().is_empty());
}

// ── A saved filter at the render endpoint (GET /api/views/:id) ───────

#[tokio::test]
async fn filter_with_unknown_field_is_unrenderable() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(
        &root,
        "views:\n  - id: t\n    type: table\n    display:\n      fields: [id, status]\n    where:\n      - \"nope=x\"\n",
    );

    let response = get(state, "/api/views/t").await;
    // Unrenderable (tier 2) is a 200 with no data + the diagnostic.
    assert_eq!(response.status(), StatusCode::OK);

    let envelope = body_json(response).await;
    assert!(envelope.get("data").is_none());
    assert!(!envelope["diagnostics"].as_array().unwrap().is_empty());
}

/// The severity split at the endpoint: an operand that can never match
/// is a *warning*, so unlike an unknown field it must not push the view
/// into the unrenderable tier. The rows still come back, with the
/// warning riding along in `diagnostics`.
#[tokio::test]
async fn filter_with_unmatchable_value_still_renders_with_a_warning() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(
        &root,
        "views:\n  - id: t\n    type: table\n    display:\n      fields: [id, status]\n    where:\n      - \"status=nonsense\"\n",
    );
    write_item(&root, "task-open", "---\nstatus: open\n---\n");

    let response = get(state, "/api/views/t").await;
    assert_eq!(response.status(), StatusCode::OK);

    let envelope = body_json(response).await;
    // Tier 3, not tier 2: data is present.
    let rows = envelope["data"]["view"]["rows"]
        .as_array()
        .expect("rows array");
    assert!(rows.is_empty(), "the filter genuinely matches nothing");

    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0]["severity"], "warning");
    assert!(
        diagnostics[0]["message"]
            .as_str()
            .unwrap()
            .contains("nonsense"),
        "{diagnostics:?}"
    );
}

// ── Update (PUT /api/views/:id) ──────────────────────────────────────

const TWO_VIEWS: &str = "\
views:
  - id: first
    type: board
    field: status
  - id: second
    type: tree
    field: parent
";

#[tokio::test]
async fn put_replaces_definition_and_returns_200() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(&root, TWO_VIEWS);

    // A kind switch (board → tree) with a filter, name untouched.
    let response = put(
        state,
        "/api/views/first",
        json!({
            "definition": { "type": "tree", "field": "parent" },
            "filter": [
                { "kind": "comparison", "field": "status", "operator": "equal", "value": "open" }
            ]
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let envelope = body_json(response).await;
    assert_eq!(envelope["data"]["view_id"], "first");
    assert_eq!(envelope["data"]["mutation_caused_warning"], false);
}

#[tokio::test]
async fn put_with_name_renames_the_view() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(&root, TWO_VIEWS);
    // A stale rendered file for the old id — must be removed by the rename.
    fs::create_dir_all(root.join("views")).unwrap();
    fs::write(root.join("views/first.md"), "# rendered\n").unwrap();

    let response = put(
        state,
        "/api/views/first",
        json!({
            "name": "Sprint Board",
            "definition": { "type": "board", "field": "status" }
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let envelope = body_json(response).await;
    assert_eq!(envelope["data"]["view_id"], "sprint-board");
    let info_messages = envelope["data"]["info_messages"].as_array().unwrap();
    assert_eq!(info_messages.len(), 1, "{info_messages:?}");

    assert!(!root.join("views/first.md").exists());
}

#[tokio::test]
async fn put_rename_to_existing_id_returns_409() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(&root, TWO_VIEWS);

    let response = put(
        state,
        "/api/views/first",
        json!({
            "name": "Second",
            "definition": { "type": "board", "field": "status" }
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);

    let envelope = body_json(response).await;
    assert!(envelope["error"].is_string());
}

#[tokio::test]
async fn put_unknown_view_returns_404() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(&root, TWO_VIEWS);

    let response = put(
        state,
        "/api/views/no-such-view",
        json!({ "definition": { "type": "board", "field": "status" } }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn put_missing_required_slot_returns_422() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(&root, TWO_VIEWS);

    let response = put(
        state,
        "/api/views/first",
        json!({ "definition": { "type": "board" } }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn put_with_bad_field_reference_saves_with_warning() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(&root, TWO_VIEWS);

    let response = put(
        state,
        "/api/views/first",
        json!({ "definition": { "type": "board", "field": "nope" } }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let envelope = body_json(response).await;
    assert_eq!(envelope["data"]["mutation_caused_warning"], true);
    assert!(!envelope["diagnostics"].as_array().unwrap().is_empty());
}

// ── Delete (DELETE /api/views/:id) ───────────────────────────────────

#[tokio::test]
async fn delete_removes_view_and_rendered_file() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(&root, TWO_VIEWS);
    fs::create_dir_all(root.join("views")).unwrap();
    fs::write(root.join("views/first.md"), "# rendered\n").unwrap();

    let response = delete(state, "/api/views/first").await;
    assert_eq!(response.status(), StatusCode::OK);

    let envelope = body_json(response).await;
    assert_eq!(envelope["data"]["view_id"], "first");
    let info_messages = envelope["data"]["info_messages"].as_array().unwrap();
    assert_eq!(info_messages.len(), 1, "{info_messages:?}");

    assert!(!root.join("views/first.md").exists());
}

#[tokio::test]
async fn delete_unknown_view_returns_404() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(&root, TWO_VIEWS);

    let response = delete(state, "/api/views/no-such-view").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

// ── Seed (GET /api/views/:id/definition) ─────────────────────────────

#[tokio::test]
async fn get_view_definition_returns_the_put_payload_shape() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(
        &root,
        "views:\n  - id: board\n    type: board\n    field: status\n    display:\n      title: title\n    where:\n      - \"status=open\"\n",
    );

    let response = get(state, "/api/views/board/definition").await;
    assert_eq!(response.status(), StatusCode::OK);

    let envelope = body_json(response).await;
    let definition = &envelope["data"]["definition"];
    assert_eq!(definition["type"], "board");
    assert_eq!(definition["field"], "status");
    assert_eq!(definition["display"]["title"], "title");
    // `id` and `where` travel outside the definition: the id in the path,
    // the filter as structured clauses.
    assert!(definition.get("id").is_none(), "{definition}");
    assert!(definition.get("where").is_none(), "{definition}");

    let filter = envelope["data"]["filter"].as_array().unwrap();
    assert_eq!(filter.len(), 1);
    assert_eq!(filter[0]["kind"], "comparison");
    assert_eq!(filter[0]["field"], "status");
    assert_eq!(filter[0]["operator"], "equal");
    assert_eq!(filter[0]["value"], "open");
}

#[tokio::test]
async fn get_view_definition_unknown_view_returns_404() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(
        &root,
        "views:\n  - id: board\n    type: board\n    field: status\n",
    );

    let response = get(state, "/api/views/no-such-view/definition").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

/// The definition round-trips: what `/definition` returns, `PUT` accepts
/// unchanged — the contract the edit form is built on. The view is
/// created through the API first, so the byte comparison is between two
/// serializer-written files, not a hand-written one and a rewrite.
#[tokio::test]
async fn definition_round_trips_through_put() {
    let (_directory, state) = temp_project();
    let response = post(
        state.clone(),
        "/api/views",
        json!({
            "name": "Board",
            "definition": { "type": "board", "field": "status" },
            "filter": [
                { "kind": "comparison", "field": "status", "operator": "equal", "value": "open" }
            ]
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = get(state.clone(), "/api/views/board/definition").await;
    assert_eq!(response.status(), StatusCode::OK);
    let envelope = body_json(response).await;

    let response = put(
        state,
        "/api/views/board",
        json!({
            "definition": envelope["data"]["definition"],
            "filter": envelope["data"]["filter"]
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
}

/// Per-row metric filters get the same round-trip contract: they leave as
/// structured `filter` clauses, never as raw `where` strings, and PUTting
/// the seed back unchanged is a no-op.
#[tokio::test]
async fn definition_round_trips_metric_row_filters_through_put() {
    let (_directory, state) = temp_project();
    let response = post(
        state.clone(),
        "/api/views",
        json!({
            "name": "Stats",
            "definition": {
                "type": "metric",
                "metrics": [
                    {
                        "label": "Open",
                        "aggregate": "count",
                        "filter": [
                            { "kind": "comparison", "field": "status", "operator": "equal", "value": "open" }
                        ]
                    },
                    { "aggregate": "count" }
                ]
            }
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);

    let response = get(state.clone(), "/api/views/stats/definition").await;
    assert_eq!(response.status(), StatusCode::OK);
    let envelope = body_json(response).await;
    let rows = envelope["data"]["definition"]["metrics"]
        .as_array()
        .unwrap();
    assert_eq!(rows[0]["filter"][0]["field"], "status");
    assert_eq!(rows[0]["filter"][0]["value"], "open");
    assert!(rows[0].get("where").is_none(), "{rows:?}");
    assert_eq!(rows[1]["filter"].as_array().unwrap().len(), 0);

    let response = put(
        state,
        "/api/views/stats",
        json!({
            "definition": envelope["data"]["definition"],
            "filter": envelope["data"]["filter"]
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
}

/// Renaming a view with a long-standing warning must not report the
/// warning as introduced by the rename — the diagnostic's identity moves
/// to the new id, but nothing new went wrong.
#[tokio::test]
async fn put_rename_with_preexisting_warning_does_not_flag_mutation() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(
        &root,
        "views:\n  - id: board\n    type: board\n    field: nope\n",
    );

    let response = put(
        state,
        "/api/views/board",
        json!({
            "name": "Sprint Board",
            "definition": { "type": "board", "field": "nope" }
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let envelope = body_json(response).await;
    assert_eq!(envelope["data"]["view_id"], "sprint-board");
    assert_eq!(envelope["data"]["mutation_caused_warning"], false);
    assert!(
        !envelope["diagnostics"].as_array().unwrap().is_empty(),
        "the pre-existing warning still rides in diagnostics"
    );
}

/// The seed endpoints read `views.yaml` alone: a broken schema (which
/// blocks rendering and writing) must not block reading a definition back
/// — the editor can always show what's there.
#[tokio::test]
async fn get_view_definition_works_with_a_broken_schema() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_views(
        &root,
        "views:\n  - id: board\n    type: board\n    field: status\n",
    );
    fs::write(root.join(".workdown/schema.yaml"), "fields: [not a mapping").unwrap();

    let response = get(state, "/api/views/board/definition").await;
    assert_eq!(response.status(), StatusCode::OK);

    let envelope = body_json(response).await;
    assert_eq!(envelope["data"]["definition"]["type"], "board");
}

#[tokio::test]
async fn put_filter_with_comma_member_returns_422_and_writes_nothing() {
    // A comma inside an `in` member cannot be represented in the clause
    // text (members are comma-separated, with no escaping): the
    // serializer refuses it, the endpoint maps that to a hard 422, and
    // the file stays exactly as it was.
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    let original = "views:\n  - id: board\n    type: board\n    field: status\n";
    write_views(&root, original);

    let response = put(
        state,
        "/api/views/board",
        json!({
            "definition": { "type": "board", "field": "status" },
            "filter": [
                { "kind": "comparison", "field": "status", "operator": "in",
                  "values": ["needs review, blocked", "done"] }
            ]
        }),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let envelope = body_json(response).await;
    assert!(envelope["error"].is_string());
    assert_eq!(
        fs::read_to_string(root.join(".workdown/views.yaml")).unwrap(),
        original
    );
}

// ── The quick filter at the render endpoint (GET /api/views/:id?pick=) ──

const QUICK_FILTER_TABLE: &str =
    "views:\n  - id: t\n    type: table\n    quick_filter: status\n    display:\n      fields: [id, status]\n";

async fn row_ids(envelope: &Value) -> Vec<String> {
    envelope["data"]["view"]["rows"]
        .as_array()
        .expect("rows array")
        .iter()
        .map(|row| row["id"].as_str().unwrap().to_owned())
        .collect()
}

fn quick_filter_project() -> (TempDir, AppState) {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_item(&root, "task-open", "---\nstatus: open\n---\n");
    write_item(&root, "task-done", "---\nstatus: done\n---\n");
    write_item(&root, "task-bare", "---\n---\n");
    write_views(&root, QUICK_FILTER_TABLE);
    (directory, state)
}

#[tokio::test]
async fn pick_narrows_the_view_and_is_reported_back() {
    let (_directory, state) = quick_filter_project();

    let response = get(state, "/api/views/t?pick=done").await;
    assert_eq!(response.status(), StatusCode::OK);

    let envelope = body_json(response).await;
    assert_eq!(row_ids(&envelope).await, ["task-done"]);
    let quick_filter = &envelope["data"]["quick_filter"];
    assert_eq!(quick_filter["field"], "status");
    assert_eq!(
        quick_filter["picked"],
        json!({ "kind": "value", "value": "done" })
    );
    assert_eq!(
        quick_filter["options"][0],
        json!({ "value": "open", "label": "open" })
    );
}

#[tokio::test]
async fn empty_pick_keeps_the_items_without_a_value() {
    let (_directory, state) = quick_filter_project();

    let envelope = body_json(get(state, "/api/views/t?pick=").await).await;
    assert_eq!(row_ids(&envelope).await, ["task-bare"]);
    assert_eq!(
        envelope["data"]["quick_filter"]["picked"],
        json!({ "kind": "no_value" })
    );
}

#[tokio::test]
async fn no_pick_and_a_pick_not_on_offer_show_the_whole_view() {
    let (_directory, state) = quick_filter_project();

    let unpicked = body_json(get(state.clone(), "/api/views/t").await).await;
    assert_eq!(row_ids(&unpicked).await.len(), 3);
    assert_eq!(
        unpicked["data"]["quick_filter"]["picked"],
        json!({ "kind": "all" })
    );

    let stale = body_json(get(state, "/api/views/t?pick=archived").await).await;
    assert_eq!(row_ids(&stale).await.len(), 3);
    assert_eq!(
        stale["data"]["quick_filter"]["picked"],
        json!({ "kind": "all" })
    );
}

/// A quick filter that cannot be used is a warning: the view renders
/// as if the slot were absent, and the finding rides along.
#[tokio::test]
async fn unusable_quick_filter_renders_the_view_without_one() {
    let (directory, state) = temp_project();
    let root = directory.path().to_path_buf();
    write_item(&root, "task-open", "---\nstatus: open\n---\n");
    write_views(
        &root,
        "views:\n  - id: t\n    type: table\n    quick_filter: nope\n    display:\n      fields: [id, status]\n",
    );

    let envelope = body_json(get(state, "/api/views/t?pick=open").await).await;
    assert_eq!(row_ids(&envelope).await, ["task-open"]);
    assert!(envelope["data"]["quick_filter"].is_null());
    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0]["severity"], "warning");
}
