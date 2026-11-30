//! `GET /api/project` — the project's identity: name, description and
//! whether it has a logo — and `GET /api/project/logo`, the logo itself.
//!
//! The endpoints that answer from [`AppState::config`] instead of
//! loading the project per request. That is the point: the web shell
//! needs the project's name to title the browser tab, and it should keep
//! that name while a broken schema or an unparseable item has every
//! other endpoint answering `422`. Config is read once at server start,
//! so an edited `config.yaml` reaches the tab only after a restart
//! (ADR-013) — the same asymmetry the config-hot-reload work will lift.
//! The logo *file* is looked at per request, so a redrawn logo shows on
//! the next page load.
//!
//! The logo endpoint is the one route under `/api` that answers with a
//! file instead of the JSON envelope: it is the address of an image (the
//! tab icon, an `<img>` in the header), and an image has no envelope.

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use workdown_core::project_data::{self, ProjectIdentity};

use crate::envelope::ApiResponse;
use crate::state::AppState;

/// What a browser may do with the logo when someone opens its address
/// directly, as a document. The file comes from the project's
/// repository, and an SVG can carry scripts; shown as an image it never
/// runs them, and this policy makes the same true for a direct visit —
/// on the origin that also serves the write endpoints. Styles and
/// embedded `data:` images stay allowed, because a harmless logo uses
/// both.
const LOGO_CONTENT_SECURITY_POLICY: &str =
    "default-src 'none'; style-src 'unsafe-inline'; img-src data:; sandbox";

/// Router for `/project` under `/api`.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/project", get(get_project))
        .route("/project/logo", get(get_project_logo))
}

async fn get_project(State(state): State<AppState>) -> ApiResponse<ProjectIdentity> {
    let project = &state.config.project;
    let has_logo = project.logo_file(&state.project_root).is_some();
    ApiResponse::ok(project_data::build(project, has_logo))
}

/// The project's logo file, or `404` when the project has none the web
/// app can show (`ProjectMeta::logo_file` decides, the same answer
/// `has_logo` gives).
async fn get_project_logo(State(state): State<AppState>) -> Response {
    let Some(path) = state.config.project.logo_file(&state.project_root) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // The file can vanish between the check and the read; that is the
    // same "no logo" to the browser.
    let Ok(bytes) = std::fs::read(&path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/svg+xml")
        .header(
            header::CONTENT_SECURITY_POLICY,
            LOGO_CONTENT_SECURITY_POLICY,
        )
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        // Always revalidated: the address never changes, the file may.
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from(bytes))
        .expect("response builder accepts valid headers")
}
