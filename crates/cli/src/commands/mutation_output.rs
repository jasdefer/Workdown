//! Shared output rendering for `workdown` field-mutation commands.
//!
//! Each mutation command (`set` in every mode — plain value,
//! `--append`, `--remove`, `--delta`, `--toggle` — and `unset`) picks
//! the format that matches what the user asked for. Pre-existing diagnostics surfaced after the write
//! flow through the same per-mode entry point so the call sites stay
//! uniform.

use std::process::ExitCode;

use workdown_core::operations::delete::DeleteOutcome;
use workdown_core::operations::references::{FieldRewrite, TextualMatch, TextualMatchKind};
use workdown_core::operations::rename::RenameOutcome;
use workdown_core::operations::set::SetOutcome;

use crate::cli::output;

/// Which kind of mutation produced this outcome.
///
/// Drives the headline format only — the warning list and exit-code
/// derivation are identical across modes. Variants that carry the
/// operand (e.g. `Append`/`Remove`) need it for the operator line:
/// the outcome's previous/new values don't contain the user's input
/// directly.
#[derive(Debug, Clone)]
pub enum MutationMode {
    Replace,
    Unset,
    Append(Vec<serde_yaml::Value>),
    Remove(Vec<serde_yaml::Value>),
    /// Numeric / duration / date delta. `operand` is the **magnitude**
    /// (sign already stripped); `is_negative` drives the displayed
    /// operator. Carrying the operand here keeps the renderer
    /// independent of how the core represents the delta internally
    /// (signed `i64`, `Number`, etc.).
    Delta {
        operand: String,
        is_negative: bool,
    },
    Toggle,
}

