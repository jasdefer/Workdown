//! Diagnostic types: the core model for all validation findings.
//!
//! Every source of findings (store loading, cycle detection, rule engine,
//! views check) produces [`Diagnostic`] values. The validate command
//! collects them into a single list for rendering as human-readable or
//! JSON output.
//!
//! Diagnostics are scope-typed at the structural level (see ADR-007).
//! Each [`Diagnostic`] carries a [`DiagnosticBody`] tagged by scope —
//! one of `File`, `Item`, `Files`, `Collection`, or `Config` — and each
//! body variant wraps a struct holding the source data invariant for
//! that scope plus an inner kind enum with variant-specific data.
//!
//! Adding a new diagnostic is a two-step structural decision: pick a
//! scope category (which wrapper), then add a variant to that wrapper's
//! inner kind enum.
//!
//! How the resulting message is *worded* is not a decision per variant:
//! [`super::message`] holds the house style and the helpers every
//! `Display` arm here builds its lists and chains from.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::message::{chain, one_of, quoted_list};
use super::schema::{FieldType, Severity};
use super::views::ViewType;
use super::WorkItemId;

// ── Top-level types ──────────────────────────────────────────────────

/// A single validation finding.
///
/// Carries severity, a pre-rendered human-readable `message`, and a
/// scope-tagged [`DiagnosticBody`]. JSON serializes flat:
/// `{ severity, message, scope, ...source-data, type, ...variant-fields }`.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Diagnostic {
    /// Whether this finding is a blocking error or an informational warning.
    pub severity: Severity,
    /// Pre-rendered, human-readable line for this finding — the single
    /// source of phrasing shared by the CLI (`validate`) and the web
    /// banner, so neither re-derives messages from the structured fields.
    /// Rendered once at construction (see `render_message`).
    pub message: String,
    /// Body of the diagnostic, tagged by scope category.
    #[serde(flatten)]
    pub body: DiagnosticBody,
}

/// Body of a diagnostic, tagged by scope category.
///
/// Each variant wraps a struct with the source data invariant for that
/// scope plus an inner kind enum holding the variant-specific data.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum DiagnosticBody {
    /// A diagnostic about a single file (typically I/O or parse failure).
    File(FileDiagnostic),
    /// A diagnostic about a single work item.
    Item(ItemDiagnostic),
    /// A diagnostic that intrinsically concerns multiple files.
    Files(FilesDiagnostic),
    /// A diagnostic about the collection as a whole, with no specific file.
    Collection(CollectionDiagnostic),
    /// A diagnostic about a config file (today: `views.yaml`).
    Config(ConfigDiagnostic),
}

// ── File scope ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct FileDiagnostic {
    pub source_path: PathBuf,
    #[serde(flatten)]
    pub kind: FileDiagnosticKind,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FileDiagnosticKind {
    /// A work item or config file could not be read or parsed at all.
    ReadError { detail: String },
}

// ── Item scope ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct ItemDiagnostic {
    pub source_path: PathBuf,
    pub item_id: WorkItemId,
    #[serde(flatten)]
    pub kind: ItemDiagnosticKind,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ItemDiagnosticKind {
    /// A field value doesn't match the schema's type or constraints.
    InvalidFieldValue {
        field: String,
        detail: FieldValueError,
    },

    /// A required field is missing from the frontmatter.
    MissingRequired { field: String },

    /// A field in the frontmatter is not defined in the schema.
    UnknownField { field: String },

    /// A link/links field references an ID that doesn't exist.
    BrokenLink {
        field: String,
        target_id: WorkItemId,
    },

    /// A `resource:`-backed field holds a value that is not an `id` in
    /// the referenced section of `resources.yaml`. One diagnostic per
    /// unknown value, so a `list` field naming three strangers reports
    /// all three — the same granularity as [`Self::BrokenLink`], the
    /// structurally identical check.
    ///
    /// Warning, not error: unlike a broken link, which leaves tree and
    /// graph traversal with nowhere to go, an unrecognized resource
    /// value still renders, groups and filters. `resources.yaml` is
    /// people data that lags reality, and a new hire assigned before
    /// anyone edits the file must not fail `workdown validate` in CI.
    UnknownResourceRef {
        field: String,
        section: String,
        value: String,
    },

    /// A schema rule was violated by this item.
    RuleViolation { rule: String, detail: String },

    /// An aggregate-configured field is set manually on this item and
    /// also on an ancestor in its rollup chain.
    AggregateChainConflict {
        field: String,
        conflicting_ancestor_id: WorkItemId,
    },

    /// An aggregate-configured field with `error_on_missing: true` has
    /// no value at this leaf (manual or inherited from an ancestor).
    AggregateMissingValue { field: String },

    /// A computed field could not be evaluated on this item because
    /// inputs are missing. Emitted when the field's compute config sets
    /// `error_on_missing: true`, and when the field is `required` and
    /// the item ended up without a value — error severity either way.
    ComputeMissingInputs {
        field: String,
        missing_inputs: Vec<String>,
    },

    /// A computed field's evaluation failed on this item's actual
    /// values (division by zero, overflow, non-finite result).
    ComputeFailed { field: String, detail: String },

    /// A required conditional field stayed unset: no `when:` branch
    /// matched and no default is declared. `missing_inputs` lists the
    /// condition inputs absent on this item — the reason branches could
    /// not be answered — when that is (part of) the cause.
    WhenUnmatched {
        field: String,
        missing_inputs: Vec<String>,
    },

    /// A `when:` branch condition failed on this item's actual values
    /// (arithmetic inside the comparison overflowed, …). The branch is
    /// skipped; evaluation falls through to the next one.
    WhenConditionFailed {
        field: String,
        branch_number: usize,
        detail: String,
    },

    /// A pull field could not be evaluated on this item because linked
    /// items lack the source field — all-or-nothing, so one incomplete
    /// linked item means no value. `missing_inputs` names them as
    /// `target_id.field`. Emitted when the pull config sets
    /// `error_on_missing: true`, and when the field is `required` and
    /// the item ended up without a value.
    PullMissingInputs {
        field: String,
        missing_inputs: Vec<String>,
    },

    /// Derived (item, field) units depend on each other in a loop that
    /// no single link field explains — e.g. two pull fields over two
    /// different link graphs that are only jointly cyclic. `chain`
    /// lists the units as `item.field`, first one repeated at the end.
    /// Only unanchored loops are reported: a hand-written value on any
    /// unit settles it and breaks the loop. (A loop within one link
    /// field is the cycle detector's finding, not this one.)
    DeriveCycle { chain: Vec<String> },
}

