//! scage — a tiny, rootless Linux sandbox.
//!
//! The library root exposes the same modules the binary uses, so integration
//! tests can exercise configuration loading and plan construction directly.

pub mod audit;
pub mod check;
pub mod cli;
pub mod config;
pub mod ephemeral;
pub mod error;
pub mod limits;
pub mod sandbox;
