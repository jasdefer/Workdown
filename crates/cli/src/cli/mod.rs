pub mod output;
pub mod schema_args;

use std::path::PathBuf;

use clap::{ArgGroup, Parser, Subcommand};
use tracing_subscriber::EnvFilter;

/// Git-based project management — work items as Markdown files.
#[derive(Debug, Parser)]
#[command(name = "workdown", version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,

    /// Increase logging verbosity (-v info, -vv debug, -vvv trace)
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// Suppress all output except errors
    #[arg(short, long, conflicts_with = "verbose")]
    pub quiet: bool,

    /// Path to project config file
    #[arg(long, default_value = ".workdown/config.yaml", env = "WORKDOWN_CONFIG")]
    pub config: PathBuf,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Initialize a new workdown project in the current directory
    Init {
        /// Project name (defaults to current directory name)
        #[arg(long)]
        name: Option<String>,

        /// Also install the git pre-commit hook that keeps rendered
        /// views in sync (see `workdown install-hooks`)
        #[arg(long)]
        install_hooks: bool,
    },
    /// Validate all work items against the schema
    Validate {
        /// Output format: human-readable or JSON
        #[arg(long, value_enum, default_value_t = ValidateFormat::Human)]
        format: ValidateFormat,

        /// Evaluate `$today` as this date (YYYY-MM-DD) instead of the
        /// current date, so a given commit validates identically on any day
        #[arg(long = "as-of", value_name = "DATE")]
        as_of: Option<chrono::NaiveDate>,
    },
    /// Create a new work item
    ///
    /// Field flags are built dynamically from the project's schema. Run
    /// `workdown add --help` inside a workdown project to see the fields
    /// available in this project.
    #[command(disable_help_flag = true)]
    Add {
        /// Field args (e.g. `--title "Foo" --type epic --tags a --tags b`).
        /// Parsed against the project schema at runtime.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Query and filter work items
    Query {
        /// Filter expression (repeatable, combined with AND).
        /// Examples: status=open, "points>3", "title~login", assignee?
        #[arg(long = "where", value_name = "EXPR")]
        where_clauses: Vec<String>,

        /// Find items containing this text (repeatable, combined with AND).
        /// Looks in the body, the id and every field of type string;
        /// matches a substring, ignoring case.
        #[arg(long = "search", value_name = "TEXT")]
        search: Vec<String>,

        /// Like --search, but with a regular expression (repeatable).
        /// Case-sensitive unless the pattern starts with (?i); ^ and $
        /// match at the start and end of each line.
        #[arg(long = "search-regex", value_name = "PATTERN")]
        search_regex: Vec<String>,

        /// Sort by field (repeatable for multi-sort). Format: field, field:asc or field:desc.
        /// Same grammar as the `sort:` slot of a view in views.yaml.
        #[arg(long = "sort", value_name = "FIELD[:dir]")]
        sort: Vec<String>,

        /// Columns to display (comma-separated). Default: id + required fields.
        #[arg(long = "fields", value_name = "FIELD,...")]
        fields: Option<String>,

        /// Output format
        #[arg(long = "format", value_enum, default_value_t = QueryFormat::Table)]
        format: QueryFormat,

        /// Column delimiter for tsv/csv output. Defaults: tab for tsv, comma for csv.
        /// Must be a single ASCII character. Ignored for table/json.
        #[arg(long = "delimiter", value_name = "CHAR")]
        delimiter: Option<char>,

        /// Omit the header row in tsv/csv output. Ignored for table/json.
        #[arg(long = "no-header")]
        no_header: bool,

        /// Evaluate `$today` as this date (YYYY-MM-DD) instead of the
        /// current date
        #[arg(long = "as-of", value_name = "DATE")]
        as_of: Option<chrono::NaiveDate>,
    },
    /// Render views to Markdown files under `views/`
    Render {
        /// Render only this view id (default: render all views)
        view_id: Option<String>,

        /// Evaluate `$today` as this date (YYYY-MM-DD) instead of the
        /// current date, so a given commit renders identically on any day
        #[arg(long = "as-of", value_name = "DATE")]
        as_of: Option<chrono::NaiveDate>,
    },
    /// List or show work item templates
    Templates {
        #[command(subcommand)]
        action: TemplatesAction,
    },
    /// Mutate a single field on a work item
    ///
    /// In replace mode (bare positional value), the value overwrites
    /// the field. For list/links/multichoice fields, pass comma-separated
    /// values (e.g. `workdown set task-1 tags auth,backend`).
    ///
    /// Collection fields (list, links, multichoice) also support:
    ///   `--append <value>`   add values to the end (comma-separated)
    ///   `--remove <value>`   remove every occurrence of each value
    ///
    /// Numeric (integer/float), duration, and date fields support:
    ///   `--delta <value>`    add a signed amount to the current value
    ///                        (e.g. `--delta 3`, `--delta -1`, `--delta 1w`)
    ///
    /// A duration field with no value counts as `0s`, so a delta creates
    /// it: `--delta 30min` on an item that has never had an effort value
    /// writes `30min`. Numeric and date fields need an existing value —
    /// a date has no zero to count from.
    ///
    /// Boolean fields support:
    ///   `--toggle`           flip the current value
    #[command(group(
        ArgGroup::new("set_mode")
            .required(true)
            .multiple(false)
            .args(["value", "append", "remove", "delta", "toggle"])
    ))]
    Set {
        /// Work item id (filename without `.md`)
        id: String,
        /// Field name as defined in schema.yaml
        field: String,
        /// New value (replace mode)
        value: Option<String>,
        /// Append values to a collection field (comma-separated)
        #[arg(long)]
        append: Option<String>,
        /// Remove values from a collection field (comma-separated)
        #[arg(long)]
        remove: Option<String>,
        /// Add a signed amount to a numeric / duration / date field
        ///
        /// Examples: `--delta 3`, `--delta -1`, `--delta 1w`, `--delta -3d`.
        /// A duration field with no value counts as `0s` and is created by
        /// the delta; numeric and date fields need an existing value.
        // `allow_hyphen_values` lets clap accept the leading `-` as part of
        // the value rather than treating it as a flag. A plain comment, not
        // a doc one — clap prints those, and this is for maintainers.
        #[arg(long, allow_hyphen_values = true)]
        delta: Option<String>,
        /// Flip the current value of a boolean field
        #[arg(long)]
        toggle: bool,
    },
    /// Clear a single field on a work item
    ///
    /// Idempotent: clearing an already-absent field is a silent no-op.
    /// Typo'd field names still error.
    Unset {
        /// Work item id (filename without `.md`)
        id: String,
        /// Field name as defined in schema.yaml
        field: String,
    },
    /// Move a work item to a different value of the board field
    ///
    /// Shortcut for `workdown set <id> <board_field> <value>`. The board
    /// field name is read from `defaults.board_field` in
    /// `.workdown/config.yaml` (typically `status`).
    Move {
        /// Work item id (filename without `.md`)
        id: String,
        /// New value for the board field
        value: String,
    },
    /// Replace the freeform Markdown body of a work item
    ///
    /// Pass an empty string to clear the body. For interactive editing,
    /// open the `.md` file in your editor — this command exists for
    /// non-interactive callers (the web UI, scripts).
    ///
    /// Frontmatter bytes are preserved verbatim. The body is normalised
    /// to end with exactly one trailing newline (or none if empty).
    Body {
        /// Work item id (filename without `.md`)
        id: String,
        /// New body content (use `""` to clear)
        body: String,
    },
    /// Run the workdown web UI on a local port
    ///
    /// Default port is 3141. Override via `--port <N>` or by setting
    /// `serve.port` in `.workdown/config.yaml`. On port conflict (no
    /// explicit `--port`), scans up to 10 ports forward before giving
    /// up. Pass `--open` to launch the URL in your browser.
    Serve {
        /// Port to bind (overrides `serve.port` in config and hard-fails on conflict).
        #[arg(long, short = 'p')]
        port: Option<u16>,
        /// Open the URL in the default browser after the server is ready.
        #[arg(long)]
        open: bool,
        /// Evaluate `$today` as this date (YYYY-MM-DD) for every request,
        /// for the lifetime of the server — a time machine for previewing
        /// how views will look on a future date. Without it, each request
        /// evaluates at its own current date.
        #[arg(long = "as-of", value_name = "DATE")]
        as_of: Option<chrono::NaiveDate>,
    },
    /// Install a git pre-commit hook that keeps rendered views in sync
    ///
    /// The default hook re-renders and stages the views, so they land
    /// in the same commit as the work items that changed them. With
    /// `--check` the hook instead fails the commit when views were
    /// stale, leaving review and staging to you. Either way the hook
    /// does nothing when the staged changes touch neither the work
    /// items nor the workdown configuration.
    ///
    /// Refuses to overwrite a pre-commit hook it did not install;
    /// re-running is safe and switches modes in place.
    ///
    /// Known limitation: the hook renders from the working tree, not
    /// the index, so a partially staged work item (`git add -p`)
    /// yields views that also reflect its unstaged hunks.
    InstallHooks {
        /// Fail the commit on stale views instead of staging the
        /// re-rendered files automatically
        #[arg(long)]
        check: bool,
    },
    /// Print the commit message the web app's "Commit & push" button
    /// would generate for the uncommitted workdown changes.
    ///
    /// Describes the working tree against HEAD, limited to the paths
    /// config.yaml names (work items, templates, resources, views,
    /// schema) plus config.yaml itself — item titles instead of
    /// filenames, field names and values worded from the schema. Other
    /// uncommitted files in the repository are counted in a note on
    /// stderr and never described. Prints "No changes" on a clean tree.
    Changes {
        /// Also list the files the message covers, one per line,
        /// before the message
        #[arg(long)]
        files: bool,
    },
    /// Change a work item's id — moves the file and rewrites every
    /// incoming link/links reference.
    ///
    /// Drops the explicit `id:` key from the renamed item's frontmatter
    /// (the new filename carries the id). Textual mentions of the old
    /// id outside link fields (in bodies, configs, templates) are
    /// reported but never rewritten.
    ///
    /// To undo: `workdown rename <new-id> <old-id>`.
    Rename {
        /// Current work item id
        old_id: String,
        /// Desired new id (kebab-case, lowercase alphanumeric with hyphens)
        new_id: String,
        /// Print the plan without writing to disk
        #[arg(long)]
        dry_run: bool,
    },

    /// Delete a work item and remove the references to it
    ///
    /// Removes the item's file. Every `link`/`links` value in other
    /// items that points at it is removed too, unless
    /// `--keep-references` leaves them as broken links for validation
    /// to report. Textual mentions of the id outside link fields (in
    /// bodies, configs, templates) are reported but never rewritten.
    ///
    /// `--cascade <field>` also deletes the items that point at this
    /// one through that link field, and everything below them:
    /// `--cascade parent` deletes an item with all its descendants.
    ///
    /// There is no confirmation and no undo besides your version
    /// control. Use `--dry-run` to see the plan first.
    Delete {
        /// Id of the work item to delete
        id: String,
        /// Leave references to the deleted items in place
        #[arg(long)]
        keep_references: bool,
        /// Also delete the items pointing at a deleted one through this
        /// link field (repeatable)
        #[arg(long, value_name = "FIELD")]
        cascade: Vec<String>,
        /// Print the plan without writing to disk
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum TemplatesAction {
    /// List available templates
    List {
        /// Output format
        #[arg(long, value_enum, default_value_t = QueryFormat::Table)]
        format: QueryFormat,
    },
    /// Print a template's raw contents
    Show {
        /// Template name (without .md)
        name: String,
    },
}

/// Output format for the `validate` command.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum ValidateFormat {
    /// Styled, human-readable output (default).
    Human,
    /// Machine-readable JSON output.
    Json,
}