// ── Files scope ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct FilesDiagnostic {
    pub paths: Vec<PathBuf>,
    #[serde(flatten)]
    pub kind: FilesDiagnosticKind,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FilesDiagnosticKind {
    /// Two or more files resolved to the same ID.
    DuplicateId { id: WorkItemId },
}

// ── Collection scope ─────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct CollectionDiagnostic {
    #[serde(flatten)]
    pub kind: CollectionDiagnosticKind,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CollectionDiagnosticKind {
    /// A circular reference chain was detected in a non-cyclic link field.
    Cycle {
        field: String,
        chain: Vec<WorkItemId>,
    },

    /// A collection-wide count constraint was violated.
    CountViolation {
        rule: String,
        count: usize,
        max: Option<u32>,
        min: Option<u32>,
    },
}

// ── Config scope ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct ConfigDiagnostic {
    pub source_path: PathBuf,
    #[serde(flatten)]
    pub kind: ConfigDiagnosticKind,
}

/// Where in `views.yaml` a field-reference finding sits: which view,
/// which metric row when the slot lives inside `metrics[i]`, and which
/// slot within that.
///
/// Every finding about a field reference in a view carries one of these
/// instead of a bare `view_id` plus slot name, so a check written once
/// serves both a view-level slot and the same slot inside a metric row.
/// Adding a further nesting level (a per-series or per-column config,
/// say) means another field here, not a parallel family of variants.
///
/// Flattened into its variant, so the wire shape stays `view_id` and
/// `slot` at the top level, with `metric_index` present only for a
/// finding inside a metric row.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct ViewLocation {
    pub view_id: String,
    /// The metric row this slot belongs to. `None` for a view-level slot.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub metric_index: Option<usize>,
    /// Slot name as written in `views.yaml` (`field`, `value`, `where`,
    /// a display role, …).
    pub slot: &'static str,
}

impl ViewLocation {
    /// A slot on the view itself.
    pub fn view(view_id: &str, slot: &'static str) -> Self {
        Self {
            view_id: view_id.to_owned(),
            metric_index: None,
            slot,
        }
    }

    /// The same slot inside a metric view's row.
    pub fn metric_row(view_id: &str, metric_index: usize, slot: &'static str) -> Self {
        Self {
            view_id: view_id.to_owned(),
            metric_index: Some(metric_index),
            slot,
        }
    }
}

/// Renders the message prefix every located finding shares:
/// `view 'burndown', slot 'metrics[3].value'`. The slot path is dotted
/// so it reads as a path into the YAML.
impl std::fmt::Display for ViewLocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.metric_index {
            Some(index) => write!(
                f,
                "view '{}', slot 'metrics[{}].{}'",
                self.view_id, index, self.slot
            ),
            None => write!(f, "view '{}', slot '{}'", self.view_id, self.slot),
        }
    }
}

