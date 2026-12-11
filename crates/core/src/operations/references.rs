//! References to a work item: who holds them, how they are rewritten,
//! and where an id is merely mentioned.
//!
//! Two operations change what an id means for the rest of the project:
//! `rename` gives it a new spelling, `delete` takes it away. Both have
//! to answer the same three questions, and this module answers them
//! once:
//!
//! - **Who refers to it?** `referrers` walks every `link`/`links`
//!   field of the schema. No field is the hierarchy; a child is a
//!   referrer through a `link` field like any other.
//! - **How does a referring file change?** `stage_link_rewrite` reads
//!   one item file and applies a `TargetChange` to every link value:
//!   replace the id (rename) or drop it (delete). Nothing is written
//!   here; the caller decides the order of its writes.
//! - **Where is the id only mentioned?** `scan_textual_matches` finds
//!   it outside typed link fields: bodies, the project's YAML files,
//!   templates, items that do not parse. Reported, never rewritten.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::model::config::Config;
use crate::model::diagnostic::Diagnostic;
use crate::model::schema::{FieldType, Schema};
use crate::model::work_item::WorkItem;
use crate::model::WorkItemId;
use crate::operations::frontmatter_io::{build_frontmatter_yaml, FrontmatterRewriteError};
use crate::parser;
use crate::store::Store;

// ── Public types ─────────────────────────────────────────────────────

/// One item file whose link fields an operation rewrote (or, under a
/// dry run, would rewrite).
#[derive(Debug, Clone)]
pub struct RewrittenFile {
    pub path: PathBuf,
    pub id: WorkItemId,
    pub field_rewrites: Vec<FieldRewrite>,
}

/// What happened to one link field of one file. `new_value` is `None`
/// when the key left the frontmatter: a `link` field whose only value
/// was dropped. A `links` field that lost its last entry stays as an
/// empty list, the same file `workdown set --remove` leaves.
#[derive(Debug, Clone)]
pub struct FieldRewrite {
    pub field: String,
    pub previous_value: serde_yaml::Value,
    pub new_value: Option<serde_yaml::Value>,
}

/// A mention of an id outside typed link fields.
#[derive(Debug, Clone)]
pub struct TextualMatch {
    /// The id that is mentioned.
    pub id: WorkItemId,
    pub path: PathBuf,
    pub line: usize,
    pub kind: TextualMatchKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
pub enum TextualMatchKind {
    /// Mention in a parsed item's freeform Markdown body.
    ItemBody,
    /// Mention anywhere in a file whose frontmatter failed to parse:
    /// body cannot be told from frontmatter there, so the whole file is
    /// scanned.
    UnparseableItem,
    /// `.workdown/config.yaml`.
    Config,
    /// `schema.yaml` (resolved from `config.schema`).
    Schema,
    /// `views.yaml` (resolved from `config.paths.views`).
    Views,
    /// `resources.yaml` (resolved from `config.paths.resources`).
    Resources,
    /// A template file under `config.paths.templates`.
    Template,
}

// ── Who refers to it ─────────────────────────────────────────────────

/// The schema's `link` and `links` field names, in schema order.
pub(crate) fn link_field_names(schema: &Schema) -> impl Iterator<Item = &String> {
    schema
        .fields
        .iter()
        .filter(|(_, definition)| {
            matches!(definition.field_type(), FieldType::Link | FieldType::Links)
        })
        .map(|(name, _)| name)
}

/// Every item outside `targets` that points at one of them through any
/// link field, once each, sorted by path.
pub(crate) fn referrers<'store>(
    store: &'store Store,
    schema: &Schema,
    targets: &HashSet<WorkItemId>,
) -> Vec<&'store WorkItem> {
    let mut seen: HashSet<&WorkItemId> = HashSet::new();
    let mut found: Vec<&WorkItem> = Vec::new();
    for field_name in link_field_names(schema) {
        for target in targets {
            for item in store.referring_items(target.as_str(), field_name) {
                if !targets.contains(&item.id) && seen.insert(&item.id) {
                    found.push(item);
                }
            }
        }
    }
    found.sort_by(|left, right| left.source_path.cmp(&right.source_path));
    found
}

// ── How a referring file changes ─────────────────────────────────────

/// What an operation does to one link value, asked per target id.
pub(crate) enum TargetChange {
    Keep,
    ReplaceWith(String),
    Remove,
}

/// A file write that has been computed and not yet made.
pub(crate) struct StagedWrite {
    pub path: PathBuf,
    pub id: WorkItemId,
    pub new_content: String,
    pub field_rewrites: Vec<FieldRewrite>,
}

impl StagedWrite {
    pub(crate) fn to_rewritten_file(&self) -> RewrittenFile {
        RewrittenFile {
            path: self.path.clone(),
            id: self.id.clone(),
            field_rewrites: self.field_rewrites.clone(),
        }
    }
}

