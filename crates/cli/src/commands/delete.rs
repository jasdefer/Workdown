//! `workdown delete` — remove a work item.
//!
//! Thin wrapper over [`workdown_core::operations::delete::run_delete`];
//! output goes through
//! [`super::mutation_output::render_delete_outcome`].

use std::path::Path;
use std::process::ExitCode;

use workdown_core::model::config::Config;
use workdown_core::model::WorkItemId;
use workdown_core::operations::delete::{run_delete, DeleteOptions};

use crate::cli::output;
use crate::commands::mutation_output::render_delete_outcome;

pub fn run_delete_command(
    config: &Config,
    project_root: &Path,
    config_path: &Path,
    id: &str,
    options: DeleteOptions,
) -> anyhow::Result<ExitCode> {
    let work_item_id = WorkItemId::from(id.to_owned());

    match run_delete(config, project_root, config_path, &work_item_id, options) {
        Ok(outcome) => Ok(render_delete_outcome(&outcome)),
        Err(error) => {
            output::error(&error.to_string());
            Ok(ExitCode::FAILURE)
        }
    }
}
