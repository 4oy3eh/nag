# Nag — Project Context

A "next action" rotation helper for WoW Forever: the rogue first, every class later. A Rust
tool turns WoWSims SIML rotation exports into Lua, and builds a standalone addon (`dist/Nag`).
Keep class-specific parts (resource model, spell data, duration rules) out of the shared
engine, parser, generator and display.
The full plan and the status of each stage live in `docs/PLAN.md` — read it before
starting a stage. The plan is written in Russian; code, comments and other docs are English.

## Stack
- Rust (crate `nag`: SIML parser, Lua code generator, addon builder, CLI)
- Lua 5.1 addon for the WoW Forever client (interface 16001) in `addon/`
- Tests: `cargo test`; Lua runs inside Rust tests through `mlua` against a mocked WoW API
- `tools/NagProbe/`: an in-game diagnostic addon (fallback for data we cannot get offline)

## Key Commands
```bash
mise install              # Fetch the pinned toolchain (rust, stylua, selene, hk, pkl)
mise run check            # Quality gate: fmt-check, clippy -D warnings, selene, tests
mise run fmt              # cargo fmt + stylua
mise run build            # Build the addon into dist/Nag
hk install --mise         # Install git hooks from hk.pkl
```
mise is installed through WinGet. If a shell does not find it, prepend
the WinGet package folder
(`%LOCALAPPDATA%\Microsoft\WinGet\Packages\jdx.mise_Microsoft.Winget.Source_8wekyb3d8bbwe\mise\bin`)
to `PATH`.

## WoW Forever rules (NEVER violate — see the `wow-forever-api` skill)
- Forever runs the retail 12.1 engine with Midnight addon rules. In combat many values are
  **secret**: energy, aura data, cooldown start/duration, target health. Comparing or doing
  math on a secret value throws. Check `issecretvalue(v)` before ANY comparison, including
  `== nil`.
- Readable in combat: the player's own casts (`UNIT_SPELLCAST_SUCCEEDED`), combo points,
  `C_Spell.GetSpellCooldown(...).isActive`, `C_Spell.IsSpellUsable` (2nd return = not enough
  power), `C_Secrets.*` predicates. The combat log is closed to addons.
- Energy regenerates continuously (not in ticks). The engine estimates it as an interval
  from casts, regen rate and `IsSpellUsable` threshold crossings.
- The global cooldown spell is 29515, not 61304.
- API boundary: game functions that can return secret values are referenced only in Lua
  files marked `-- nag: game-api-boundary`; they guard with `issecretvalue` and hand plain
  values (or `nil`) to the rest of the addon. `nag lint` enforces it.
- Work only with data the game exposes. Never try to defeat or bypass Blizzard's protection.

## Quality gates
- `mise run check` must pass before every commit and every PR.
- Linter rules are never disabled to get green: no `#[allow]` or `-- selene: allow` without a
  reason comment.
- Generated Lua (`dist/`) is never edited by hand — change the generator and rebuild.
- A new WoW global used by addon code goes into `wow.yml`.

## Code Style
- Rust: `rustfmt`, clippy clean, `///` doc comments on every public item (English).
- Lua: `stylua`, `selene` clean, a short comment above every non-trivial function.
- Functions at most 50 lines, meaningful names, comments in English only.

## Git Workflow
- `main` holds finished stages. Each stage of `docs/PLAN.md` = its own branch + **draft** PR.
- Commit after each logical unit; one topic per commit.
- Never commit third-party material (the reference auras listed in `.gitignore`) or game
  `SavedVariables` files: they contain the account name.

## Documentation Requirements
- Every folder with code has a README.md describing its purpose and its parts.
- All changes are logged in `CHANGELOG.md` at the project root, newest first:
  `## YYYY-MM-DD — [area]: what changed and why`.
