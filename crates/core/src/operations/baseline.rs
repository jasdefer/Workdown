//! The project as an item mutation finds it, and as it leaves it.
//!
//! `add`, `set`, `body`, `rename` and `delete` all load the same things
//! before they write (resources, the store, the diagnostics the project
//! already has) and load the store again afterwards to say what the
//! write introduced. This module is that frame, once: which diagnostics
//! count for a mutation, and how a broken `resources.yaml` is treated,
//! are decided here and nowhere else.
//!
//! The schema is loaded by the operation and handed in, because each
//! operation checks its own arguments against it before the items are
//! read, and reports its own error for it.
//!
//! The diff itself is [`crate::operations::diagnostics`].

use std::path::{Path, PathBuf};

use crate::model::config::Config;
use crate::model::diagnostic::Diagnostic;
use crate::model::resources::Resources;
use crate::model::schema::Schema;
use crate::operations::diagnostics::introduced_by_mutation;
use crate::store::Store;

/// The loaded project before the write.
pub(crate) struct MutationBaseline {
    pub schema: Schema,
    pub store: Store,
    pub items_path: PathBuf,
    /// Resources feed `$constants.<name>` in compute expressions; kept
    /// so the reload derives the same values as the first load.
    resources: Resources,
    /// What the project reported before the write.
    diagnostics: Vec<Diagnostic>,
}

/// What the project reports after the write.
pub(crate) struct AfterMutation {
    /// Every diagnostic, the ones that were there before included: a
    /// mutation shows the whole project, not only its own item, so
    /// chain conflicts and rollup effects are visible where they arise.
    pub warnings: Vec<Diagnostic>,
    /// `true` if one of them was not there before the write.
    pub mutation_caused_warning: bool,
}

impl MutationBaseline {
    /// Load resources and items, and record the diagnostics.
    ///
    /// A missing or malformed `resources.yaml` degrades to empty
    /// resources; `workdown validate` owns reporting it.
    pub(crate) fn load(
        config: &Config,
        project_root: &Path,
        schema: Schema,
    ) -> std::io::Result<Self> {
        let items_path = project_root.join(&config.paths.work_items);
        let (resources, _) =
            crate::resources_check::load_and_check(&project_root.join(&config.paths.resources));
        let store = Store::load_with_resources(&items_path, &schema, &resources)?;
        let diagnostics = mutation_diagnostics(&store, &schema);
        Ok(Self {
            schema,
            store,
            items_path,
            resources,
            diagnostics,
        })
    }

    /// Load the items again, after the write, and compare.
    ///
    /// The store is read from disk rather than patched in memory: only
    /// a fresh load resolves rollups and inverse links correctly.
    pub(crate) fn reload(&self) -> std::io::Result<AfterMutation> {
        let reloaded = Store::load_with_resources(&self.items_path, &self.schema, &self.resources)?;
        let warnings = mutation_diagnostics(&reloaded, &self.schema);
        let mutation_caused_warning = introduced_by_mutation(&self.diagnostics, &warnings);
        Ok(AfterMutation {
            warnings,
            mutation_caused_warning,
        })
    }
}

/// The diagnostics a mutation is judged by: what loading the items
/// reports, and the schema's rules.
fn mutation_diagnostics(store: &Store, schema: &Schema) -> Vec<Diagnostic> {
    let mut diagnostics = store.diagnostics().to_vec();
    diagnostics.extend(crate::rules::evaluate(store, schema));
    diagnostics
}
