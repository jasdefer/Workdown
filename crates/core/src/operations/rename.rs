//! `workdown rename` — change a work item's id.
//!
//! Two coupled effects: move the file on disk, and rewrite every other
//! item's `link`/`links` fields that point at the old id. Carved out of
//! `set` because the operation crosses files and changes identity rather
//! than mutating one field.
//!
//! Same three-phase shape as `set.rs`: `preflight` → `compute_plan` →
//! `execute_plan` + `finalize`.
//!
//! Finding the referrers, rewriting their link fields and scanning for
//! textual mentions are shared with `delete`: see
//! [`crate::operations::references`].

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::model::config::Config;
use crate::model::diagnostic::Diagnostic;
use crate::model::resources::Resources;
use crate::model::schema::Schema;
use crate::model::work_item::is_valid_id;
use crate::model::WorkItemId;
use crate::operations::frontmatter_io::{write_file_atomically, FrontmatterRewriteError};
use crate::operations::references::{
    referrers, scan_textual_matches, stage_link_rewrite, ProjectTextFiles, RewrittenFile,
    StagedWrite, TargetChange, TextualMatch,
};
use crate::parser;
use crate::parser::schema::SchemaLoadError;
use crate::store::Store;

// ── Public types ─────────────────────────────────────────────────────

/// Knobs the caller can flip without growing the function signature.
/// Currently just `dry_run`; future flags (force, verbose) land here.
#[derive(Debug, Clone, Default)]
pub struct RenameOptions {
    /// When true, return the plan but write nothing to disk.
    pub dry_run: bool,
}

/// The result of a successful (or dry-run) `workdown rename`.
///
/// `mutation_caused_warning` is the post-write reload diff, same
/// convention as `SetOutcome`: `true` if a diagnostic exists after the
/// write that wasn't already present before. Pre-existing project-wide
/// problems remain visible in `warnings` but don't fail this rename.
#[derive(Debug)]
pub struct RenameOutcome {
    pub old_id: WorkItemId,
    pub new_id: WorkItemId,
    pub old_path: PathBuf,
    pub new_path: PathBuf,
    /// Every file whose typed link fields were rewritten, including the
    /// renamed item itself (if it had self-links). Sorted by path.
    pub rewritten_files: Vec<RewrittenFile>,
    /// Occurrences of `old_id` outside typed link fields — bodies, YAML
    /// configs, templates, and the full contents of items that failed to
    /// parse. Warn-only; never rewritten.
    pub textual_matches: Vec<TextualMatch>,
    /// Full post-write diagnostic list (or empty under `dry_run`).
    pub warnings: Vec<Diagnostic>,
    pub mutation_caused_warning: bool,
    pub dry_run: bool,
}

/// Errors returned by [`run_rename`].
///
/// All variants except `PartialFailure` are pre-write hard fails — the
/// project is untouched. `PartialFailure` reports the in-between state
/// after an I/O error mid-execute, including which files were written
/// and which file is left over to delete.
#[derive(Debug, thiserror::Error)]
pub enum RenameError {
    #[error("failed to load schema: {0}")]
    SchemaLoad(#[from] SchemaLoadError),

    #[error("failed to load work items: {0}")]
    StoreLoad(#[from] std::io::Error),

    #[error("unknown work item '{id}'")]
    UnknownItem { id: String },

    #[error(
        "invalid new id '{id}': must be non-empty, lowercase alphanumeric with hyphens, \
         start with a letter or digit, and not end with a hyphen"
    )]
    InvalidNewId { id: String },

    #[error("an item with id '{id}' already exists")]
    IdAlreadyExists { id: String },

    #[error("a file already exists at '{}'", .path.display())]
    FileAlreadyExists { path: PathBuf },

    #[error("source and target ids are identical: '{id}'")]
    SameId { id: String },

    #[error("failed to read '{}': {source}", .path.display())]
    ReadTarget {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("failed to parse '{}': {source}", .path.display())]
    ParseTarget {
        path: PathBuf,
        source: parser::ParseError,
    },