/// Read the item file at `read_path`, apply `change` to every value of
/// every link field, and stage the result for `output_path`.
///
/// `drop_id_key` removes an explicit `id:` from the frontmatter, for
/// the one file whose new filename carries the id from now on. Every
/// other file keeps the key if it had one.
pub(crate) fn stage_link_rewrite(
    item_id: &WorkItemId,
    read_path: &Path,
    output_path: PathBuf,
    schema: &Schema,
    drop_id_key: bool,
    change: impl Fn(&str) -> TargetChange,
) -> Result<StagedWrite, FrontmatterRewriteError> {
    let file_content =
        std::fs::read_to_string(read_path).map_err(|source| FrontmatterRewriteError::Read {
            path: read_path.to_path_buf(),
            source,
        })?;
    let (mut frontmatter, body) =
        parser::split_frontmatter(&file_content, read_path).map_err(|source| {
            FrontmatterRewriteError::Parse {
                path: read_path.to_path_buf(),
                source,
            }
        })?;

    let user_set_id_in_source = frontmatter.contains_key("id");
    let field_rewrites = rewrite_link_fields(schema, &mut frontmatter, change);

    // Removing the key covers the schema that does not declare `id`,
    // where the writer would otherwise emit it as an unknown extra key.
    if drop_id_key {
        frontmatter.remove("id");
    }

    let preserve_id_key = !drop_id_key && user_set_id_in_source;
    let yaml = build_frontmatter_yaml(&frontmatter, schema, preserve_id_key);
    let new_content = format!("---\n{yaml}---\n{body}");

    Ok(StagedWrite {
        path: output_path,
        id: item_id.clone(),
        new_content,
        field_rewrites,
    })
}

/// Apply `change` to every value of every `link`/`links` field in
/// `frontmatter`. Returns one [`FieldRewrite`] per field that changed.
///
/// Fields of other types are untouched even where they happen to hold
/// an id as text: only typed link fields are references.
fn rewrite_link_fields(
    schema: &Schema,
    frontmatter: &mut HashMap<String, serde_yaml::Value>,
    change: impl Fn(&str) -> TargetChange,
) -> Vec<FieldRewrite> {
    let mut rewrites = Vec::new();

    for (field_name, field_definition) in &schema.fields {
        let Some(previous_value) = frontmatter.get(field_name).cloned() else {
            continue;
        };
        let new_value = match field_definition.field_type() {
            FieldType::Link => {
                let Some(target) = previous_value.as_str() else {
                    continue;
                };
                match change(target) {
                    TargetChange::Keep => continue,
                    TargetChange::ReplaceWith(new_id) => Some(serde_yaml::Value::String(new_id)),
                    TargetChange::Remove => None,
                }
            }
            FieldType::Links => {
                let Some(sequence) = previous_value.as_sequence() else {
                    continue;
                };
                let mut changed = false;
                let mut new_sequence = Vec::with_capacity(sequence.len());
                for element in sequence {
                    match element.as_str().map(&change) {
                        None | Some(TargetChange::Keep) => new_sequence.push(element.clone()),
                        Some(TargetChange::ReplaceWith(new_id)) => {
                            changed = true;
                            new_sequence.push(serde_yaml::Value::String(new_id));
                        }
                        Some(TargetChange::Remove) => changed = true,
                    }
                }
                if !changed {
                    continue;
                }
                Some(serde_yaml::Value::Sequence(new_sequence))
            }
            _ => continue,
        };

        match &new_value {
            Some(value) => frontmatter.insert(field_name.clone(), value.clone()),
            None => frontmatter.remove(field_name),
        };
        rewrites.push(FieldRewrite {
            field: field_name.clone(),
            previous_value,
            new_value,
        });
    }

    rewrites
}

// ── Where the id is only mentioned ───────────────────────────────────

/// The project files a textual scan reads besides the items.
pub(crate) struct ProjectTextFiles {
    config_yaml_path: PathBuf,
    schema_path: PathBuf,
    views_path: PathBuf,
    resources_path: PathBuf,
    templates_directory: PathBuf,
}

impl ProjectTextFiles {
    pub(crate) fn resolve(config: &Config, project_root: &Path) -> Self {
        Self {
            // Convention: `.workdown/config.yaml` is the standard
            // location. A non-default `--config` flag would miss this
            // scan, which is acceptable for a warn-only feature.
            config_yaml_path: project_root.join(".workdown").join("config.yaml"),
            schema_path: project_root.join(&config.schema),
            views_path: project_root.join(&config.paths.views),
            resources_path: project_root.join(&config.paths.resources),
            templates_directory: project_root.join(&config.paths.templates),
        }
    }
}

