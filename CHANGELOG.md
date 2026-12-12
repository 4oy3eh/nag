# Changelog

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
