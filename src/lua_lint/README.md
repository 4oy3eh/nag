# lua_lint

The game-API boundary lint. On WoW Forever many game API values are secret in
combat: comparing them or doing math on them throws in game, and Lua 5.1 tests
cannot catch every misuse (`secret == 5` is silently false). So game functions
that can return secret values may only be used in **boundary files**: Lua files
with the line

```lua
-- nag: game-api-boundary
```

among their leading comment lines (blank lines and `--` lines at the top). The
rest of the addon goes through those files.

Run it with `nag lint <path>...` (files, or directories searched for `*.lua`).
It prints `path:line:col: message` per finding and exits non-zero on findings
or errors. `mise run lint` and the hk pre-commit hook run it.

| File | Purpose |
|---|---|
| `mod.rs` | `lint_source(label, source)`, `lint_paths(paths)`, `is_boundary_file`, `BOUNDARY_MARKER`, `Finding`, `LintError`. |
| `checker.rs` | Walks the full_moon syntax tree; resolves aliases and `_G`; reports each use. |
| `secret_apis.rs` | `SECRET_API_NAMES`: the secret-capable APIs, derived from Blizzard's generated API docs for Forever (how is in its doc comment), plus legacy names. |

## Rules (outside boundary files)

| Rule | Example | Message starts with |
|---|---|---|
| Call | `UnitPower("player", 3)`, `C_Spell.GetSpellCooldown(id).isActive` | `call to` |
| Reference | `local f = UnitPower`, `if C_Spell.GetSpellCooldown then`, `pcall(GetPowerRegen)` | `reference to` |
| Namespace alias | `local Spell = C_Spell` then `Spell.GetSpellCooldown(id)` | `call to` / `reference to` ... `through alias` |
| `_G` access | `_G.UnitPower`, `_G["UnitPower"]`, `_G.C_Spell.GetSpellCooldown`, `local G = _G; G.UnitHealth` | `_G access to` |
| Parse error | any file, boundary files included | `parse error:` |

Limits: names are matched without regard to scope (a local named like a listed
API is reported; rename it), aliases hold for the whole file, computed keys
(`_G[name]`) and widget methods (`frame:GetCooldownTimes()`) are not tracked.
