//! `workdown delete` — remove a work item, and decide what happens to
//! the items that point at it.
//!
//! The operation deletes a *set* of items. One item is a set of one;
//! the cascade is a step before everything else that grows the set:
//! for each link field the caller names, the items pointing at a member
//! through that field join it, and so on down. No field is the
//! hierarchy, so "the children" are simply the referrers through
//! whichever field the caller picked.
//!
//! Items that stay and point at a deleted one lose that reference,
//! unless the caller keeps the references on purpose. A kept reference
//! becomes a broken link that validation reports.
//!
//! Same three-phase shape as the other mutations: `preflight` →
//! `compute_plan` → `execute_plan`. A dry run stops after the plan and
//! returns it as the outcome, which is also how a front end asks what a
//! deletion would do before confirming it. Finding referrers, rewriting
//! link fields and the textual scan are shared with `rename`: see
//! [`crate::operations::references`].

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::model::config::Config;
use crate::model::diagnostic::Diagnostic;
use crate::model::resources::Resources;
use crate::model::schema::{FieldType, Schema};
use crate::model::WorkItemId;
use crate::operations::frontmatter_io::{write_file_atomically, FrontmatterRewriteError};
use crate::operations::references::{
    link_field_names, referrers, scan_textual_matches, stage_link_rewrite, ProjectTextFiles,
    RewrittenFile, StagedWrite, TargetChange, TextualMatch,
};
use crate::parser;
use crate::parser::schema::SchemaLoadError;
use crate::store::Store;

// ── Public types ─────────────────────────────────────────────────────

/// What the caller decides about a deletion.
#[derive(Debug, Clone, Default)]
pub struct DeleteOptions {
    /// Leave references to the deleted items in the items that remain.
    /// They become broken links.
    pub keep_references: bool,
    /// Link fields to follow backwards: an item pointing at a deleted
    /// one through one of these is deleted too, and so is everything
    /// pointing at it the same way.
    pub cascade_fields: Vec<String>,
    /// When true, return the plan but touch nothing on disk.
    pub dry_run: bool,
}

/// The result of a successful (or dry-run) deletion.
///
/// `mutation_caused_warning` follows the convention of every mutation:
/// `true` if a diagnostic exists after the write that was not there
/// before. Deleting with kept references sets it by design.
#[derive(Debug)]
pub struct DeleteOutcome {
    /// The item the caller asked to delete.
    pub id: WorkItemId,
    /// Every deleted item, the requested one last.
    pub deleted: Vec<DeletedItem>,
    /// Per link field, the items that point at a deleted one through
    /// it, in schema order. Fields nobody points through are left out.
    pub references: Vec<FieldReferences>,
    /// Whether the references of the remaining items were left in place.
    pub references_kept: bool,
    /// The files whose references were removed. Empty when kept.
    pub rewritten_files: Vec<RewrittenFile>,
    /// Mentions of a deleted id outside typed link fields, in files
    /// that remain. Warn-only; never rewritten.
    pub textual_matches: Vec<TextualMatch>,
    /// Full post-write diagnostic list (or empty under `dry_run`).
    pub warnings: Vec<Diagnostic>,
    pub mutation_caused_warning: bool,
    pub dry_run: bool,
}

#[derive(Debug, Clone)]
pub struct DeletedItem {
    pub id: WorkItemId,
    pub path: PathBuf,
}

/// The items pointing at a deleted one through one link field: the
/// ones that stay, and the ones that are deleted with it. The item the
/// caller asked to delete is in neither list.
#[derive(Debug, Clone)]
pub struct FieldReferences {
    pub field: String,
    /// Items that stay. They lose the reference, or keep it as a
    /// broken link. Sorted by id.
    pub remaining: Vec<WorkItemId>,
    /// Items that are deleted too, whichever cascade field brought
    /// them into the set. Sorted by id.
    pub deleted: Vec<WorkItemId>,
}