/// Cross-file failures against a config file — `views.yaml` for the
/// `View*` variants, `config.yaml` for the `Config*` variants.
///
/// The `View*` variants carry a `view_id` and pin the finding to one
/// view, leaving the rest working; the `Config*` variants are
/// project-wide and carry none — a bad default degrades every view to
/// its fallback instead of blanking anything (see `view_id_of` below).
///
/// A pinned `View*` variant does not by itself mean the view is
/// unrenderable — severity decides that. Errors describe a view that
/// cannot produce output and callers skip it; warnings (today, only
/// `ViewWhereUnknownValue`) describe a view that renders fine but
/// probably isn't what its author meant, and must not suppress it.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConfigDiagnosticKind {
    /// Two or more view entries share the same `id`.
    ViewDuplicateId { view_id: String },

    /// A view is missing a required slot for its type (e.g. `board` without `field`).
    ViewMissingSlot {
        view_id: String,
        view_type: ViewType,
        slot: &'static str,
    },

    /// A view still uses a pre-display-role top-level slot (`title:` or
    /// `columns:`); `replacement` names the display role that took over.
    ViewLegacyDisplaySlot {
        view_id: String,
        slot: &'static str,
        replacement: &'static str,
    },

    /// A view's `section:` is present but blank (empty or only spaces).
    ViewBlankSection { view_id: String },

    /// A view references a field name that isn't defined in `schema.yaml`.
    ViewUnknownField {
        #[serde(flatten)]
        location: ViewLocation,
        field_name: String,
    },

    /// A structural view slot references the virtual `id`. The id is
    /// unique per item, so structural extraction (board columns, chart
    /// grouping, axes, date windows) degenerates — every item stands
    /// alone and the view carries no information. Rejected as a
    /// misconfiguration, not an impossibility: the id *is* projected
    /// into the field map at load. Text display roles resolve `id`
    /// specially and keep accepting it.
    ViewVirtualIdNotAllowed {
        #[serde(flatten)]
        location: ViewLocation,
    },

    /// A view references a field whose schema type is incompatible with the slot.
    ViewFieldTypeMismatch {
        #[serde(flatten)]
        location: ViewLocation,
        field_name: String,
        actual_type: FieldType,
        /// Human-readable list of allowed types, e.g. `"choice, multichoice, or string"`.
        expected: String,
    },

    /// A `where:` expression string failed to parse.
    ViewWhereParseError {
        #[serde(flatten)]
        location: ViewLocation,
        raw: String,
        detail: String,
    },

    /// A `sort:` key is not in the `field[:asc|:desc]` grammar — an
    /// empty key, a bare direction, or a direction other than `asc` and
    /// `desc`. A key naming a field the schema lacks is a
    /// [`Self::ViewUnknownField`] at slot `sort` instead.
    ViewSortParseError {
        #[serde(flatten)]
        location: ViewLocation,
        raw: String,
        detail: String,
    },

    /// A `where:` clause parses and names a real field, but compares it
    /// against an operand that could never match — a value outside the
    /// field's option set, or one that cannot be read as its type. The
    /// view still renders, so this is the one `View*` variant carrying
    /// [`Severity::Warning`]; see [`crate::where_check`].
    ViewWhereUnknownValue {
        #[serde(flatten)]
        location: ViewLocation,
        raw: String,
        field_name: String,
        /// The rendered explanation from
        /// [`crate::where_check::ValueViolation::detail`].
        detail: String,
    },

    /// A heatmap view has a `bucket` set but neither `x` nor `y` resolves
    /// to a `date` field.
    ViewBucketWithoutDateAxis { view_id: String },

    /// An aggregate slot combines `aggregate: count` with a `value`
    /// field, which is meaningless — count takes no value field. Applies
    /// wherever an aggregate lives: a bar chart, a heatmap, or one row
    /// of a metric view.
    ViewCountAggregateWithValue {
        #[serde(flatten)]
        location: ViewLocation,
    },

    /// An aggregate view's `value` slot points at a field whose type is
    /// incompatible with the chosen aggregate.
    ViewAggregateTypeMismatch {
        #[serde(flatten)]
        location: ViewLocation,
        aggregate: super::views::Aggregate,
        actual_type: FieldType,
    },

    /// A view slot that requires a non-cyclic link/links field
    /// (`group_by`, `after`, `root_link`, `depth_link`) points at a field
    /// whose `allow_cycles` isn't explicitly `false`.
    ViewSlotCyclic {
        #[serde(flatten)]
        location: ViewLocation,
        field_name: String,
    },

    /// A view slot that requires a link/links field references an inverse
    /// relation name instead.
    ViewSlotInverseNotAllowed {
        #[serde(flatten)]
        location: ViewLocation,
        field_name: String,
    },

    /// A gantt view sets neither `end` nor `duration`.
    ViewGanttEndOrDurationRequired { view_id: String },

    /// A gantt view sets both `end` and `duration`.
    ViewGanttEndAndDurationConflict { view_id: String },

    /// A gantt view sets `after` without `duration`.
    ViewGanttAfterRequiresDuration { view_id: String },

    /// A gantt view sets both `after` and `end`.
    ViewGanttAfterWithEndConflict { view_id: String },

    /// A slot in `config.yaml` names a field that isn't defined in
    /// `schema.yaml` — a `defaults.display` role (where the virtual
    /// `id` also resolves) or one of the field-role keys.
    ///
    /// Unlike the `View*` variants this carries no `view_id` — the
    /// config is project-wide, not tied to one view — so it never
    /// marks a single view unrenderable; every view keeps rendering on
    /// its fallback while this surfaces the dead reference.
    ConfigUnknownField {
        slot: &'static str,
        field_name: String,
    },

    /// A slot in `config.yaml` names a field whose schema type is
    /// incompatible with the role: the `defaults.display.color` role
    /// (the text roles are existence-only, since any value renders as
    /// text), or a field-role key whose field cannot play that role.
    ConfigFieldTypeMismatch {
        slot: &'static str,
        field_name: String,
        actual_type: FieldType,
        /// Human-readable expected type, e.g. `"color"`.
        expected: String,
    },

    /// A field-role key in `config.yaml` names the virtual `id`. The
    /// id is unique per item, so it can be no project's board column,
    /// hierarchy link or effort measure — and it is rejected by name,
    /// before the schema is consulted, exactly as the structural view
    /// slots reject it ([`Self::ViewVirtualIdNotAllowed`]), so the
    /// verdict does not depend on whether a project happens to declare
    /// `id` in its schema.
    ///
    /// Not produced for the display roles: their text slots accept
    /// `id` legitimately, and `display.color` reports it as a type
    /// mismatch because a string can never feed a tint.
    ConfigVirtualIdNotAllowed { slot: &'static str },

    /// A `compute:` expression in `schema.yaml` failed type checking:
    /// an unknown field or constant reference, a reference to a type
    /// without arithmetic, or an operator applied outside the algebra.
    /// `detail` is the rendered type-check error, column included;
    /// `column` is that one-based column as data, for an editor that
    /// marks the spot, `None` when the error has no position.
    ComputeInvalidExpression {
        field: String,
        expression: String,
        detail: String,
        column: Option<usize>,
    },

    /// A `compute:` expression type-checks, but its result type doesn't
    /// fit the field's declared type.
    ComputeResultTypeMismatch {
        field: String,
        expression: String,
        result_type: String,
        declared_type: String,
    },

    /// Derived fields (`compute:` expressions and `when:` conditions)
    /// reference each other in a loop. `chain` lists the fields in
    /// order, first one repeated at the end.
    ComputeCycle { chain: Vec<String> },

    /// A `pull:` config in `schema.yaml` doesn't resolve: `over` isn't
    /// an acyclic link field, `field` is unknown, or the function
    /// doesn't fit the source and declared types. `detail` carries the
    /// specific finding. Disables the field, like a failing compute
    /// expression.
    PullInvalidConfig { field: String, detail: String },

    /// A field's `resource:` names a section that `resources.yaml` does
    /// not declare. A typo, so error severity — and the per-item check
    /// for that field switches off, since every value would otherwise
    /// report the same missing section against the wrong file.
    ResourceSectionUnknown { field: String, section: String },

    /// A field's `resource:` names a section that exists but has no
    /// entries (or `resources.yaml` is absent entirely). Warning, not
    /// error: the list simply isn't filled in yet. The per-item check
    /// for that field stays off until it is — one finding here beats
    /// the same finding repeated on every item.
    ResourceSectionEmpty { field: String, section: String },

    /// A resource-backed field's literal `default:` is not an entry in
    /// its section, so every item `workdown add` creates would carry an
    /// unknown value. The `choice` counterpart is a parse-time schema
    /// error; this one needs `resources.yaml` loaded, so it lands here.
    ResourceDefaultUnknown {
        field: String,
        section: String,
        value: String,
    },

    /// A resource-backed field's `default:` is a generator. `$uuid`,
    /// `$filename` and `$filename_pretty` are type-compatible with
    /// `string` and so pass the parser, but none of them can ever
    /// produce an entry of a resource section.
    ResourceDefaultGenerator {
        field: String,
        section: String,
        generator: String,
    },

    /// A `when:` branch condition in `schema.yaml` failed type checking
    /// — an unknown reference, an undefined comparison, or a result
    /// that isn't boolean. `detail` carries the specific finding.
    WhenInvalidCondition {
        field: String,
        branch_number: usize,
        condition: String,
        detail: String,
    },
}