    /// Heavy payload (~128 bytes of paths + an io error) is boxed to
    /// keep `Result<_, RenameError>` cheap to pass around at every
    /// internal call site. See `clippy::result_large_err`.
    #[error(transparent)]
    PartialFailure(Box<PartialFailureContext>),
}

/// Detail for [`RenameError::PartialFailure`]. Boxed in the error
/// enum so the rest of the variants stay small.
#[derive(Debug, thiserror::Error)]
#[error(
    "partial failure renaming '{old_id}' → '{new_id}'. \
     Wrote {} file(s); failed writing '{}'. \
     Source file still at '{}'. \
     Re-run `workdown rename {old_id} {new_id}` to recover.",
    .written.len(),
    .failed.display(),
    .leftover_old_path.display(),
)]
pub struct PartialFailureContext {
    pub old_id: String,
    pub new_id: String,
    pub written: Vec<PathBuf>,
    pub failed: PathBuf,
    pub leftover_old_path: PathBuf,
    pub source: std::io::Error,
}

// ── Public API ───────────────────────────────────────────────────────

/// Rename a work item. `config_path` is where `config` was read from;
/// the textual scan reads that file too.
///
/// Three phases:
///
/// 1. **Preflight** — validate, load schema + store, snapshot
///    pre-write diagnostics, enumerate referrers across every
///    `Link`/`Links` schema field. Excludes the renamed item itself —
///    its own file (and any self-links) are handled in the move step.
/// 2. **Compute plan** — for each referrer, parse its frontmatter and
///    substitute `old_id → new_id` in typed link fields. For the
///    renamed item, do the same substitution *and* drop the `id:` key.
///    Run the textual scan over bodies, configs, templates, and any
///    unparseable items.
/// 3. **Execute** — referrer writes first (sorted by path), then the
///    renamed file: write new path, remove old. On any I/O failure
///    returns `PartialFailure` naming the leftover file; the operation
///    is recoverable by re-running.
pub fn run_rename(
    config: &Config,
    project_root: &Path,
    config_path: &Path,
    old_id: &WorkItemId,
    new_id: &WorkItemId,
    options: RenameOptions,
) -> Result<RenameOutcome, RenameError> {
    let context = preflight(config, project_root, config_path, old_id, new_id)?;
    let plan = compute_plan(&context)?;
    execute_plan(context, plan, options)
}

// ── Phase 1: preflight ───────────────────────────────────────────────

/// Data carried from preflight into compute/execute/finalize.
///
/// Owns what it needs (paths, schema, store snapshot) so downstream
/// phases don't re-borrow the config or re-load the store.
struct RenameContext {
    schema: Schema,
    /// Resources feed `$constants.<name>` in compute expressions —
    /// loaded once so the pre- and post-write snapshots derive the same
    /// values.
    resources: Resources,
    items_path: PathBuf,
    text_files: ProjectTextFiles,
    old_id: WorkItemId,
    new_id: WorkItemId,
    old_path: PathBuf,
    new_path: PathBuf,
    /// Other items whose typed link fields contain `old_id`, sorted by
    /// path. Renamed item is intentionally excluded — handled
    /// separately.
    referrers: Vec<(WorkItemId, PathBuf)>,
    /// Pre-write `Store::load` + `rules::evaluate` snapshot. Diffed
    /// against the post-write snapshot to drive `mutation_caused_warning`.
    pre_diagnostics: Vec<Diagnostic>,
    store: Store,
}

