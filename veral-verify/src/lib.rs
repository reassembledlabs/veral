//! veral-verify: the verification and test-binding engine of Veral. Reads `spec.json`, the record
//! formats (run record, lock, acceptance event, approval record, `implements` record), the config through `veral emit` and the tree
//! fingerprint. Stage C adds `stubs`, `run`, the Rust adapter (cargo-nextest's `JUnit` file) and the red kinds. The requirements are in `veral-core/specs/toolchain/binder.veral`.
//!
//! Every input that the binder reads is shape-checked, and a refusal ends the command with exit code 2 (R-148).
pub mod accept;
pub mod adapter;
pub mod cli;
pub mod closed;
pub mod config;
pub mod event;
mod evidence;
pub mod fingerprint;
pub mod fsw;
pub mod gate;
mod harness;
pub mod hash;
pub mod json;
pub mod junit;
pub mod links;
pub mod lock;
pub mod record;
pub mod redkind;
pub mod refusal;
pub mod run;
pub mod rust_adapter;
mod scenario_files;
pub mod spec;
pub mod stubs;
pub mod verify;
