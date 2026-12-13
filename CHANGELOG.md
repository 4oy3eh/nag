# Changelog

## 2026-12-13 — lua: test bench and game-API boundary lint (stage 2 of docs/PLAN.md)
- `src/lua_lint/` + `nag lint <path>...`: secret-capable game APIs may be referenced only in
  Lua files marked `-- nag: game-api-boundary`. This replaces the planned comparison linter:
  Lua 5.1 cannot catch `secret == 5` at run time, so the lint keeps secret values from
  reaching ordinary code in the first place. It follows aliases (also through parentheses and
  `and`/`or`) and reports escape routes: `getfenv`/`setfenv`, `_G` or a secret-capable
  namespace used as a value. `mise run lint` runs it on the whole repo (skipping `tests`,
  `target`, `reference` and hidden folders), the hk hooks on the same files.
- `tests/lua_harness/`: the Lua test bench. `Bench` (Rust, mlua, Lua 5.1) over a mocked
  WoW Forever API (`wow_mock.lua`): secret values that throw on compare and arithmetic,
  continuous energy regen, spell usability crossings, cooldowns and GCD 29515, auras,
  events, frames, timers, the combat restriction state. Unconfirmed game behaviour is
  configurable: the cast power event order and a latency for `SPELL_UPDATE_USABLE`.
- `tests/lua_bench.rs`: self-tests of the bench, plus a proof that an addon comparing energy
  without a guard throws in combat while a guarded one runs through a fight.
- `docs/PLAN.md` and the `wow-forever-api` skill describe the API boundary.

## 2026-12-13 — siml: parser and `nag explain` (stage 1 of docs/PLAN.md)
- `src/siml/`: parser for WoWSims SIML exports into a semantic syntax tree; every game-state
  read is a typed `Query`, unknown constructs are errors with the SIML line number.
- Validation: every `$variable` and `group "..."` reference must exist, no duplicate variables.
- `src/explain.rs` + `nag explain <file>`: the rotation in plain words (options, variables,
  prepull, priority, groups).
- Tests: unit tests per module, `tests/siml_rogue.rs` on the real rogue export; mutations of
  operator binding and line tracking were run to confirm the tests catch them.
- `siml-format` skill: operator binding stated exactly; plan table gets a status column.

## 2026-12-13 — repo: MIT license, scope widened to every class
- `LICENSE` (MIT), `license` in `Cargo.toml`, README section.
- Plan and project context: the rogue first, every class later; class-specific parts stay
  out of the shared engine (new stage 9 in `docs/PLAN.md`).
- `.gitattributes` keeps LF line endings in the working tree.

## 2026-12-13 — harness: stage 0 of docs/PLAN.md
- Pinned toolchain in `mise.toml` (Rust 1.100.1, stylua 2.6.0, selene 0.33.0, hk 2.16.0,
  pkl 0.33.1) with `fmt`, `lint`, `test`, `build` and `check` tasks; git hooks in `hk.pkl`.
- `selene.toml` + `wow.yml` (Lua 5.1 plus the WoW globals in use), `stylua.toml`.
- Empty `nag` crate (edition 2024) so the gate runs end to end.
- `.claude/`: project context, post-edit hook (rustfmt, stylua, selene, doc reminders),
  `/handoff` command, skills `wow-forever-api` and `siml-format`.
- Moved the SIML export to `rotations/rogue/subtlety_death_mark.siml`; third-party reference
  auras moved to `reference/` and kept out of git.

## 2026-12-13 — docs: development plan
- `docs/PLAN.md`: architecture, energy estimation with continuous regen, own-cast state
  tracking, stages, risks.

## 2026-12-12 — tools/NagProbe: in-game diagnostic addon
- Dumps build, locale, spellbook, talents, main-hand weapon, and which combat values are
  secret; records cast errors and spell casts. GCD spell set to Forever's 29515.
