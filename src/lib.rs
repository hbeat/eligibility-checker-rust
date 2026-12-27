//! Graduate Role Eligibility Checker.
//!
//! Design rule: the LLM extracts facts, deterministic code decides the
//! verdict. Rust earns its keep here — `WorkRights` and `Verdict` are enums,
//! so the rule layer must handle every case exhaustively or it won't compile.

pub mod extraction;
pub mod json;
pub mod rules;
pub mod schema;
pub mod web;

pub use rules::assess;
pub use schema::{Assessment, Extraction, Profile, Verdict, WorkRights};
