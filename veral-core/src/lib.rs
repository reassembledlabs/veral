//! veral-core: checks data files against a schema, both written in one small indentation-based language.
//! The commands are `veral check`, `veral show`, `veral emit` and `veral lint`, each on `<schema> <data>...`; see `veral-core/README.md`.
mod check;
mod command;
mod data;
mod emit;
mod fault;
mod lexer;
mod lint;
mod message;
pub mod model;
mod report;
mod schema;
mod schema_parser;
mod schema_validate;
mod show;
mod span;
mod suggest;
mod wording;

pub use command::{run, run_in};
