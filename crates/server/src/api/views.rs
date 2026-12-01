//! Handlers for the `/api/views` family: listing, rendering, and the
//! full view-authoring lifecycle (create, edit, rename, delete).
//!
//! The rendering handlers load the project per request (cold-load, no
//! cache) via `core::load_project`; the authoring seed handler
//! (`/definition`) reads `views.yaml` alone — see
//! `load_one_view` below. Failure mapping follows the three tiers from
//! ADR-013:
//!
//! - `Err(LoadError)` → 422 with the synthesized load diagnostic.
//! - Project loaded, view id not in `views.yaml` → 404 with empty body.
//! - Project loaded, the requested view has a `views_check` *error*
//!   pinned to it (a warning pinned to a view rides along in tier 3
//!   instead) → 200 with empty `data` and the full diagnostic list
//!   (tier 2). The view can't render; the banner explains.
//! - Project loaded, view is valid → 200 with a `ViewPage` (the
//!   `ViewData`, its color legend and its quick filter) and the full
//!   project diagnostic list (tier 3). The UI groups primary/secondary.
//!
//! `GET /api/views/{id}` takes one optional, non-persisting query
//! parameter: `pick`, the reader's pick in the view's quick filter (see
//! `ViewQuery`). The handler passes it to core and knows nothing about
//! what it selects.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use workdown_core::model::views::{View, ViewSummary};
use workdown_core::mutation_data::{CreateView, UpdateView, ViewDefinition, ViewMutationResult};
use workdown_core::operations::view_write::{
    create_view, delete_view, update_view, ViewWriteError, ViewWriteOutcome,
};
use workdown_core::parser::views::load_views;
use workdown_core::view_data::{self, CheckedView, QuickFilterPick, ViewPage};
use workdown_core::views_check;

use crate::envelope::ApiResponse;
use crate::state::{load_state_project, AppState};

/// Router for `/views`, `/views/{id}` and `/views/{id}/definition`
/// under `/api`.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/views", get(list_views).post(create_view_handler))
        .route(
            "/views/{id}",
            get(get_view)
                .put(update_view_handler)
                .delete(delete_view_handler),
        )
        .route("/views/{id}/definition", get(get_view_definition))
}

/// Query string for `GET /api/views/{id}`: the reader's pick in the
/// view's quick filter. Nothing here is persisted.
///
/// - `?pick=<value>` — the items holding that value;
/// - `?pick=` (empty) — the items without a value;
/// - no `pick` — no narrowing.
///
/// A value the quick filter does not offer, or any pick on a view
/// without a quick filter, resolves to no narrowing as well — see
/// [`workdown_core::view_data::quick_filter`]. The response says which
/// pick it was narrowed by.
#[derive(Deserialize)]
struct ViewQuery {
    pick: Option<String>,
}

impl ViewQuery {
    fn pick(self) -> QuickFilterPick {
        match self.pick {
            None => QuickFilterPick::All,
            Some(value) if value.is_empty() => QuickFilterPick::NoValue,
            Some(value) => QuickFilterPick::Value { value },
        }
    }
}

async fn list_views(State(state): State<AppState>) -> ApiResponse<Vec<ViewSummary>> {
    match load_state_project(&state) {
        Err(response) => response,
        Ok(project) => {
            let summaries: Vec<ViewSummary> = project
                .views
                .as_ref()
                .map(|views| views.views.iter().map(|view| view.summary()).collect())
                .unwrap_or_default();
            ApiResponse::ok_with(summaries, project.diagnostics)
        }
    }
}

async fn get_view(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<ViewQuery>,
) -> ApiResponse<ViewPage> {
    let project = match load_state_project(&state) {
        Ok(project) => project,
        Err(response) => return response,
    };

    let views = match project.views.as_ref() {
        None => return ApiResponse::not_found(),
        Some(views) => views,
    };
    let view = match views.views.iter().find(|view| view.id == id) {
        None => return ApiResponse::not_found(),
        Some(view) => view,
    };

    // Display roles resolve here, after validation, so diagnostics keep
    // pointing at what views.yaml says: view `display:` over the config
    // defaults. This cannot change the view's id, which is what the
    // tier-2 check below matches on.
    let render_view = view
        .clone()
        .with_display_defaults(&state.config.defaults.display);
    let diagnostics = project.diagnostics.clone();

    // Tier 2: this specific view has a config *error* pinned to it (e.g.
    // references a missing field, gantt config conflict). The view
    // can't render; surface the diagnostics instead of data.
    //
    // Severity is what separates the tiers, and `CheckedView` is where
    // that rule lives. A warning pinned to this view (a `where:` operand
    // that can never match, say) describes a view that renders perfectly
    // well; withholding the data over it would hide more than it
    // explains. Such findings ride along in the tier-3 response's
    // `diagnostics` instead.
    let Some(checked) = CheckedView::new(&render_view, &diagnostics) else {
        return ApiResponse::unrenderable(diagnostics);
    };

    // Tier 3: extract and return the view data with its color legend.
    let page = view_data::extract_page(
        &checked,
        &query.pick(),
        &project.store,
        &project.schema,
        &project.resources,
        &project.calendar,
    );
    ApiResponse::ok_with(page, diagnostics)
}

