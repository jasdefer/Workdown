//! `/api/items` — read one item, create one, mutate a single field,
//! delete one.
//!
//! ## `POST /api/items/:id/fields/:field`
//!
//! The field name is part of the resource path; the JSON body is the
//! operation alone (`{ "op": "replace", "value": ... }`), which maps to
//! a core [`SetOperation`](workdown_core::operations::set::SetOperation)
//! via [`FieldMutation::into_operation`]. The handler is a thin wrapper
//! over `core::operations::set::run_set` — the same code path the CLI's
//! `workdown set` uses.
//!
//! Outcome mapping:
//!
//! - `Ok(outcome)` → `200 OK`. The mutation happened. Any post-write
//!   reload diagnostics (the save-with-warning warnings) ride in the
//!   envelope's `diagnostics`; the new/previous values come back in
//!   `data`. Per ADR-001 a schema violation still *saves* — it is not a
//!   failure here.
//! - `Err(SetError)` → a hard failure mapped to a status (see
//!   `set_error_status`). Nothing was written; the message goes in the
//!   envelope's `error`.
//!
//! ## `DELETE /api/items/:id` and `GET /api/items/:id/deletion`
//!
//! Both run `core::operations::delete::run_delete` with the same query
//! (`cascade`, `keep_references`); the `GET` runs it dry. The dialog
//! that confirms a deletion shows the `GET`'s answer, so it shows what
//! the `DELETE` will do. One refusal belongs to the server alone: the
//! timer lives in this process, so only here can a deletion be refused
//! (`409`) while a work interval runs on one of the items it would
//! remove. The stop would otherwise have no file to write to.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use workdown_core::item_data::{self, ItemDetail};
use workdown_core::model::WorkItemId;
use workdown_core::mutation_data::{
    CreateItem, CreateItemResult, FieldMutation, FieldMutationResult, ItemDeletion,
};
use workdown_core::operations::add::{run_add, AddError};
use workdown_core::operations::delete::{run_delete, DeleteError, DeleteOptions};
use workdown_core::operations::frontmatter_io::FrontmatterRewriteError;
use workdown_core::operations::set::{run_set, SetError};

use crate::envelope::ApiResponse;
use crate::state::{load_state_project, AppState};
use crate::timer::PhaseSnapshot;

/// Router for the item endpoints under `/api`.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/items", post(create_item))
        .route("/items/{id}", get(get_item).delete(delete_item))
        .route("/items/{id}/deletion", get(get_item_deletion))
        .route("/items/{id}/fields/{field}", post(set_field))
}

/// Read one item's current field values and body — the data source for
/// the editing surface (detail panel and standalone item page).
async fn get_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResponse<ItemDetail> {
    let project = match load_state_project(&state) {
        Ok(project) => project,
        Err(response) => return response,
    };

    match project.store.get(&id) {
        Some(item) => ApiResponse::ok(item_data::build(
            item,
            &project.store,
            &project.schema,
            &state.config.defaults.display,
        )),
        None => ApiResponse::not_found(),
    }
}

async fn create_item(
    State(state): State<AppState>,
    Json(request): Json<CreateItem>,
) -> ApiResponse<CreateItemResult> {
    match run_add(
        &state.config,
        &state.project_root,
        request.fields,
        request.template.as_deref(),
    ) {
        Ok(outcome) => {
            let result = CreateItemResult::from_outcome(&outcome);
            ApiResponse::created(result, outcome.warnings)
        }
        Err(error) => ApiResponse::failed(add_error_status(&error), error.to_string()),
    }
}