fn preflight(
    config: &Config,
    project_root: &Path,
    config_path: &Path,
    old_id: &WorkItemId,
    new_id: &WorkItemId,
) -> Result<RenameContext, RenameError> {
    if old_id == new_id {
        return Err(RenameError::SameId {
            id: old_id.to_string(),
        });
    }

    if !is_valid_id(new_id.as_str()) {
        return Err(RenameError::InvalidNewId {
            id: new_id.to_string(),
        });
    }

    let schema_path = project_root.join(&config.schema);
    let schema = parser::schema::load_schema(&schema_path)?;

    let items_path = project_root.join(&config.paths.work_items);
    let resources_path = project_root.join(&config.paths.resources);
    // A missing or malformed resources.yaml degrades to empty resources
    // here — `workdown validate` owns reporting it.
    let (resources, _) = crate::resources_check::load_and_check(&resources_path);
    let store = Store::load_with_resources(&items_path, &schema, &resources)?;

    let renamed_item = store
        .get(old_id.as_str())
        .ok_or_else(|| RenameError::UnknownItem {
            id: old_id.to_string(),
        })?;
    let old_path = renamed_item.source_path.clone();

    if store.get(new_id.as_str()).is_some() {
        return Err(RenameError::IdAlreadyExists {
            id: new_id.to_string(),
        });
    }

    let new_path = items_path.join(format!("{new_id}.md"));

    // Catch on-disk shadow files (e.g. an unparseable `.md` at the
    // target path that didn't make it into the store) and any
    // pre-existing parsed item whose filename happens to match
    // `<new_id>.md` even though its id differs.
    //
    // Skip this when new_path == old_path: that's the filename-≠-id
    // case where the user is reconciling an explicit `id:` key with the
    // filename. No collision, just a rewrite of the same file.
    if new_path != old_path && new_path.exists() {
        return Err(RenameError::FileAlreadyExists { path: new_path });
    }

    // Snapshot pre-write diagnostics for the post-write diff.
    let mut pre_diagnostics: Vec<Diagnostic> = store.diagnostics().to_vec();
    pre_diagnostics.extend(crate::rules::evaluate(&store, &schema));

    let renamed: HashSet<WorkItemId> = HashSet::from([old_id.clone()]);
    let referrers = referrers(&store, &schema, &renamed)
        .into_iter()
        .map(|item| (item.id.clone(), item.source_path.clone()))
        .collect();

    Ok(RenameContext {
        text_files: ProjectTextFiles::resolve(config, project_root, config_path),
        schema,
        resources,
        items_path,
        old_id: old_id.clone(),
        new_id: new_id.clone(),
        old_path,
        new_path,
        referrers,
        pre_diagnostics,
        store,
    })
}

// ── Phase 2: compute plan ────────────────────────────────────────────

/// In-memory description of every disk write the rename will perform.
/// Built once, consumed by `execute_plan` (or returned unchanged under
/// `--dry-run`).
struct RenamePlan {
    /// Referrer file writes — sorted by path for determinism. Each
    /// staged write replaces the existing file at its path.
    referrer_writes: Vec<StagedWrite>,
    /// The renamed file's write. Path is `new_path`; the original at
    /// `old_path` is removed after this write succeeds.
    renamed_file_write: StagedWrite,
    /// Warn-only textual mentions of `old_id` outside typed link fields.
    textual_matches: Vec<TextualMatch>,
}

impl RenamePlan {
    /// The files the rename changes. The renamed file is always among
    /// them, even without a self-link to rewrite: its `id:` key was
    /// dropped and it moved.
    fn rewritten_files(&self) -> Vec<RewrittenFile> {
        self.referrer_writes
            .iter()
            .filter(|staged| !staged.field_rewrites.is_empty())
            .chain(std::iter::once(&self.renamed_file_write))
            .map(StagedWrite::to_rewritten_file)
            .collect()
    }
}

fn compute_plan(context: &RenameContext) -> Result<RenamePlan, RenameError> {
    let replace_old_id = |target: &str| {
        if target == context.old_id.as_str() {
            TargetChange::ReplaceWith(context.new_id.to_string())
        } else {
            TargetChange::Keep
        }
    };

    let mut referrer_writes = Vec::with_capacity(context.referrers.len());
    for (id, path) in &context.referrers {
        referrer_writes.push(
            stage_link_rewrite(
                id,
                path,
                path.clone(),
                &context.schema,
                /* drop_id_key = */ false,
                replace_old_id,
            )
            .map_err(staging_error)?,
        );
    }

    // The renamed file is staged to its new location, with any link to
    // itself rewritten and the `id:` key dropped: the new filename
    // carries the id.
    let renamed_file_write = stage_link_rewrite(
        &context.old_id,
        &context.old_path,
        context.new_path.clone(),
        &context.schema,
        /* drop_id_key = */ true,
        replace_old_id,
    )
    .map_err(staging_error)?;

    let textual_matches =
        scan_textual_matches(&context.store, &context.text_files, &context.old_id);

    Ok(RenamePlan {
        referrer_writes,
        renamed_file_write,
        textual_matches,
    })
}