/// Load `views.yaml` alone and find one view by id — the authoring seed
/// endpoint's preamble. The rest of the project has no bearing on
/// what the file says: schema, work items, and rule evaluation matter for
/// rendering and for the write path's cross-file warnings, not for reading
/// a definition back — so a broken schema never blocks the editor, and the
/// seed stays cheap (no whole-store parse per form open).
///
/// A missing file means no views are configured (`404`, like an unknown
/// id); an existing file that won't load is `422` with its parse
/// diagnostics, mirroring the write path's `ExistingInvalid`.
fn load_one_view<T: serde::Serialize>(state: &AppState, id: &str) -> Result<View, ApiResponse<T>> {
    let views_path = state.project_root.join(&state.config.paths.views);
    if !views_path.exists() {
        return Err(ApiResponse::not_found());
    }
    let views = match load_views(&views_path) {
        Ok(views) => views,
        Err(error) => {
            return Err(ApiResponse::rejected(
                views_check::parse_errors_to_diagnostics(error, &views_path),
            ))
        }
    };
    views
        .views
        .into_iter()
        .find(|view| view.id == id)
        .ok_or_else(|| ApiResponse::not_found())
}

/// `POST /api/views` — create a new view and persist it to `views.yaml`.
///
/// The created view is a normal `views.yaml` entry. Like every mutation,
/// the file is the source of truth and nothing is committed automatically.
/// Save-with-warning applies: a view that persists but fails cross-file
/// validation returns `201` with the problem in `diagnostics`; only a
/// write that would make the file unloadable is a hard failure.
async fn create_view_handler(
    State(state): State<AppState>,
    Json(request): Json<CreateView>,
) -> ApiResponse<ViewMutationResult> {
    match create_view(
        &state.config,
        &state.project_root,
        &request.name,
        request.definition,
        &request.filter,
        &request.sort,
    ) {
        Ok(outcome) => {
            let result = ViewMutationResult::from_outcome(&outcome);
            ApiResponse::created(result, outcome.warnings)
        }
        Err(error) => ApiResponse::failed(view_write_error_status(&error), error.to_string()),
    }
}

/// The shared outcome-to-envelope mapping for the view mutation handlers:
/// a success carries its save-with-warning diagnostics, a hard error maps
/// to its HTTP status. Create stays inline — it differs in returning `201`.
fn view_mutation_response(
    result: Result<ViewWriteOutcome, ViewWriteError>,
) -> ApiResponse<ViewMutationResult> {
    match result {
        Ok(outcome) => {
            let result = ViewMutationResult::from_outcome(&outcome);
            ApiResponse::ok_with(result, outcome.warnings)
        }
        Err(error) => ApiResponse::failed(view_write_error_status(&error), error.to_string()),
    }
}

/// `GET /api/views/{id}/definition` — the persisted view decomposed into
/// the edit form's seed: the flat definition (no `id`, no `where`, and a
/// metric view's rows carrying structured `filter` clauses) plus the
/// view-level filter as structured clauses. Exactly the `PUT` payload
/// shape, so what the form GETs is what it PUTs back.
///
/// Independent of whether the view renders: a view with a broken slot
/// reference still returns its definition, so the editor can
/// always show and fix what's there.
async fn get_view_definition(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResponse<ViewDefinition> {
    let view = match load_one_view(&state, &id) {
        Err(response) => return response,
        Ok(view) => view,
    };

    match ViewDefinition::from_view(&view) {
        Ok(definition) => ApiResponse::ok(definition),
        // A view that loaded but won't re-serialize is a serializer bug,
        // not caller input — same class as `ProducedInvalid` on the write
        // path.
        Err(error) => ApiResponse::failed(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("failed to serialize view definition: {error}"),
        ),
    }
}

/// `PUT /api/views/{id}` — replace the view's whole definition, and
/// rename it when the request carries a `name`. Save-with-warning applies
/// exactly as on create; the result's `view_id` is the id after the write
/// (the new one on a rename), so the UI navigates by it.
async fn update_view_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(request): Json<UpdateView>,
) -> ApiResponse<ViewMutationResult> {
    view_mutation_response(update_view(
        &state.config,
        &state.project_root,
        &id,
        request.name.as_deref(),
        request.definition,
        &request.filter,
        &request.sort,
    ))
}

/// `DELETE /api/views/{id}` — remove the view from `views.yaml`, plus its
/// stale rendered output file when one exists. An unknown id is a `404`.
async fn delete_view_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResponse<ViewMutationResult> {
    view_mutation_response(delete_view(&state.config, &state.project_root, &id))
}

/// Map a hard [`ViewWriteError`] to its HTTP status. Save-with-warning
/// never reaches here — it's an `Ok` outcome.
///
/// - `404` — the view id in the path doesn't exist (update,
///   delete).
/// - `409` — creating a view whose id is already taken, or renaming one
///   onto an id that is.
/// - `422` — well-formed but unprocessable: the project's schema, work
///   items, or existing `views.yaml` won't load, the view definition is
///   invalid (missing/unknown slot), or a filter condition's operand doesn't
///   match its operator's arity.
/// - `500` — a server-side failure: serialization, a produced-invalid
///   invariant violation, or a write I/O error.
fn view_write_error_status(error: &ViewWriteError) -> StatusCode {
    match error {
        ViewWriteError::ViewNotFound { .. } => StatusCode::NOT_FOUND,

        ViewWriteError::DuplicateId { .. } => StatusCode::CONFLICT,

        ViewWriteError::SchemaLoad(_)
        | ViewWriteError::ItemsLoad { .. }
        | ViewWriteError::ExistingInvalid { .. }
        | ViewWriteError::InvalidDefinition { .. }
        | ViewWriteError::InvalidCondition(_)
        | ViewWriteError::InvalidName { .. } => StatusCode::UNPROCESSABLE_ENTITY,

        ViewWriteError::Serialize(_)
        | ViewWriteError::ProducedInvalid { .. }
        | ViewWriteError::WriteFile { .. } => StatusCode::INTERNAL_SERVER_ERROR,
    }
}