// ── Field value errors ───────────────────────────────────────────────

/// Which side of a declared range a value fell off.
///
/// A parameter rather than a variant per side: the two cases differ by
/// one word of message and nothing else, and naming the side lets the
/// message say which limit was broken instead of restating both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
pub enum RangeBound {
    /// The value was below the field's declared `min`.
    Minimum,
    /// The value was above the field's declared `max`.
    Maximum,
}

impl RangeBound {
    /// How a message names this side.
    fn describe(self) -> &'static str {
        match self {
            Self::Minimum => "below the minimum",
            Self::Maximum => "above the maximum",
        }
    }
}

/// Specific reason a field value is invalid.
///
/// Produced by the coercion layer when converting raw YAML values to
/// typed [`FieldValue`](super::FieldValue)s.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FieldValueError {
    /// Expected one type, got another.
    TypeMismatch { expected: FieldType, got: String },

    /// Value is not in the allowed list (choice field).
    InvalidChoice { value: String, allowed: Vec<String> },

    /// One or more values are not in the allowed list (multichoice field).
    InvalidMultichoice {
        values: Vec<String>,
        allowed: Vec<String>,
    },

    /// Numeric value is outside the allowed range. `bound` names the
    /// side it fell off and `limit` the declared value it broke.
    OutOfRange {
        value: f64,
        bound: RangeBound,
        limit: f64,
    },

    /// Duration value is outside the allowed range. Same shape as
    /// [`Self::OutOfRange`], with value and limit already formatted as
    /// duration strings.
    OutOfRangeDuration {
        value: String,
        bound: RangeBound,
        limit: String,
    },

    /// Duration string failed to parse.
    InvalidDuration { value: String, reason: String },

    /// Color value is neither valid hex nor a palette name. `allowed`
    /// lists the palette names so the diagnostic teaches the palette.
    InvalidColor { value: String, allowed: Vec<String> },

    /// Date string is not valid YYYY-MM-DD.
    InvalidDate { value: String },

    /// String doesn't match the required regex pattern.
    PatternMismatch { value: String, pattern: String },
}

// ── Constructors ─────────────────────────────────────────────────────

impl Diagnostic {
    /// Assemble a diagnostic from severity and body, rendering the
    /// human-readable `message` once. Every public constructor routes
    /// through here so `message` is always populated.
    fn new(severity: Severity, body: DiagnosticBody) -> Self {
        let message = render_message(&body);
        Self {
            severity,
            message,
            body,
        }
    }

    /// Construct a file-scope diagnostic.
    pub fn file(severity: Severity, source_path: PathBuf, kind: FileDiagnosticKind) -> Self {
        Self::new(
            severity,
            DiagnosticBody::File(FileDiagnostic { source_path, kind }),
        )
    }

    /// Construct an item-scope diagnostic.
    pub fn item(
        severity: Severity,
        source_path: PathBuf,
        item_id: WorkItemId,
        kind: ItemDiagnosticKind,
    ) -> Self {
        Self::new(
            severity,
            DiagnosticBody::Item(ItemDiagnostic {
                source_path,
                item_id,
                kind,
            }),
        )
    }

    /// Construct a multi-file-scope diagnostic.
    pub fn files(severity: Severity, paths: Vec<PathBuf>, kind: FilesDiagnosticKind) -> Self {
        Self::new(
            severity,
            DiagnosticBody::Files(FilesDiagnostic { paths, kind }),
        )
    }

    /// Construct a collection-wide diagnostic with no specific source.
    pub fn collection(severity: Severity, kind: CollectionDiagnosticKind) -> Self {
        Self::new(
            severity,
            DiagnosticBody::Collection(CollectionDiagnostic { kind }),
        )
    }

    /// Construct a config-file-scope diagnostic.
    pub fn config(severity: Severity, source_path: PathBuf, kind: ConfigDiagnosticKind) -> Self {
        Self::new(
            severity,
            DiagnosticBody::Config(ConfigDiagnostic { source_path, kind }),
        )
    }
}

// ── Accessors ────────────────────────────────────────────────────────

