//! Grammaria: a fast French grammar and spelling checker in Rust.
//!
//! The engine runs LanguageTool's French rule files and dictionaries
//! unchanged (see `engine` for the pipeline, a port of LanguageTool's, and
//! `morfologik` for the dictionary reader), plus this project's own rules.
//! `api` is what a host application uses; see `THIRD_PARTY_LICENSES.md` for
//! the origin of the data and of the ported logic.
//!
//! Only `api` is meant for host applications: the other modules are
//! deprecated since 0.3.0 and become private in 1.0.

// The deprecation is for the crate's users: the engine uses its own modules.
#![allow(deprecated)]

pub mod api;
#[deprecated(
    since = "0.3.0",
    note = "internal to the engine, private from 1.0: use `grammaria::api`"
)]
pub mod engine;
#[deprecated(
    since = "0.3.0",
    note = "internal to the engine, private from 1.0: use `grammaria::api`"
)]
pub mod morfologik;
#[deprecated(
    since = "0.3.0",
    note = "internal to the engine, private from 1.0: use `grammaria::api`"
)]
pub mod notions;
mod occasions;
#[deprecated(
    since = "0.3.0",
    note = "internal to the engine, private from 1.0: use `grammaria::api`"
)]
pub mod re;
#[deprecated(
    since = "0.3.0",
    note = "internal to the engine, private from 1.0: use `grammaria::api`"
)]
pub mod xml;