/// Print the per-mutation headline plus every warning, and return the
/// exit code derived from `outcome.mutation_caused_warning`.
///
/// Order: headline → operation-level info messages → diagnostic
/// warnings. Info messages describe what the operation did (e.g. a
/// duplicate append) and never affect the exit code; warnings come from
/// the post-write store reload and do.
///
/// The policy across every mutating command: **a warning this mutation
/// caused fails the command; a warning that was already there does
/// not.** The post-write reload sees the whole project, so it surfaces
/// both — only the first kind is this invocation's doing, and only the
/// first kind should stop a script.
///
/// `workdown body` looks like an exception and is not. It prints the
/// same warnings but always exits successfully, because body text goes
/// through no schema validation and so cannot cause one: every warning
/// it prints is pre-existing by construction. Same rule, no branch to
/// write.
pub fn render_outcome(id: &str, field: &str, mode: MutationMode, outcome: &SetOutcome) -> ExitCode {
    let headline = match &mode {
        MutationMode::Replace => format_replace(field, outcome),
        MutationMode::Unset => format_unset(field, outcome),
        MutationMode::Append(operand) => format_append(field, operand, outcome),
        MutationMode::Remove(operand) => format_remove(field, operand, outcome),
        MutationMode::Delta {
            operand,
            is_negative,
        } => format_delta(field, operand, *is_negative, outcome),
        MutationMode::Toggle => format_toggle(field, outcome),
    };
    output::success(&format!("{id}: {headline}"));

    for info_message in &outcome.info_messages {
        output::info(info_message);
    }

    for warning in &outcome.warnings {
        output::warning(&warning.to_string());
    }

    if outcome.mutation_caused_warning {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

// ── Per-mode formatters ──────────────────────────────────────────────

fn format_replace(field: &str, outcome: &SetOutcome) -> String {
    let previous = render_optional(outcome.previous_value.as_ref());
    let new = render_optional(outcome.new_value.as_ref());
    format!("{field}: {previous} → {new}")
}

fn format_unset(field: &str, outcome: &SetOutcome) -> String {
    match &outcome.previous_value {
        Some(value) => format!("{field}: {} → (cleared)", format_yaml_value(value)),
        None => format!("{field}: (already absent)"),
    }
}

fn format_append(field: &str, operand: &[serde_yaml::Value], outcome: &SetOutcome) -> String {
    let previous = format_sequence_value(outcome.previous_value.as_ref());
    let operand_rendered = format_sequence_literal(operand);
    let new = format_sequence_value(outcome.new_value.as_ref());
    format!("{field}: {previous} + {operand_rendered} = {new}")
}

fn format_remove(field: &str, operand: &[serde_yaml::Value], outcome: &SetOutcome) -> String {
    let previous = format_sequence_value(outcome.previous_value.as_ref());
    let operand_rendered = format_sequence_literal(operand);
    let new = format_sequence_value(outcome.new_value.as_ref());
    format!("{field}: {previous} - {operand_rendered} = {new}")
}

fn format_delta(field: &str, operand: &str, is_negative: bool, outcome: &SetOutcome) -> String {
    // Preconditions guarantee both values are present for delta — keep
    // defensive fallbacks just in case future flows produce a missing
    // side, but the typical path never hits them.
    let previous = render_optional(outcome.previous_value.as_ref());
    let new = render_optional(outcome.new_value.as_ref());
    let operator = if is_negative { "-" } else { "+" };
    format!("{field}: {previous} {operator} {operand} = {new}")
}

fn format_toggle(field: &str, outcome: &SetOutcome) -> String {
    let previous = render_optional(outcome.previous_value.as_ref());
    let new = render_optional(outcome.new_value.as_ref());
    format!("{field}: {previous} → {new}")
}

/// Render a possibly-absent field value as a sequence literal. Used by
/// collection-mode formatters where the displayed shape is always a
/// list — an absent field renders as `[]`, a scalar (defensive: file
/// hand-edited to a non-sequence) gets wrapped in brackets.
fn format_sequence_value(value: Option<&serde_yaml::Value>) -> String {
    match value {
        Some(serde_yaml::Value::Sequence(items)) => format_sequence_literal(items),
        Some(other) => format!("[{}]", format_yaml_value(other)),
        None => "[]".to_owned(),
    }
}

fn format_sequence_literal(items: &[serde_yaml::Value]) -> String {
    let rendered: Vec<String> = items.iter().map(format_yaml_value).collect();
    format!("[{}]", rendered.join(", "))
}

// ── Value rendering ──────────────────────────────────────────────────

fn render_optional(value: Option<&serde_yaml::Value>) -> String {
    match value {
        None => "(unset)".to_owned(),
        Some(value) => format_yaml_value(value),
    }
}

// ── Rename outcome ───────────────────────────────────────────────────

/// Print a rename outcome and return the exit code.
///
/// Output order: headline → per-file rewrites → textual matches →
/// reload warnings. Dry-run prefixes the headline so the user can tell
/// at a glance that nothing was written.
pub fn render_rename_outcome(outcome: &RenameOutcome) -> ExitCode {
    let dry_run_prefix = if outcome.dry_run { "[dry run] " } else { "" };
    let rewrite_count = outcome.rewritten_files.len();
    let textual_count = outcome.textual_matches.len();

    let summary = format!(
        "{dry_run_prefix}{old} → {new} ({rewrite_count} file{rewrite_plural} rewritten\
         , {textual_count} textual mention{textual_plural})",
        old = outcome.old_id,
        new = outcome.new_id,
        rewrite_plural = if rewrite_count == 1 { "" } else { "s" },
        textual_plural = if textual_count == 1 { "" } else { "s" },
    );
    output::success(&summary);

    for rewritten in &outcome.rewritten_files {
        if rewritten.field_rewrites.is_empty() {
            // Renamed file with no self-link rewrites — the move itself
            // is the only change. Useful to see the path written.
            output::info(&format!(
                "  {id}: (moved to {path})",
                id = rewritten.id,
                path = rewritten.path.display(),
            ));
            continue;
        }
        for field_rewrite in &rewritten.field_rewrites {
            output::info(&format!(
                "  {id}: {line}",
                id = rewritten.id,
                line = format_field_rewrite(field_rewrite),
            ));
        }
    }

    print_textual_matches(&outcome.textual_matches);

    for warning in &outcome.warnings {
        output::warning(&warning.to_string());
    }

    if outcome.mutation_caused_warning {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

// ── Delete outcome ───────────────────────────────────────────────────

/// Print a delete outcome and return the exit code.
///
/// Output order: headline → deleted items → what happened to the
/// references → textual matches → reload warnings.
pub fn render_delete_outcome(outcome: &DeleteOutcome) -> ExitCode {
    let verb = if outcome.dry_run {
        "[dry run] would delete"
    } else {
        "deleted"
    };
    let deleted_count = outcome.deleted.len();
    let summary = if deleted_count == 1 {
        format!("{verb} {id}", id = outcome.id)
    } else {
        format!(
            "{verb} {id} and {others} more item{plural}",
            id = outcome.id,
            others = deleted_count - 1,
            plural = if deleted_count == 2 { "" } else { "s" },
        )
    };
    output::success(&summary);

    for deleted in &outcome.deleted {
        output::info(&format!(
            "  {id}: {path}",
            id = deleted.id,
            path = deleted.path.display(),
        ));
    }

    if outcome.references_kept {
        for references in &outcome.references {
            for referrer in &references.remaining {
                output::warning(&format!(
                    "  {referrer}: {field} still points at a deleted item",
                    field = references.field,
                ));
            }
        }
    } else {
        for rewritten in &outcome.rewritten_files {
            for field_rewrite in &rewritten.field_rewrites {
                output::info(&format!(
                    "  {id}: {line}",
                    id = rewritten.id,
                    line = format_field_rewrite(field_rewrite),
                ));
            }
        }
    }

    print_textual_matches(&outcome.textual_matches);

    for warning in &outcome.warnings {
        output::warning(&warning.to_string());
    }

    if outcome.mutation_caused_warning {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

// ── Shared by rename and delete ──────────────────────────────────────

fn print_textual_matches(textual_matches: &[TextualMatch]) {
    for textual_match in textual_matches {
        output::warning(&format!(
            "  {kind} match for '{id}' at {path}:{line} — not rewritten, please review",
            kind = textual_match_kind_label(textual_match.kind),
            id = textual_match.id,
            path = textual_match.path.display(),
            line = textual_match.line,
        ));
    }
}

fn format_field_rewrite(field_rewrite: &FieldRewrite) -> String {
    let previous = format_yaml_value(&field_rewrite.previous_value);
    let new = match &field_rewrite.new_value {
        Some(value) => format_yaml_value(value),
        None => "(cleared)".to_owned(),
    };
    format!("{field}: {previous} → {new}", field = field_rewrite.field)
}

fn textual_match_kind_label(kind: TextualMatchKind) -> &'static str {
    match kind {
        TextualMatchKind::ItemBody => "body",
        TextualMatchKind::UnparseableItem => "unparseable item",
        TextualMatchKind::Config => "config",
        TextualMatchKind::Schema => "schema",
        TextualMatchKind::Views => "views",
        TextualMatchKind::Resources => "resources",
        TextualMatchKind::Template => "template",
    }
}

fn format_yaml_value(value: &serde_yaml::Value) -> String {
    match value {
        serde_yaml::Value::Null => "(null)".to_owned(),
        serde_yaml::Value::String(string) => string.clone(),
        serde_yaml::Value::Bool(boolean) => boolean.to_string(),
        serde_yaml::Value::Number(number) => number.to_string(),
        serde_yaml::Value::Sequence(items) => {
            let inner: Vec<String> = items.iter().map(format_yaml_value).collect();
            format!("[{}]", inner.join(", "))
        }
        serde_yaml::Value::Mapping(_) | serde_yaml::Value::Tagged(_) => {
            serde_yaml::to_string(value)
                .unwrap_or_default()
                .trim()
                .to_owned()
        }
    }
}
