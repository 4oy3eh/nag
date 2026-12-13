---
name: wow-forever-api
description: Use when writing, reviewing or testing addon Lua for WoW Forever (addon/, tools/NagProbe/, generated rotations). Covers which values are secret in combat, what stays readable, how to guard comparisons, and where to check the API.
---

# WoW Forever API rules

WoW Forever runs the retail 12.1 engine with Midnight's addon rules (interface 16001).
Addon code is "tainted", so values the game marks secret cannot be compared or used in
math there. A violation throws a Lua error in game.

## Secret in combat (do not compare, do not do math)

| API | Field | Flag in the docs |
|---|---|---|
| `UnitPower("player", 3)` | energy | `SecretWhenUnitPowerRestricted` |
| `GetPowerRegen()` | regen rate | `SecretWhenUnitStatsRestricted` |
| `C_Spell.GetSpellCooldown(id)` | `startTime`, `duration`, `modRate` | `SecretWhenCooldownsRestricted` |
| `C_UnitAuras.*` | aura duration, expiration, stacks; whole auras | `SecretWhenUnitAuraRestricted` |
| `UnitHealth("target")` | health | `SecretWhenUnitHealthMaxRestricted` and others |
| Combat log | — | closed to addons |

`GetComboPoints` carries `SecretWhenUnitPowerRestricted` too, but ForeverAuras and
FreeAuras read combo points in combat. Treat it as readable, guard it anyway.

## Readable in combat

- The player's own casts: `UNIT_SPELLCAST_SUCCEEDED` for `player` (spell ID readable).
- `C_Spell.GetSpellCooldown(id).isActive`, `.isEnabled`, `.isOnGCD`.
- `C_Spell.IsSpellUsable(id)` -> `isUsable, insufficientPower` (no secret flag).
- `C_Spell.GetSpellPowerCost(id)` (no secret flag).
- `SPELL_UPDATE_USABLE` fires when usability changes.
- `C_Secrets.ShouldSpellAuraBeSecret(id)`, `C_Secrets.GetSpellAuraSecrecy(id)`,
  `C_Secrets.GetPowerTypeSecrecy(type)`, `C_Secrets.ShouldCooldownsBeSecret()`.
- `UnitCastingInfo` / `UnitChannelInfo` for the player.
- `ADDON_RESTRICTION_STATE_CHANGED (type, state)`: arrives with state 1 (Activating) while
  values are still readable; look again a frame later (`C_Timer.After(0, ...)`).

## Rules for code

1. Call `issecretvalue(v)` before ANY comparison or arithmetic, including `v == nil` and
   `if v then`. A plain `if secret then` can pass and the next `>` throws.
2. A lookup that returns nothing while auras are secret does not mean the aura is missing.
   Ask `C_Secrets.ShouldSpellAuraBeSecret(id)` and keep the last known state.
3. Track what is hidden from the player's own casts (timers, cooldowns) and estimate energy
   from casts, regen and `IsSpellUsable` threshold crossings. Energy regenerates
   continuously, not in ticks.
4. The global cooldown spell is **29515** (not 61304).
5. Forever spells are vanilla ranks: one spell name maps to several IDs. Match all ranks.
6. `UnitBuff` is gone; use `C_UnitAuras`. Classic-only globals may be missing: check before
   calling (`if C_Spell and C_Spell.GetSpellCooldown then`).
7. Never try to defeat or bypass the restrictions. Use only what the game exposes.

## API boundary

Game functions that can return secret values (`UnitPower`, `GetComboPoints`,
`GetPowerRegen`, `UnitHealth`, `C_Spell.GetSpellCooldown`, `C_UnitAuras.*`, legacy
`GetSpellCooldown` / `UnitAura` / `UnitBuff` / `UnitDebuff`, ...) may only be used in
**boundary files**: Lua files with this line comment before their first line of code
(not inside a `--[[ ]]` block)

```lua
-- nag: game-api-boundary
```

Everything else calls the boundary files. Keep them small and guard every value
there with `issecretvalue` before it leaves the file.

- The lint (`src/lua_lint`) reports, outside boundary files, every call, plain
  reference (`local f = UnitPower`), alias use (`local S = C_Spell or {}`, `(C_Spell).X`)
  and `_G` access (`_G.UnitPower`, `_G["UnitPower"]`) of a listed function, plus parse
  errors.
- It also reports the escape routes around the boundary: `getfenv` / `setfenv`; `_G`
  used other than as `_G.Name` or `_G["Name"]` (passed, stored, called, computed key);
  and a namespace that holds a listed function (`C_Spell`, `C_UnitAuras`) used as a
  value instead of `Namespace.Field`. A truth test is fine:
  `if C_Spell and C_Spell.IsSpellUsable then`.
- The list is `SECRET_API_NAMES` in `src/lua_lint/secret_apis.rs`, derived from the
  `SecretReturns` / `SecretWhen*` / `SecretIn*` flags of the generated docs. Readable
  APIs such as `C_Spell.IsSpellUsable` and `C_Spell.GetSpellPowerCost` are not in it.
- Run it: `cargo run -q -- lint <file-or-dir>...` (prints `path:line:col: message`,
  exits non-zero on findings). `mise run lint` (part of `mise run check`) runs
  `nag lint .`; the hk pre-commit hook lints changed `*.lua` files with the same skips.
  Directory walks skip symbolic links, hidden directories, `target`, `reference`,
  `tests`, `.git` and `.claude`; `dist/` is linted. Explicit file paths are always linted.
- `tools/NagProbe/NagProbe.lua` is a boundary file: it reads raw values on purpose.

## Where to check

- Blizzard's generated API docs for Forever: branch `forever` of `Gethe/wow-ui-source`,
  folder `Interface/AddOns/Blizzard_APIDocumentationGenerated`. A sparse clone is quick:
  `git clone --depth 1 --filter=blob:none --sparse -b forever https://github.com/Gethe/wow-ui-source.git`
  then `git sparse-checkout set Interface/AddOns/Blizzard_APIDocumentationGenerated`.
  Grep a function name and read its `Secret*` flags.
- A missing flag does not prove a function is safe or unprotected; look for a Forever addon
  that already calls it.
- When offline data is not enough, extend `tools/NagProbe` and ask the user to run it.

## Testing

The Rust test harness (`tests/lua_harness`) runs addon Lua with a `SECRET` stand-in that
throws on comparison and math. Lua 5.1 calls `__eq` only when both sides are tables or
both are userdata, so `secret == 5` silently returns false in tests but throws in game.
Check every `==` on a value that can be secret by reading the code.