impl Diagnostic {
    /// The source file this diagnostic belongs to, if any.
    ///
    /// Returns `None` for `Files` (multiple paths — read them from
    /// `body` directly) and `Collection` (no file) scopes.
    pub fn source_path(&self) -> Option<&Path> {
        match &self.body {
            DiagnosticBody::File(d) => Some(&d.source_path),
            DiagnosticBody::Item(d) => Some(&d.source_path),
            DiagnosticBody::Config(d) => Some(&d.source_path),
            DiagnosticBody::Files(_) | DiagnosticBody::Collection(_) => None,
        }
    }

    /// The view this diagnostic concerns, if any.
    ///
    /// Returns `Some(_)` for every `Config` diagnostic today; future
    /// non-view config families (e.g. schema-level) will return `None`.
    pub fn view_id(&self) -> Option<&str> {
        if let DiagnosticBody::Config(d) = &self.body {
            view_id_of(&d.kind)
        } else {
            None
        }
    }

    /// The `config.yaml` slot this diagnostic is about — one of the
    /// config-defaults findings that name a slot such as
    /// `defaults.board_field` or `defaults.display.color`. `None` for
    /// every other diagnostic, view findings included: those carry a
    /// slot relative to their view and are addressed by [`Self::view_id`].
    pub fn config_slot(&self) -> Option<&'static str> {
        let DiagnosticBody::Config(config) = &self.body else {
            return None;
        };
        match &config.kind {
            ConfigDiagnosticKind::ConfigUnknownField { slot, .. }
            | ConfigDiagnosticKind::ConfigFieldTypeMismatch { slot, .. }
            | ConfigDiagnosticKind::ConfigVirtualIdNotAllowed { slot } => Some(slot),
            _ => None,
        }
    }
}

/// The single place in the codebase where every view-variant is enumerated.
fn view_id_of(kind: &ConfigDiagnosticKind) -> Option<&str> {
    match kind {
        ConfigDiagnosticKind::ViewUnknownField { location, .. }
        | ConfigDiagnosticKind::ViewVirtualIdNotAllowed { location }
        | ConfigDiagnosticKind::ViewFieldTypeMismatch { location, .. }
        | ConfigDiagnosticKind::ViewWhereParseError { location, .. }
        | ConfigDiagnosticKind::ViewSortParseError { location, .. }
        | ConfigDiagnosticKind::ViewWhereUnknownValue { location, .. }
        | ConfigDiagnosticKind::ViewCountAggregateWithValue { location }
        | ConfigDiagnosticKind::ViewAggregateTypeMismatch { location, .. }
        | ConfigDiagnosticKind::ViewSlotCyclic { location, .. }
        | ConfigDiagnosticKind::ViewSlotInverseNotAllowed { location, .. } => {
            Some(&location.view_id)
        }

        ConfigDiagnosticKind::ViewDuplicateId { view_id }
        | ConfigDiagnosticKind::ViewMissingSlot { view_id, .. }
        | ConfigDiagnosticKind::ViewLegacyDisplaySlot { view_id, .. }
        | ConfigDiagnosticKind::ViewBlankSection { view_id }
        | ConfigDiagnosticKind::ViewBucketWithoutDateAxis { view_id }
        | ConfigDiagnosticKind::ViewGanttEndOrDurationRequired { view_id }
        | ConfigDiagnosticKind::ViewGanttEndAndDurationConflict { view_id }
        | ConfigDiagnosticKind::ViewGanttAfterRequiresDuration { view_id }
        | ConfigDiagnosticKind::ViewGanttAfterWithEndConflict { view_id } => Some(view_id),

        // Config-defaults and schema-compute diagnostics are
        // project-wide, not pinned to a view. Returning `None` keeps
        // them out of the server's per-view "this view is unrenderable"
        // tier — every view still renders on its fallback.
        ConfigDiagnosticKind::ConfigUnknownField { .. }
        | ConfigDiagnosticKind::ConfigFieldTypeMismatch { .. }
        | ConfigDiagnosticKind::ConfigVirtualIdNotAllowed { .. }
        | ConfigDiagnosticKind::ComputeInvalidExpression { .. }
        | ConfigDiagnosticKind::ComputeResultTypeMismatch { .. }
        | ConfigDiagnosticKind::ComputeCycle { .. }
        | ConfigDiagnosticKind::PullInvalidConfig { .. }
        | ConfigDiagnosticKind::ResourceSectionUnknown { .. }
        | ConfigDiagnosticKind::ResourceSectionEmpty { .. }
        | ConfigDiagnosticKind::ResourceDefaultUnknown { .. }
        | ConfigDiagnosticKind::ResourceDefaultGenerator { .. }
        | ConfigDiagnosticKind::WhenInvalidCondition { .. } => None,
    }
}

// ── Display & message rendering ──────────────────────────────────────
//
// Layered: each inner kind enum renders its own variant data only
// (compact form). Two body-level renderings sit on top:
//
// - `render_full` — self-contained: prefixes `Item` with `item 'X', `
//   and `File`/`Files` with their path(s). This is the `Display` form,
//   used where a diagnostic stands alone (e.g. `workdown render`).
// - `render_message` — the compact line stored on every `Diagnostic`,
//   shared by the CLI's grouped `validate` output and the web banner.
//   `Item` scope drops the `item 'X', ` prefix because the surrounding
//   UI (file header / banner group label) already shows the id; every
//   other scope is identical to `render_full`.

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&render_full(&self.body))
    }
}

/// Self-contained rendering of a body, including item-id / file-path
/// context. Backs `Display` and the non-`Item` arms of [`render_message`].
fn render_full(body: &DiagnosticBody) -> String {
    match body {
        DiagnosticBody::File(d) => format!("{}: {}", d.source_path.display(), d.kind),
        DiagnosticBody::Item(d) => format!("item '{}', {}", d.item_id, d.kind),
        DiagnosticBody::Files(d) => format!("{}: {}", d.kind, format_paths(&d.paths)),
        DiagnosticBody::Collection(d) => d.kind.to_string(),
        DiagnosticBody::Config(d) => d.kind.to_string(),
    }
}