/// Map a hard [`AddError`] to its HTTP status.
///
/// - `409` — the id (explicit or slugged from the title) already exists.
/// - `422` — well-formed but unprocessable: no naming source, an invalid
///   slug/id, an unknown template, or the project won't load.
/// - `500` — a server-side I/O failure writing the new file.
fn add_error_status(error: &AddError) -> StatusCode {
    match error {
        AddError::AlreadyExists { .. } => StatusCode::CONFLICT,

        AddError::SchemaLoad(_)
        | AddError::StoreLoad(_)
        | AddError::MissingFilenameSource
        | AddError::InvalidSlug { .. }
        | AddError::InvalidId { .. }
        | AddError::Template(_) => StatusCode::UNPROCESSABLE_ENTITY,

        AddError::CreateItemsDir { .. } | AddError::WriteFile { .. } => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

async fn set_field(
    State(state): State<AppState>,
    Path((id, field)): Path<(String, String)>,
    Json(mutation): Json<FieldMutation>,
) -> ApiResponse<FieldMutationResult> {
    let work_item_id = WorkItemId::from(id);
    let operation = mutation.into_operation();

    match run_set(
        &state.config,
        &state.project_root,
        &work_item_id,
        &field,
        operation,
    ) {
        Ok(outcome) => {
            let result = FieldMutationResult::from_outcome(work_item_id, field, &outcome);
            ApiResponse::ok_with(result, outcome.warnings)
        }
        Err(error) => ApiResponse::failed(set_error_status(&error), error.to_string()),
    }
}

/// Map a hard [`SetError`] to its HTTP status. Save-with-warning never
/// reaches here — it's an `Ok` outcome. This is the failure taxonomy:
///
/// - `404` — the item id in the path doesn't exist.
/// - `422` — well-formed but unprocessable: the field doesn't exist, the
///   op is invalid for the field's type, `id` isn't mutable, the current
///   value can't support the op, or the project/target won't parse.
/// - `500` — a genuine server-side I/O failure reading or writing.
///
/// `pub(super)` because the timer's stop write goes through the same
/// `run_set` path and fails with the same taxonomy.
pub(super) fn set_error_status(error: &SetError) -> StatusCode {
    match error {
        SetError::UnknownItem { .. } => StatusCode::NOT_FOUND,

        SetError::SchemaLoad(_)
        | SetError::StoreLoad(_)
        | SetError::UnknownField { .. }
        | SetError::IdNotMutable
        | SetError::ModeNotValidForFieldType { .. }
        | SetError::MutationRequiresExistingValue { .. }
        | SetError::MutationCurrentValueMalformed { .. }
        | SetError::ParseTarget { .. } => StatusCode::UNPROCESSABLE_ENTITY,

        SetError::ReadTarget { .. } | SetError::WriteFile { .. } => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

/// Query string of the two deletion routes.
#[derive(Deserialize)]
struct DeletionQuery {
    /// The link fields to cascade through, comma-separated: an item
    /// pointing at a deleted one through one of them is deleted too.
    #[serde(default)]
    cascade: String,
    /// `true` leaves references to the deleted items in place.
    #[serde(default)]
    keep_references: bool,
}

impl DeletionQuery {
    fn into_options(self, dry_run: bool) -> DeleteOptions {
        DeleteOptions {
            keep_references: self.keep_references,
            cascade_fields: self
                .cascade
                .split(',')
                .map(str::trim)
                .filter(|field| !field.is_empty())
                .map(str::to_owned)
                .collect(),
            dry_run,
        }
    }
}

/// `GET /api/items/{id}/deletion` — what deleting the item with these
/// choices would do. Nothing is written.
async fn get_item_deletion(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<DeletionQuery>,
) -> ApiResponse<ItemDeletion> {
    match plan_deletion(&state, &WorkItemId::from(id), query.into_options(true)) {
        Ok(deletion) => ApiResponse::ok(deletion),
        Err(error) => ApiResponse::failed(delete_error_status(&error), error.to_string()),
    }
}

/// `DELETE /api/items/{id}` — delete the item, and with it what the
/// query asks for. `409` while the timer runs on an item it would
/// remove.
async fn delete_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<DeletionQuery>,
) -> ApiResponse<ItemDeletion> {
    let work_item_id = WorkItemId::from(id);
    let options = query.into_options(false);

    // The plan names every item the deletion would remove, cascade
    // included, which is what the timer has to be checked against.
    let plan = match plan_deletion(
        &state,
        &work_item_id,
        DeleteOptions {
            dry_run: true,
            ..options.clone()
        },
    ) {
        Ok(plan) => plan,
        Err(error) => return ApiResponse::failed(delete_error_status(&error), error.to_string()),
    };
    if let PhaseSnapshot::Work(running) = state.timer.snapshot().phase {
        if plan.deleted.contains(&running.item_id) {
            return ApiResponse::failed(
                StatusCode::CONFLICT,
                format!(
                    "a timer is running on '{}': stop it before deleting the item",
                    running.item_id
                ),
            );
        }
    }

    match run_delete(
        &state.config,
        &state.project_root,
        &state.config_path,
        &work_item_id,
        options,
    ) {
        Ok(outcome) => ApiResponse::ok_with(
            ItemDeletion::from_outcome(&outcome, &state.project_root),
            outcome.warnings,
        ),
        Err(error) => ApiResponse::failed(delete_error_status(&error), error.to_string()),
    }
}

fn plan_deletion(
    state: &AppState,
    id: &WorkItemId,
    options: DeleteOptions,
) -> Result<ItemDeletion, DeleteError> {
    run_delete(
        &state.config,
        &state.project_root,
        &state.config_path,
        id,
        options,
    )
    .map(|outcome| ItemDeletion::from_outcome(&outcome, &state.project_root))
}

/// Map a hard [`DeleteError`] to its HTTP status.
///
/// - `404` — the item id in the path doesn't exist.
/// - `422` — a cascade field that is unknown or no link field, a
///   referring file that does not parse, or a project that won't load.
/// - `500` — an I/O failure reading, writing or removing a file. A
///   deletion that stopped half way says so in its message and is
///   finished by sending it again.
fn delete_error_status(error: &DeleteError) -> StatusCode {
    match error {
        DeleteError::UnknownItem { .. } => StatusCode::NOT_FOUND,

        DeleteError::SchemaLoad(_)
        | DeleteError::StoreLoad(_)
        | DeleteError::UnknownCascadeField { .. }
        | DeleteError::CascadeFieldNotALink { .. }
        | DeleteError::Referrer(FrontmatterRewriteError::Parse { .. }) => {
            StatusCode::UNPROCESSABLE_ENTITY
        }

        DeleteError::Referrer(
            FrontmatterRewriteError::Read { .. } | FrontmatterRewriteError::Write { .. },
        )
        | DeleteError::PartialFailure(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}
