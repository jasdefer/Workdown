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

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::model::config::ProjectMeta;

/// The largest logo file the web app shows. A logo is a small mark, so
/// a file beyond this is a mistake (an export with an embedded photo),
/// and the favicon is fetched by every tab.
pub const LOGO_MAX_BYTES: u64 = 256 * 1024;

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
    /// (see [`logo_file`]). The path stays on the server: the browser
    /// asks for the image at a fixed address.
    pub has_logo: bool,
}

/// Project the config's `project:` block onto the wire shape.
/// `project_root` is needed only to look for the logo file.
pub fn build(project: &ProjectMeta, project_root: &Path) -> ProjectIdentity {
    let description = project.description.trim();
    ProjectIdentity {
        name: project.name.clone(),
        description: if description.is_empty() {
            None
        } else {
            Some(description.to_owned())
        },
        has_logo: logo_file(project, project_root).is_some(),
    }
}

/// The project's logo file, when `project.logo` names one the web app
/// can show: an existing `.svg` file of at most [`LOGO_MAX_BYTES`].
/// `None` for an unset key and for a file that fails any of the three,
/// so "has a logo" and "the logo can be served" are one question with
/// one answer.
///
/// Only SVG, by extension: the file is served as `image/svg+xml`, and
/// a logo has to stay sharp from a 16-pixel tab icon upwards.
pub fn logo_file(project: &ProjectMeta, project_root: &Path) -> Option<PathBuf> {
    let configured = project.logo.as_ref()?;
    let is_svg = configured
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
    if !is_svg {
        return None;
    }
    let path = project_root.join(configured);
    let metadata = std::fs::metadata(&path).ok()?;
    (metadata.is_file() && metadata.len() <= LOGO_MAX_BYTES).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(logo: Option<&str>) -> ProjectMeta {
        ProjectMeta {
            name: "Test".into(),
            description: String::new(),
            logo: logo.map(PathBuf::from),
        }
    }

    fn root_with(file_name: &str, bytes: usize) -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("tempdir");
        std::fs::write(root.path().join(file_name), vec![b' '; bytes]).expect("write logo");
        root
    }

    #[test]
    fn an_unset_logo_is_no_logo() {
        let root = root_with("logo.svg", 10);
        assert_eq!(logo_file(&project(None), root.path()), None);
    }

    #[test]
    fn an_existing_svg_is_the_logo_whatever_the_case_of_its_extension() {
        let root = root_with("logo.SVG", 10);
        assert_eq!(
            logo_file(&project(Some("logo.SVG")), root.path()),
            Some(root.path().join("logo.SVG"))
        );
    }

    #[test]
    fn a_missing_file_is_no_logo() {
        let root = root_with("logo.svg", 10);
        assert_eq!(logo_file(&project(Some("other.svg")), root.path()), None);
    }

    #[test]
    fn a_file_that_is_not_an_svg_is_no_logo() {
        let root = root_with("logo.png", 10);
        assert_eq!(logo_file(&project(Some("logo.png")), root.path()), None);
    }

    #[test]
    fn a_file_over_the_size_limit_is_no_logo() {
        let root = root_with("logo.svg", LOGO_MAX_BYTES as usize + 1);
        assert_eq!(logo_file(&project(Some("logo.svg")), root.path()), None);
    }

    #[test]
    fn a_directory_is_no_logo() {
        let root = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir(root.path().join("logo.svg")).expect("create directory");
        assert_eq!(logo_file(&project(Some("logo.svg")), root.path()), None);
    }
}
