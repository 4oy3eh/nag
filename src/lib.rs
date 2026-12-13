//! Nag turns WoWSims SIML rotation exports into Lua and builds the Nag addon
//! for the WoW Forever client.
//!
//! Stages are described in `docs/PLAN.md`. So far: [`siml`] parses rotation
//! exports, [`explain`] renders them as readable text and [`lua_lint`] keeps
//! secret-capable game API calls inside game-API boundary files.

pub mod explain;
pub mod lua_lint;
pub mod siml;