/// The compact line stored as [`Diagnostic::message`]: `Item` scope shows
/// its inner kind only; every other scope uses [`render_full`].
fn render_message(body: &DiagnosticBody) -> String {
    match body {
        DiagnosticBody::Item(d) => d.kind.to_string(),
        other => render_full(other),
    }
}

fn format_paths(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

impl std::fmt::Display for FileDiagnosticKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileDiagnosticKind::ReadError { detail } => write!(f, "{detail}"),
        }
    }
}

impl std::fmt::Display for ItemDiagnosticKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ItemDiagnosticKind::InvalidFieldValue { field, detail } => {
                write!(f, "field '{field}': {detail}")
            }
            ItemDiagnosticKind::MissingRequired { field } => {
                write!(f, "required field '{field}' is missing")
            }
            ItemDiagnosticKind::UnknownField { field } => {
                write!(f, "unknown field '{field}'")
            }
            ItemDiagnosticKind::BrokenLink { field, target_id } => {
                write!(f, "field '{field}': broken link to '{target_id}'")
            }
            ItemDiagnosticKind::UnknownResourceRef {
                field,
                section,
                value,
            } => {
                write!(
                    f,
                    "field '{field}': '{value}' is not an entry in resource '{section}'"
                )
            }
            ItemDiagnosticKind::RuleViolation { rule, detail } => {
                write!(f, "rule '{rule}': {detail}")
            }
            ItemDiagnosticKind::AggregateChainConflict {
                field,
                conflicting_ancestor_id,
            } => {
                write!(
                    f,
                    "field '{field}': aggregate conflict — ancestor '{conflicting_ancestor_id}' also sets this field manually"
                )
            }
            ItemDiagnosticKind::AggregateMissingValue { field } => {
                write!(
                    f,
                    "aggregate field '{field}' is missing (no value here or in any ancestor)"
                )
            }
            ItemDiagnosticKind::ComputeMissingInputs {
                field,
                missing_inputs,
            } => {
                write!(
                    f,
                    "computed field '{field}' could not be evaluated: missing {}",
                    quoted_list(missing_inputs)
                )
            }
            ItemDiagnosticKind::ComputeFailed { field, detail } => {
                write!(f, "computed field '{field}' failed to evaluate: {detail}")
            }
            ItemDiagnosticKind::WhenUnmatched {
                field,
                missing_inputs,
            } => {
                write!(
                    f,
                    "required conditional field '{field}': no 'when:' branch matched and no default is declared"
                )?;
                if !missing_inputs.is_empty() {
                    write!(
                        f,
                        " (absent condition inputs: {})",
                        quoted_list(missing_inputs)
                    )?;
                }
                Ok(())
            }
            ItemDiagnosticKind::WhenConditionFailed {
                field,
                branch_number,
                detail,
            } => {
                write!(
                    f,
                    "conditional field '{field}': branch {branch_number} condition failed and was skipped: {detail}"
                )
            }
            ItemDiagnosticKind::PullMissingInputs {
                field,
                missing_inputs,
            } => {
                write!(
                    f,
                    "pull field '{field}' could not be evaluated: missing {}",
                    quoted_list(missing_inputs)
                )
            }
            ItemDiagnosticKind::DeriveCycle { chain: chain_ids } => {
                write!(
                    f,
                    "derived values form a cross-item cycle: {}",
                    chain(chain_ids)
                )
            }
        }
    }
}

impl std::fmt::Display for FilesDiagnosticKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FilesDiagnosticKind::DuplicateId { id } => write!(f, "duplicate ID '{id}'"),
        }
    }
}

impl std::fmt::Display for CollectionDiagnosticKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CollectionDiagnosticKind::Cycle {
                field,
                chain: chain_ids,
            } => {
                write!(f, "cycle in '{field}': {}", chain(chain_ids))
            }
            CollectionDiagnosticKind::CountViolation {
                rule,
                count,
                max,
                min,
            } => {
                write!(f, "rule '{rule}': {count} matching items")?;
                if let Some(max) = max {
                    write!(f, " (max {max})")?;
                }
                if let Some(min) = min {
                    write!(f, " (min {min})")?;
                }
                Ok(())
            }
        }
    }
}

