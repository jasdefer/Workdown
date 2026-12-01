//! Workdown core — domain library for git-based project management.
//!
//! Work items are structured Markdown files (YAML frontmatter + freeform body).
//! The repo is the single source of truth.

pub mod change_summary;
pub(crate) mod coerce;
pub mod compute_check;
pub mod condition_shape;
pub mod config_check;
mod display_check;
pub mod expression;
pub mod generators;
pub mod git_data;
pub mod item_data;
pub mod model;
pub mod mutation_data;
pub mod operations;
pub mod parser;
pub mod project;
pub mod project_data;
pub mod query;
pub mod resolve;
pub mod resources_check;
pub mod rule_shape;
pub mod rules;
pub mod schema_data;
pub mod schema_definition_data;
pub mod slug;
pub mod store;
pub mod timer_data;
pub mod value_source;
pub mod view_data;
pub mod views_check;
pub mod walker;
pub mod where_check;
pub(crate) mod yaml_tree;