/// Output format for the `query` command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum QueryFormat {
    /// Styled table output (default).
    Table,
    /// Machine-readable JSON output.
    Json,
    /// Tab-separated values (Excel clipboard-friendly).
    Tsv,
    /// Comma-separated values (RFC 4180).
    Csv,
}

/// Bundle of the flags that say which items `workdown query` returns and
/// how: `--where`, `--search`, `--search-regex`, `--sort` and `--fields`,
/// still as the text the user typed.
///
/// Four of the five are lists of strings. Naming them here keeps two of
/// them from being swapped at the `run_query` call, which positional
/// arguments of the same type would allow without a compile error.
#[derive(Debug, Clone, Copy)]
pub struct QuerySelection<'a> {
    pub where_clauses: &'a [String],
    pub search_texts: &'a [String],
    pub search_patterns: &'a [String],
    pub sort_arguments: &'a [String],
    pub fields_argument: Option<&'a str>,
}

/// Bundle of output-rendering options for `workdown query`.
///
/// Grouping `format`, `delimiter`, and `no_header` keeps the `run_query`
/// call signature short and makes it easy to add future output knobs
/// without another positional argument.
#[derive(Debug, Clone, Copy)]
pub struct QueryOutput {
    pub format: QueryFormat,
    pub delimiter: Option<char>,
    pub no_header: bool,
}

/// Initialize the tracing subscriber for CLI logging.
///
/// Verbosity mapping:
/// - Default (no flags): WARN only
/// - `-v`: INFO
/// - `-vv`: DEBUG
/// - `-vvv`: TRACE (includes module paths)
/// - `-q`: ERROR only
///
/// The `WORKDOWN_LOG` environment variable overrides these defaults
/// (e.g. `WORKDOWN_LOG=debug workdown validate`).
pub fn init_logging(verbosity: u8, quiet: bool) {
    use tracing::level_filters::LevelFilter;

    let default_level = if quiet {
        LevelFilter::ERROR
    } else {
        match verbosity {
            0 => LevelFilter::WARN,
            1 => LevelFilter::INFO,
            2 => LevelFilter::DEBUG,
            _ => LevelFilter::TRACE,
        }
    };

    let env_filter = EnvFilter::builder()
        .with_default_directive(default_level.into())
        .with_env_var("WORKDOWN_LOG")
        .from_env_lossy();

    tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_target(verbosity >= 3)
        .without_time()
        .init();
}