impl std::fmt::Display for ConfigDiagnosticKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigDiagnosticKind::ViewDuplicateId { view_id } => {
                write!(f, "view '{view_id}' is declared more than once")
            }
            ConfigDiagnosticKind::ViewMissingSlot {
                view_id,
                view_type,
                slot,
            } => {
                write!(
                    f,
                    "view '{view_id}' (type {view_type}): missing required slot '{slot}'"
                )
            }
            ConfigDiagnosticKind::ViewLegacyDisplaySlot {
                view_id,
                slot,
                replacement,
            } => {
                write!(
                    f,
                    "view '{view_id}': the top-level '{slot}:' slot moved into the display block — use '{replacement}:' instead"
                )
            }
            ConfigDiagnosticKind::ViewBlankSection { view_id } => {
                write!(
                    f,
                    "view '{view_id}': 'section:' is blank — name the section, or remove the slot to list the view on its own"
                )
            }
            ConfigDiagnosticKind::ViewUnknownField {
                location,
                field_name,
            } => {
                write!(f, "{location}: unknown field '{field_name}'")
            }
            ConfigDiagnosticKind::ViewVirtualIdNotAllowed { location } => write!(
                f,
                "{location}: the virtual 'id' cannot drive this slot (grouping or plotting by a unique key is meaningless) — use a schema field"
            ),
            ConfigDiagnosticKind::ViewFieldTypeMismatch {
                location,
                field_name,
                actual_type,
                expected,
            } => write!(
                f,
                "{location}: field '{field_name}' has type {actual_type}, expected {expected}"
            ),
            ConfigDiagnosticKind::ViewWhereParseError {
                location,
                raw,
                detail,
            } => {
                write!(f, "{location}, clause '{raw}': {detail}")
            }
            ConfigDiagnosticKind::ViewSortParseError {
                location,
                raw,
                detail,
            } => {
                write!(f, "{location}, key '{raw}': {detail}")
            }
            ConfigDiagnosticKind::ViewWhereUnknownValue {
                location,
                raw,
                field_name,
                detail,
            } => write!(
                f,
                "{location}, clause '{raw}': field '{field_name}' — {detail}"
            ),
            ConfigDiagnosticKind::ViewBucketWithoutDateAxis { view_id } => {
                write!(
                    f,
                    "view '{view_id}': bucket set but neither x nor y is a date field"
                )
            }
            ConfigDiagnosticKind::ViewCountAggregateWithValue { location } => {
                write!(f, "{location}: aggregate 'count' takes no 'value' slot")
            }
            ConfigDiagnosticKind::ViewAggregateTypeMismatch {
                location,
                aggregate,
                actual_type,
            } => write!(
                f,
                "{location}: aggregate '{aggregate}' not allowed on {actual_type} field"
            ),
            ConfigDiagnosticKind::ViewSlotCyclic {
                location,
                field_name,
            } => write!(
                f,
                "{location}: field '{field_name}' must set 'allow_cycles: false'"
            ),
            ConfigDiagnosticKind::ViewSlotInverseNotAllowed {
                location,
                field_name,
            } => write!(
                f,
                "{location}: inverse relation '{field_name}' cannot be used (point at the original link field instead)"
            ),
            ConfigDiagnosticKind::ViewGanttEndOrDurationRequired { view_id } => {
                write!(
                    f,
                    "view '{view_id}': gantt requires exactly one of 'end' or 'duration'"
                )
            }
            ConfigDiagnosticKind::ViewGanttEndAndDurationConflict { view_id } => {
                write!(
                    f,
                    "view '{view_id}': gantt has both 'end' and 'duration' set; pick one"
                )
            }
            ConfigDiagnosticKind::ViewGanttAfterRequiresDuration { view_id } => write!(
                f,
                "view '{view_id}': gantt 'after' requires 'duration' (predecessor mode computes end as start + duration)"
            ),
            ConfigDiagnosticKind::ViewGanttAfterWithEndConflict { view_id } => write!(
                f,
                "view '{view_id}': gantt 'after' is incompatible with 'end' (use 'duration' instead)"
            ),
            ConfigDiagnosticKind::ConfigUnknownField { slot, field_name } => {
                write!(f, "config default '{slot}': unknown field '{field_name}'")
            }
            ConfigDiagnosticKind::ConfigFieldTypeMismatch {
                slot,
                field_name,
                actual_type,
                expected,
            } => write!(
                f,
                "config default '{slot}': field '{field_name}' has type {actual_type}, expected {expected}"
            ),
            ConfigDiagnosticKind::ConfigVirtualIdNotAllowed { slot } => write!(
                f,
                "config default '{slot}': the virtual 'id' cannot fill this role (it is unique per item) — name a schema field"
            ),
            ConfigDiagnosticKind::ComputeInvalidExpression {
                field,
                expression,
                detail,
                ..
            } => write!(
                f,
                "field '{field}', compute expression '{expression}': {detail}"
            ),
            ConfigDiagnosticKind::ComputeResultTypeMismatch {
                field,
                expression,
                result_type,
                declared_type,
            } => write!(
                f,
                "field '{field}', compute expression '{expression}': result type is {result_type}, but the field is declared {declared_type}"
            ),
            ConfigDiagnosticKind::ComputeCycle { chain: chain_ids } => {
                write!(
                    f,
                    "derived fields form a reference cycle: {}",
                    chain(chain_ids)
                )
            }
            ConfigDiagnosticKind::PullInvalidConfig { field, detail } => {
                write!(f, "field '{field}', pull config: {detail}")
            }
            ConfigDiagnosticKind::ResourceSectionUnknown { field, section } => write!(
                f,
                "field '{field}' references resource '{section}', which is not declared in resources.yaml"
            ),
            ConfigDiagnosticKind::ResourceSectionEmpty { field, section } => write!(
                f,
                "field '{field}' references resource '{section}', which has no entries — its values are not validated"
            ),
            ConfigDiagnosticKind::ResourceDefaultUnknown {
                field,
                section,
                value,
            } => write!(
                f,
                "field '{field}': default '{value}' is not an entry in resource '{section}'"
            ),
            ConfigDiagnosticKind::ResourceDefaultGenerator {
                field,
                section,
                generator,
            } => write!(
                f,
                "field '{field}': generator default '{generator}' can never produce an entry in resource '{section}'"
            ),
            ConfigDiagnosticKind::WhenInvalidCondition {
                field,
                branch_number,
                condition,
                detail,
            } => write!(
                f,
                "field '{field}', 'when' branch {branch_number}, condition '{condition}': {detail}"
            ),
        }
    }
}

