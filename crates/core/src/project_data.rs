//! Wire contract for the project identity endpoint (`GET /api/project`).
//!
//! The narrow projection of `config.yaml`'s `project:` block — the
//! project's name and description, and whether it brings a logo of its
//! own, nothing else. Deliberately not a config endpoint: `paths.*` is
//! local filesystem layout the browser has no business knowing, and a
//! "here is the config" shape would invite shipping it. Anything else
//! the web shell needs about the project itself joins this contract
//! field by field.
//!
//! Like the timer and git contracts, it lives in core so
//! `cargo xtask gen-types` can emit the TypeScript binding.

use serde::Serialize;

use crate::model::config::ProjectMeta;

/// Who the project is, as the browser sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct ProjectIdentity {
    /// `project.name` from `config.yaml` — free-form user text. The web
    /// app puts it in the browser tab title, so every consumer must
    /// treat it as text, never as markup.
    pub name: String,
    /// `project.description`, or `None` when the project left it blank.
    /// For an optional field, empty and absent are the same thing to a
    /// reader, so the blank case is folded into `None` here. `name` is
    /// required and stays a plain string; what a blank *name* falls back
    /// to is the client's call (`ui/src/lib/ui/documentTitle.ts`).
    pub description: Option<String>,
    /// Whether the project has a logo of its own the web app can show
    /// (see [`ProjectMeta::logo_file`]). The path stays on the server:
    /// the browser asks for the image at a fixed address.
    pub has_logo: bool,
}

/// Project the config's `project:` block onto the wire shape.
/// `has_logo` is the caller's answer from [`ProjectMeta::logo_file`]:
/// that one looks at the disk, and this projection does not.
pub fn build(project: &ProjectMeta, has_logo: bool) -> ProjectIdentity {
    let description = project.description.trim();
    ProjectIdentity {
        name: project.name.clone(),
        description: if description.is_empty() {
            None
        } else {
            Some(description.to_owned())
        },
        has_logo,
    }
}