/// Every mention of `id` outside typed link fields, one per file and
/// line: item bodies (the item's own included), items that failed to
/// parse, the project's YAML files and the templates.
pub(crate) fn scan_textual_matches(
    store: &Store,
    files: &ProjectTextFiles,
    id: &WorkItemId,
) -> Vec<TextualMatch> {
    let mut scan = TextualScan {
        id,
        matches: Vec::new(),
    };

    for item in store.all_items() {
        scan.text(&item.body, &item.source_path, TextualMatchKind::ItemBody);
    }

    // Items that failed to parse: the load diagnostics carry the paths.
    for diagnostic in store.diagnostics() {
        if let Some(path) = path_for_parse_diagnostic(diagnostic) {
            scan.file(&path, TextualMatchKind::UnparseableItem);
        }
    }

    scan.file(&files.config_yaml_path, TextualMatchKind::Config);
    scan.file(&files.schema_path, TextualMatchKind::Schema);
    scan.file(&files.views_path, TextualMatchKind::Views);
    scan.file(&files.resources_path, TextualMatchKind::Resources);

    if let Ok(entries) = std::fs::read_dir(&files.templates_directory) {
        let mut template_paths: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|extension| extension.to_str()) == Some("md"))
            .collect();
        template_paths.sort();
        for path in template_paths {
            scan.file(&path, TextualMatchKind::Template);
        }
    }

    scan.matches
}

struct TextualScan<'id> {
    id: &'id WorkItemId,
    matches: Vec<TextualMatch>,
}

impl TextualScan<'_> {
    /// Read `path` and scan it. Silent on I/O errors: a missing
    /// optional file (a project without templates) is not a failure.
    fn file(&mut self, path: &Path, kind: TextualMatchKind) {
        if let Ok(content) = std::fs::read_to_string(path) {
            self.text(&content, path, kind);
        }
    }

    /// One match per line. A line naming the id twice is still one
    /// entry: the line is enough to find the mention by eye.
    fn text(&mut self, text: &str, path: &Path, kind: TextualMatchKind) {
        for (zero_based_index, line) in text.lines().enumerate() {
            if line_contains_id(line, self.id.as_str()) {
                self.matches.push(TextualMatch {
                    id: self.id.clone(),
                    path: path.to_path_buf(),
                    line: zero_based_index + 1,
                    kind,
                });
            }
        }
    }
}

/// Does `line` contain `id` as a standalone token?
///
/// Standalone means: not preceded or followed by another id-valid
/// character (`[a-z0-9-]`). Plain `\b` is wrong here because hyphens
/// are non-word characters under the standard regex word-boundary
/// definition: `\btask-1\b` would match `task-1` inside
/// `task-1-renamed`.
fn line_contains_id(line: &str, id: &str) -> bool {
    let mut search_start = 0;
    while let Some(position) = line[search_start..].find(id) {
        let match_start = search_start + position;
        let match_end = match_start + id.len();

        let preceding_character = line[..match_start].chars().next_back();
        let following_character = line[match_end..].chars().next();

        if is_id_boundary(preceding_character) && is_id_boundary(following_character) {
            return true;
        }

        // Advance past this position even on a near-miss, so overlapping
        // candidates cannot loop forever.
        search_start = match_start + id.chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// `true` if the character is absent (start or end of line) or not one
/// an id can contain (`[a-z0-9-]`).
fn is_id_boundary(character: Option<char>) -> bool {
    match character {
        None => true,
        Some(character) => {
            !(character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
        }
    }
}

/// The path of the file a per-file parse failure is about.
fn path_for_parse_diagnostic(diagnostic: &Diagnostic) -> Option<PathBuf> {
    use crate::model::diagnostic::{DiagnosticBody, FileDiagnosticKind};
    match &diagnostic.body {
        DiagnosticBody::File(file_diagnostic)
            if matches!(file_diagnostic.kind, FileDiagnosticKind::ReadError { .. }) =>
        {
            Some(file_diagnostic.source_path.clone())
        }
        _ => None,
    }
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_contains_id_boundaries() {
        assert!(line_contains_id("task-1", "task-1"));
        assert!(line_contains_id("see task-1 here", "task-1"));
        assert!(line_contains_id("foo: task-1", "task-1"));
        assert!(line_contains_id("task-1 trailing", "task-1"));

        // Hyphen-adjacent: prefix or suffix of a longer id.
        assert!(!line_contains_id("task-1-renamed", "task-1"));
        assert!(!line_contains_id("pre-task-1", "task-1"));
        assert!(!line_contains_id("task-10", "task-1"));
        // Alphanumeric-adjacent.
        assert!(!line_contains_id("task-1a", "task-1"));
    }
}