/// Staging only reads and parses; the write variant cannot come back
/// from it and is mapped for completeness.
fn staging_error(error: FrontmatterRewriteError) -> RenameError {
    match error {
        FrontmatterRewriteError::Read { path, source }
        | FrontmatterRewriteError::Write { path, source } => {
            RenameError::ReadTarget { path, source }
        }
        FrontmatterRewriteError::Parse { path, source } => {
            RenameError::ParseTarget { path, source }
        }
    }
}

// ── Phase 3: execute + finalize ──────────────────────────────────────

fn execute_plan(
    context: RenameContext,
    plan: RenamePlan,
    options: RenameOptions,
) -> Result<RenameOutcome, RenameError> {
    if options.dry_run {
        let rewritten_files = plan.rewritten_files();
        return Ok(RenameOutcome {
            old_id: context.old_id,
            new_id: context.new_id,
            old_path: context.old_path,
            new_path: context.new_path,
            rewritten_files,
            textual_matches: plan.textual_matches,
            warnings: Vec::new(),
            mutation_caused_warning: false,
            dry_run: true,
        });
    }

    let mut written: Vec<PathBuf> = Vec::new();

    // Referrer writes first, in the path order preflight gave them.
    for staged in &plan.referrer_writes {
        if let Err(source) = write_file_atomically(&staged.path, &staged.new_content) {
            return Err(partial_failure(
                &context,
                written,
                staged.path.clone(),
                source,
            ));
        }
        written.push(staged.path.clone());
    }

    // Renamed file last. Write the new path first, then remove the old
    // path. When new_path == old_path (filename-≠-id reconciliation),
    // skip the remove — we'd otherwise delete the file we just wrote.
    let renamed_write = &plan.renamed_file_write;
    if let Err(source) = write_file_atomically(&renamed_write.path, &renamed_write.new_content) {
        return Err(partial_failure(
            &context,
            written,
            renamed_write.path.clone(),
            source,
        ));
    }
    written.push(renamed_write.path.clone());

    if context.new_path != context.old_path {
        if let Err(source) = std::fs::remove_file(&context.old_path) {
            return Err(partial_failure(
                &context,
                written,
                context.old_path.clone(),
                source,
            ));
        }
    }

    let rewritten_files = plan.rewritten_files();

    // Reload and diff. Pre-existing warnings remain visible in
    // `warnings`; `mutation_caused_warning` only flags new ones.
    let reloaded =
        Store::load_with_resources(&context.items_path, &context.schema, &context.resources)?;
    let mut post_diagnostics: Vec<Diagnostic> = reloaded.diagnostics().to_vec();
    post_diagnostics.extend(crate::rules::evaluate(&reloaded, &context.schema));

    let mutation_caused_warning = crate::operations::diagnostics::introduced_by_mutation(
        &context.pre_diagnostics,
        &post_diagnostics,
    );

    Ok(RenameOutcome {
        old_id: context.old_id,
        new_id: context.new_id,
        old_path: context.old_path,
        new_path: context.new_path,
        rewritten_files,
        textual_matches: plan.textual_matches,
        warnings: post_diagnostics,
        mutation_caused_warning,
        dry_run: false,
    })
}

/// Build a `RenameError::PartialFailure` carrying the boxed context.
/// Centralized so the three execute-phase call sites stay terse.
fn partial_failure(
    context: &RenameContext,
    written: Vec<PathBuf>,
    failed: PathBuf,
    source: std::io::Error,
) -> RenameError {
    RenameError::PartialFailure(Box::new(PartialFailureContext {
        old_id: context.old_id.to_string(),
        new_id: context.new_id.to_string(),
        written,
        failed,
        leftover_old_path: context.old_path.clone(),
        source,
    }))
}