impl std::fmt::Display for FieldValueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TypeMismatch { expected, got } => {
                write!(f, "expected {expected}, got {got}")
            }
            Self::InvalidChoice { value, allowed } => {
                write!(f, "'{value}' is not {}", one_of(allowed))
            }
            Self::InvalidMultichoice { values, allowed } => {
                write!(
                    f,
                    "invalid values {} — expected {}",
                    quoted_list(values),
                    one_of(allowed)
                )
            }
            Self::OutOfRange {
                value,
                bound,
                limit,
            } => {
                write!(f, "{value} is {} of {limit}", bound.describe())
            }
            Self::OutOfRangeDuration {
                value,
                bound,
                limit,
            } => {
                write!(f, "duration '{value}' is {} of {limit}", bound.describe())
            }
            Self::InvalidDuration { value, reason } => {
                write!(f, "'{value}' is not a valid duration: {reason}")
            }
            Self::InvalidDate { value } => {
                write!(f, "'{value}' is not a valid date (expected YYYY-MM-DD)")
            }
            Self::InvalidColor { value, allowed } => {
                write!(
                    f,
                    "'{value}' is not a valid color (expected #rgb / #rrggbb or {})",
                    one_of(allowed)
                )
            }
            Self::PatternMismatch { value, pattern } => {
                write!(f, "'{value}' does not match pattern '{pattern}'")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Render a config diagnostic kind against a throwaway view slot.
    fn view_slot() -> ViewLocation {
        ViewLocation {
            view_id: "board".to_owned(),
            metric_index: None,
            slot: "group_by",
        }
    }

    fn ids(ids: &[&str]) -> Vec<WorkItemId> {
        ids.iter()
            .map(|id| WorkItemId::from((*id).to_owned()))
            .collect()
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn an_invalid_choice_lists_the_values_in_the_order_they_were_declared() {
        let error = FieldValueError::InvalidChoice {
            value: "blocked".to_owned(),
            allowed: strings(&["open", "in_progress", "done"]),
        };
        assert_eq!(
            error.to_string(),
            "'blocked' is not one of: open, in_progress, done"
        );
    }

    #[test]
    fn invalid_multichoice_quotes_what_was_given_and_lists_what_was_allowed() {
        let error = FieldValueError::InvalidMultichoice {
            values: strings(&["urgent", "sideways"]),
            allowed: strings(&["backend", "frontend"]),
        };
        assert_eq!(
            error.to_string(),
            "invalid values 'urgent', 'sideways' — expected one of: backend, frontend"
        );
    }

    #[test]
    fn an_out_of_range_number_names_only_the_limit_it_broke() {
        let above = FieldValueError::OutOfRange {
            value: 11.0,
            bound: RangeBound::Maximum,
            limit: 10.0,
        };
        assert_eq!(above.to_string(), "11 is above the maximum of 10");

        let below = FieldValueError::OutOfRange {
            value: 0.0,
            bound: RangeBound::Minimum,
            limit: 1.0,
        };
        assert_eq!(below.to_string(), "0 is below the minimum of 1");
    }

    #[test]
    fn an_out_of_range_duration_reads_the_same_way() {
        let error = FieldValueError::OutOfRangeDuration {
            value: "3d".to_owned(),
            bound: RangeBound::Maximum,
            limit: "2d".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "duration '3d' is above the maximum of 2d"
        );
    }

    #[test]
    fn an_invalid_color_keeps_the_palette_in_spectrum_order() {
        let error = FieldValueError::InvalidColor {
            value: "teal".to_owned(),
            allowed: strings(&["red", "orange", "yellow", "green"]),
        };
        assert_eq!(
            error.to_string(),
            "'teal' is not a valid color (expected #rgb / #rrggbb or one of: red, orange, yellow, green)"
        );
    }

    #[test]
    fn no_field_value_message_prints_rust_syntax() {
        // The mistake this guards is easier to reintroduce than to spot
        // in review: `{allowed:?}` on a `Vec` renders `["open", "done"]`
        // and `{min:?}` on an `Option` renders `Some(1.0)`. Neither is
        // anything a reader wrote or can act on.
        let rendered = [
            FieldValueError::InvalidChoice {
                value: "blocked".to_owned(),
                allowed: strings(&["open", "done"]),
            },
            FieldValueError::InvalidMultichoice {
                values: strings(&["urgent"]),
                allowed: strings(&["backend"]),
            },
            FieldValueError::OutOfRange {
                value: 11.0,
                bound: RangeBound::Maximum,
                limit: 10.0,
            },
            FieldValueError::OutOfRangeDuration {
                value: "3d".to_owned(),
                bound: RangeBound::Minimum,
                limit: "1h".to_owned(),
            },
            FieldValueError::InvalidColor {
                value: "teal".to_owned(),
                allowed: strings(&["red"]),
            },
        ];

        for error in rendered {
            let message = error.to_string();
            for leak in ['[', ']', '"'] {
                assert!(!message.contains(leak), "debug syntax in: {message}");
            }
            assert!(!message.contains("Some("), "debug syntax in: {message}");
            assert!(!message.contains("None"), "debug syntax in: {message}");
        }
    }

    #[test]
    fn a_cyclic_view_slot_quotes_the_config_key_rather_than_fencing_it() {
        let kind = ConfigDiagnosticKind::ViewSlotCyclic {
            location: view_slot(),
            field_name: "parent".to_owned(),
        };
        let message = kind.to_string();
        assert!(
            message.ends_with("field 'parent' must set 'allow_cycles: false'"),
            "{message}"
        );
        assert!(!message.contains('`'), "backtick in: {message}");
    }

    #[test]
    fn every_kind_of_cycle_chain_uses_the_same_arrow() {
        let item_cycle = CollectionDiagnosticKind::Cycle {
            field: "parent".to_owned(),
            chain: ids(&["a", "b", "a"]),
        };
        let derive_cycle = ItemDiagnosticKind::DeriveCycle {
            chain: strings(&["a.total", "b.total", "a.total"]),
        };
        let compute_cycle = ConfigDiagnosticKind::ComputeCycle {
            chain: strings(&["cost", "days", "cost"]),
        };

        for message in [
            item_cycle.to_string(),
            derive_cycle.to_string(),
            compute_cycle.to_string(),
        ] {
            assert!(message.contains(" → "), "wrong arrow in: {message}");
            assert!(!message.contains("->"), "wrong arrow in: {message}");
        }
    }
}