/// Errors returned by [`run_delete`].
///
/// All variants except `PartialFailure` are pre-write hard fails: the
/// project is untouched.
#[derive(Debug, thiserror::Error)]
pub enum DeleteError {
    #[error("failed to load schema: {0}")]
    SchemaLoad(#[from] SchemaLoadError),

    #[error("failed to load work items: {0}")]
    StoreLoad(#[from] std::io::Error),

    #[error("unknown work item '{id}'")]
    UnknownItem { id: String },

    #[error("unknown field '{field}': a cascade follows a link field of the schema")]
    UnknownCascadeField { field: String },

    #[error("field '{field}' is not a link field: a cascade follows `link` and `links` fields")]
    CascadeFieldNotALink { field: String },

    /// A referring file could not be read or parsed for the rewrite.
    #[error(transparent)]
    Referrer(#[from] FrontmatterRewriteError),

    /// Boxed to keep `Result<_, DeleteError>` cheap to pass around.
    #[error(transparent)]
    PartialFailure(Box<PartialFailureContext>),
}

/// Detail for [`DeleteError::PartialFailure`]. The requested item is
/// removed last, so it still exists whenever this is returned and the
/// same command picks up where it stopped.
#[derive(Debug, thiserror::Error)]
#[error(
    "partial failure deleting '{id}'. \
     Rewrote {} file(s), removed {} file(s); failed at '{}'. \
     Re-run the same command to finish.",
    .rewritten.len(),
    .removed.len(),
    .failed.display(),
)]
pub struct PartialFailureContext {
    pub id: String,
    pub rewritten: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
    pub failed: PathBuf,
    pub source: std::io::Error,
}

// ── Public API ───────────────────────────────────────────────────────

/// Delete a work item, and with it whatever `options` asks for.
/// `config_path` is where `config` was read from; the textual scan
/// reads that file too.
///
/// 1. **Preflight** — load schema and store, check the id and the
///    cascade fields, snapshot the diagnostics, grow the set of items
///    to delete through the cascade fields.
/// 2. **Compute plan** — list who still points at the set, stage the
///    files that lose a reference, scan for textual mentions.
/// 3. **Execute** — referrer writes first, then the removals with the
///    requested item last. An I/O failure returns `PartialFailure`;
///    running the same deletion again finishes it.
pub fn run_delete(
    config: &Config,
    project_root: &Path,
    config_path: &Path,
    id: &WorkItemId,
    options: DeleteOptions,
) -> Result<DeleteOutcome, DeleteError> {
    let context = preflight(config, project_root, config_path, id, &options)?;
    let plan = compute_plan(&context, &options)?;
    execute_plan(context, plan, options)
}

// ── Phase 1: preflight ───────────────────────────────────────────────

struct DeleteContext {
    schema: Schema,
    resources: Resources,
    items_path: PathBuf,
    text_files: ProjectTextFiles,
    id: WorkItemId,
    /// The ids to delete, the requested one included.
    doomed: HashSet<WorkItemId>,
    pre_diagnostics: Vec<Diagnostic>,
    store: Store,
}

fn preflight(
    config: &Config,
    project_root: &Path,
    config_path: &Path,
    id: &WorkItemId,
    options: &DeleteOptions,
) -> Result<DeleteContext, DeleteError> {
    let schema = parser::schema::load_schema(&project_root.join(&config.schema))?;

    for field in &options.cascade_fields {
        let definition =
            schema
                .fields
                .get(field)
                .ok_or_else(|| DeleteError::UnknownCascadeField {
                    field: field.clone(),
                })?;
        if !matches!(definition.field_type(), FieldType::Link | FieldType::Links) {
            return Err(DeleteError::CascadeFieldNotALink {
                field: field.clone(),
            });
        }
    }

    let items_path = project_root.join(&config.paths.work_items);
    // A missing or malformed resources.yaml degrades to empty resources
    // here; `workdown validate` owns reporting it.
    let (resources, _) =
        crate::resources_check::load_and_check(&project_root.join(&config.paths.resources));
    let store = Store::load_with_resources(&items_path, &schema, &resources)?;

    if store.get(id.as_str()).is_none() {
        return Err(DeleteError::UnknownItem { id: id.to_string() });
    }

    let mut pre_diagnostics: Vec<Diagnostic> = store.diagnostics().to_vec();
    pre_diagnostics.extend(crate::rules::evaluate(&store, &schema));

    let doomed = cascade(&store, id, &options.cascade_fields);

    Ok(DeleteContext {
        text_files: ProjectTextFiles::resolve(config, project_root, config_path),
        schema,
        resources,
        items_path,
        id: id.clone(),
        doomed,
        pre_diagnostics,
        store,
    })
}

/// The requested item plus everything that points at it through one of
/// `cascade_fields`, followed until nothing new turns up. A reference
/// cycle ends the walk on its own: an item joins the set once.
fn cascade(store: &Store, id: &WorkItemId, cascade_fields: &[String]) -> HashSet<WorkItemId> {
    let mut doomed: HashSet<WorkItemId> = HashSet::from([id.clone()]);
    let mut frontier: Vec<WorkItemId> = vec![id.clone()];
    while let Some(target) = frontier.pop() {
        for field in cascade_fields {
            for item in store.referring_items(target.as_str(), field) {
                if doomed.insert(item.id.clone()) {
                    frontier.push(item.id.clone());
                }
            }
        }
    }
    doomed
}

// ── Phase 2: compute plan ────────────────────────────────────────────

struct DeletePlan {
    /// Files to remove, the requested item last.
    removals: Vec<DeletedItem>,
    references: Vec<FieldReferences>,
    /// Empty when references are kept.
    referrer_writes: Vec<StagedWrite>,
    textual_matches: Vec<TextualMatch>,
}

fn compute_plan(
    context: &DeleteContext,
    options: &DeleteOptions,
) -> Result<DeletePlan, DeleteError> {
    let doomed = &context.doomed;

    // Sorted by id for a stable order, then the requested item moved to
    // the end: while it exists, the same command can be run again.
    let mut ordered_ids: Vec<&WorkItemId> = doomed.iter().filter(|id| **id != context.id).collect();
    ordered_ids.sort_by(|left, right| left.as_str().cmp(right.as_str()));
    ordered_ids.push(&context.id);
    let removals: Vec<DeletedItem> = ordered_ids
        .into_iter()
        .map(|id| DeletedItem {
            id: id.clone(),
            path: context
                .store
                .get(id.as_str())
                .expect("a deleted id came from the store")
                .source_path
                .clone(),
        })
        .collect();

    let references = link_field_names(&context.schema)
        .filter_map(|field| {
            let mut pointing: Vec<WorkItemId> = doomed
                .iter()
                .flat_map(|target| context.store.referring_items(target.as_str(), field))
                .map(|item| item.id.clone())
                .filter(|id| *id != context.id)
                .collect();
            pointing.sort_by(|left, right| left.as_str().cmp(right.as_str()));
            pointing.dedup();
            let (deleted, remaining): (Vec<WorkItemId>, Vec<WorkItemId>) =
                pointing.into_iter().partition(|id| doomed.contains(id));
            (!remaining.is_empty() || !deleted.is_empty()).then(|| FieldReferences {
                field: field.clone(),
                remaining,
                deleted,
            })
        })
        .collect();

    let mut referrer_writes = Vec::new();
    if !options.keep_references {
        for item in referrers(&context.store, &context.schema, doomed) {
            referrer_writes.push(stage_link_rewrite(
                &item.id,
                &item.source_path,
                item.source_path.clone(),
                &context.schema,
                /* drop_id_key = */ false,
                |target| {
                    if doomed.contains(target) {
                        TargetChange::Remove
                    } else {
                        TargetChange::Keep
                    }
                },
            )?);
        }
    }

    // A mention inside a file that is itself deleted is nobody's
    // concern afterwards.
    let removed_paths: HashSet<&Path> = removals.iter().map(|item| item.path.as_path()).collect();
    let textual_matches = removals
        .iter()
        .flat_map(|item| scan_textual_matches(&context.store, &context.text_files, &item.id))
        .filter(|textual_match| !removed_paths.contains(textual_match.path.as_path()))
        .collect();

    Ok(DeletePlan {
        removals,
        references,
        referrer_writes,
        textual_matches,
    })
}

// ── Phase 3: execute + finalize ──────────────────────────────────────

fn execute_plan(
    context: DeleteContext,
    plan: DeletePlan,
    options: DeleteOptions,
) -> Result<DeleteOutcome, DeleteError> {
    let rewritten_files: Vec<RewrittenFile> = plan
        .referrer_writes
        .iter()
        .map(StagedWrite::to_rewritten_file)
        .collect();

    let mut warnings = Vec::new();
    let mut mutation_caused_warning = false;

    if !options.dry_run {
        let mut rewritten: Vec<PathBuf> = Vec::new();
        let mut removed: Vec<PathBuf> = Vec::new();
        let partial_failure = |rewritten, removed, failed: &Path, source| {
            DeleteError::PartialFailure(Box::new(PartialFailureContext {
                id: context.id.to_string(),
                rewritten,
                removed,
                failed: failed.to_path_buf(),
                source,
            }))
        };

        // References first: a failure here leaves every item in place.
        for staged in &plan.referrer_writes {
            if let Err(source) = write_file_atomically(&staged.path, &staged.new_content) {
                return Err(partial_failure(rewritten, removed, &staged.path, source));
            }
            rewritten.push(staged.path.clone());
        }
        for item in &plan.removals {
            if let Err(source) = std::fs::remove_file(&item.path) {
                return Err(partial_failure(rewritten, removed, &item.path, source));
            }
            removed.push(item.path.clone());
        }

        // Reload and diff. Pre-existing warnings remain visible in
        // `warnings`; `mutation_caused_warning` only flags new ones.
        let reloaded =
            Store::load_with_resources(&context.items_path, &context.schema, &context.resources)?;
        warnings = reloaded.diagnostics().to_vec();
        warnings.extend(crate::rules::evaluate(&reloaded, &context.schema));
        mutation_caused_warning = crate::operations::diagnostics::introduced_by_mutation(
            &context.pre_diagnostics,
            &warnings,
        );
    }

    Ok(DeleteOutcome {
        id: context.id,
        deleted: plan.removals,
        references: plan.references,
        references_kept: options.keep_references,
        rewritten_files,
        textual_matches: plan.textual_matches,
        warnings,
        mutation_caused_warning,
        dry_run: options.dry_run,
    })
}
