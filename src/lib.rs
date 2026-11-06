//! underpin: a claim–evidence ledger for AI agents (CLI · MCP · hooks). Append-only claims, evidence and dependencies.
//! Spec: docs/dev/SPEC-v0.1.md

pub mod check;
pub mod eval;
pub mod expiry;
pub mod graph;
pub mod hook;
pub mod mcp;
pub mod model;
pub mod ops;
pub mod serve;
pub mod setup;
pub mod store;
pub mod time;
pub mod watch;
