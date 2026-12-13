# lua_lint

The game-API boundary lint. On WoW Forever many game API values are secret in
combat: comparing them or doing math on them throws in game, and Lua 5.1 tests
cannot catch every misuse (`secret == 5` is silently false). So game functions
that can return secret values may only be used in **boundary files**: Lua files
with the line comment

```lua
-- nag: game-api-boundary
```

before their first line of code (other `--` comments, `--[[ ]]` blocks and blank
lines may come first; the marker inside a block comment does not count). The
rest of the addon goes through those files.

Run it with `nag lint <path>...`. It prints `path:line:col: message` per finding
and exits non-zero on findings or errors (`nag --help` shows the usage).
`mise run lint` runs `nag lint .`; the hk pre-commit hook lints the changed
`*.lua` files with the same skips.

**Paths.** A file given explicitly is always linted. A directory is searched
recursively for `*.lua`, skipping symbolic links (they could loop), hidden
directories (name starting with `.`) and `SKIPPED_DIRECTORIES`: `target`,
`reference`, `tests`, `.git`, `.claude`. `dist/` is linted: generated Lua must
obey the rule too.

| File | Purpose |
|---|---|
| `mod.rs` | `lint_source(label, source)`, `lint_paths(paths)`, `is_boundary_file`, `is_skipped_directory`, `BOUNDARY_MARKER`, `SKIPPED_DIRECTORIES`, `Finding`, `LintError`; the directory walk. |
| `chain.rs` | Static access chains (`C_Spell.GetSpellCooldown`, `_G["UnitPower"]`, `(C_Spell).X`) read from the full_moon syntax tree. |
| `prepass.rs` | First walk: table aliases (`local S = C_Spell or {}`) and existence guards (`if C_Spell then`). |
| `checker.rs` | Second walk: classifies each chain and reports violations. |
| `secret_apis.rs` | `SECRET_API_NAMES`: the secret-capable APIs, derived from Blizzard's generated API docs for Forever (how is in its doc comment), plus legacy names. |

## Rules (outside boundary files)

A "namespace" below is a table that holds at least one listed function
(`C_Spell`, `C_UnitAuras`, ...); `C_Timer` is not one.

| Rule | Example | Message starts with |
|---|---|---|
| Call | `UnitPower("player", 3)`, `C_Spell.GetSpellCooldown(id).isActive`, `(C_Spell).GetSpellCooldown(id)` | `call to` |
| Reference | `local f = UnitPower`, `if C_Spell.GetSpellCooldown then`, `pcall(GetPowerRegen)` | `reference to` |
| Alias use | `local S = C_Spell or {}` then `S.GetSpellCooldown(id)`; also through `(...)` and either operand of `and`/`or` | `call to` / `reference to` ... `through alias` |
| `_G` access | `_G.UnitPower`, `_G["UnitPower"]`, `(_G).UnitPower`, `_G.C_Spell.GetSpellCooldown` | `_G access to` |
| `getfenv` / `setfenv` | `getfenv(0).UnitPower`, `local env = getfenv` | `` `getfenv` is an escape route `` |
| `_G` as a value | `rawget(_G, "UnitPower")`, `_G[key]`, `f(_G)`, `M.api = _G`, `local G = _G`, `{ __index = _G }` | `` `_G` used as a value `` |
| Namespace as a value | `local S = C_Spell`, `{ C_Spell = C_Spell }`, `f(C_UnitAuras)`, `C_Spell[key]`, `C_Spell:Method()`, `_G.C_Spell` | ``namespace `C_Spell` used as a value`` |
| Parse error | any file, boundary files included | `parse error:` |

Allowed: `_G.Name` / `_G["Name"]` for names that are not listed (`_G.SLASH_NAG1 =
"/nag"`), `Namespace.Field` for fields that are not listed (`C_Spell.IsSpellUsable`),
and a namespace used only as a truth test: the condition of `if` / `elseif` /
`while` / `until`, the operand of `not`, or the left operand of `and`
(`if C_Spell and C_Spell.IsSpellUsable then`). Its value cannot flow anywhere there.

Limits: names are matched without regard to scope (a local named like a listed
API or namespace is reported; rename it), aliases hold for the whole file, and
widget methods (`frame:GetCooldownTimes()`) are not tracked.
