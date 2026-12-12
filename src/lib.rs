//! Nag turns WoWSims SIML rotation exports into Lua and builds the Nag addon
//! for the WoW Forever client.
//!
//! Stages are described in `docs/PLAN.md`. So far: [`siml`] parses rotation
//! exports and [`explain`] renders them as readable text.

pub mod explain;
pub mod siml;
