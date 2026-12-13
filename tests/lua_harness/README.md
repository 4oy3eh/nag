# tests/lua_harness

The Lua test bench. Addon Lua 5.1 runs inside `mlua` against a mocked WoW Forever API with
secret values, a simulated clock and a small world model (energy, combo points, target,
spells, cooldowns, auras). A test crate uses it with `mod lua_harness;`.

| File | Purpose |
|---|---|
| `mod.rs` | Rust side: `Bench`, the spell/aura/target definitions, `BenchError`. |
| `wow_mock.lua` | The mocked game API and the world model, in Lua 5.1. Run once per `Bench`: it installs the API into the globals and returns a private `control` table that only the bench calls. |

## Rust API

All operations return `BenchResult<T>` (`Result<T, BenchError>`). `BenchError` carries the
Lua message with its traceback and prints it as is, so a test that returns
`BenchResult<()>` shows the Lua stack when it fails.

| Item | What it does |
|---|---|
| `Bench::new()` | A fresh Lua state: out of combat, `GetTime() == 100`, 100/100 energy at 10 per second, no combo points, no target, no spells. `io`, `package`, `require`, `dofile`, `loadfile`, `module`, `debug` are removed; `os` keeps `time`, `date`, `clock`. |
| `load_addon(folder)` | Reads `<folder>/<folder>.toc`, runs the listed `.lua` files in order (each gets `...` = addon name, shared private table), then fires `ADDON_LOADED`, `PLAYER_LOGIN`, `PLAYER_ENTERING_WORLD(true, false)`. Other file types in the `.toc` are an error. |
| `load_chunk(addon, chunk_name, source)` | Runs one chunk as a file of `addon`. `chunk_name` (e.g. `Nag/Core.lua`) shows in errors. |
| `addon_table(addon)` | The addon's private table, to inspect its state. |
| `exec(code)` / `eval::<T>(code)` | Run statements / evaluate an expression in the global environment. |
| `lua()` | The raw `mlua::Lua`, for anything else. |
| `advance(seconds)` | Moves the clock (see "Time" below). |
| `set_frame_step(seconds)` | Time between frame ticks, default 1/30 s. |
| `enter_combat()` / `leave_combat()` | The combat sequence (see "Combat" below). |
| `set_usable_event_latency(seconds)` | Delays `SPELL_UPDATE_USABLE` after regeneration crosses a spell cost (default 0). |
| `set_secrecy(enabled)` | Off: every API returns plain values in combat (restriction events still fire). For proof tests. |
| `set_power_event_order(PowerEventOrder)` | Whether a cast's energy `UNIT_POWER_FREQUENT` comes `BeforeCast` (default) or `AfterCast` its `UNIT_SPELLCAST_SUCCEEDED`. |
| `define_spell(&SpellDef)` | A spell the player knows: id, name, energy cost, cooldown, GCD, combo points added, consumes combo points, needs a target, known, and an optional `AuraDef` (unit, duration, seconds per consumed combo point, secret in combat). The aura has the spell's ID and name. |
| `cast(id)` / `cast_with(id, CastOutcome)` | Casts a spell (see "Casts" below). `Missed` spends energy but changes no combo point and applies no aura. Errors when the cast is impossible (GCD, cooldown, not usable). |
| `fire(event, args)` | Fires any known event with a payload tuple, e.g. `("UI_ERROR_MESSAGE", (51, "..."))`. |
| `printed()` | Lines the Lua code printed. |
| `set_energy`, `set_max_energy`, `set_energy_regen`, `set_combo_points`, `set_target(Option<&Target>)`, `apply_aura(Unit, id, duration)` | Change the world; they fire the matching events. |
| `now()`, `energy()`, `combo_points()`, `aura_remaining(Unit, id)` | The true world state, to compare with what the addon estimates. |

## Time

`advance` jumps from one world event to the next in time order:

- energy regenerates continuously (clamped to the maximum);
- when energy reaches a defined spell's cost, usability is re-checked and
  `SPELL_UPDATE_USABLE` fires at that exact time, or `set_usable_event_latency` seconds later
  (`IsSpellUsable` changes at the crossing either way; changes from casts, cooldowns and the
  target fire at once);
- auras expire (`UNIT_AURA` with `removedAuraInstanceIDs`), cooldowns end
  (`SPELL_UPDATE_COOLDOWN` with the spell ID, then `SPELL_UPDATE_USABLE`), the GCD ends
  (`SPELL_UPDATE_COOLDOWN` without payload);
- every frame step a frame tick runs: a pending restriction becomes active,
  `UNIT_POWER_FREQUENT("player", "ENERGY")` fires if the whole energy changed, due
  `C_Timer` callbacks run (by due time, then creation order), then `OnUpdate(elapsed)` on
  shown frames in creation order.

Timers run only on frame ticks, so `C_Timer.After(0, f)` runs on the next frame.

## Combat

- `enter_combat()`: `PLAYER_REGEN_DISABLED` (lockdown still off), lockdown on,
  `ADDON_RESTRICTION_STATE_CHANGED(0 = Combat, 1 = Activating)` with values still readable,
  then the next frame tick makes the restriction Active and values secret. It returns after
  that frame. No event fires for the Active state.
- `leave_combat()`: values readable, `ADDON_RESTRICTION_STATE_CHANGED(0, 0 = Inactive)`,
  lockdown off, `PLAYER_REGEN_ENABLED`.

Enum numbers come from Blizzard's generated docs (`AddOnRestrictionType`,
`AddOnRestrictionState`, `SecrecyLevel`).

## Casts

`cast` checks the GCD, the spell's cooldown and `IsSpellUsable`, spends energy, starts the
cooldown and the 1 s GCD (spell 29515), then fires in this order:
`UNIT_POWER_FREQUENT(player, ENERGY)` (if it costs energy),
`UNIT_SPELLCAST_SUCCEEDED(player, castGUID, spellID)` (with
`set_power_event_order(PowerEventOrder::AfterCast)` these two swap), then for a hit
`UNIT_POWER_FREQUENT(player, COMBO_POINTS)` (if they changed) and `UNIT_AURA`, then
`SPELL_UPDATE_COOLDOWN(spellID)` and `SPELL_UPDATE_USABLE` (if usability changed). A finisher
consumes all combo points; its aura lasts `duration + duration_per_combo_point * points`.
This order is the bench's; the game's exact order is not confirmed, so addon code should not
depend on it: run cast scenarios under both power event orders. Casting does not start combat.

## Secret values

A secret is a `newproxy` userdata; the real value stays in a weak table inside the mock.
The bench's `type` reports the stored value's type, as in game, so `type(s) == "number"` is
true for secret energy.

| Operation | Result |
|---|---|
| `<`, `<=`, `>`, `>=` | throws. Secret vs secret: "attempt to compare a secret value". Secret vs a number: Lua's own "attempt to compare number with userdata" (Lua 5.1 runs no metamethod for mixed types). |
| `+ - * / % ^`, unary `-` | throws "attempt to perform arithmetic on a secret value" |
| `#`, `s.x`, `s.x = v`, `s()` | throws (length, index, call) |
| `math.floor(s)`, `format("%d", s)` | throws (Lua's "number expected") |
| `tostring(s)`, `s .. "x"`, `print(s)`, `format("%s", s)` | work, the display text is `<secret>` (`format` and `string.format` are wrapped; in game the result is probably a secret string) |
| `type(s)` | the underlying type: `"number"`, `"string"` or `"boolean"` |
| `if s then` | works, a secret is truthy |
| `issecretvalue(s)` | `true` |
| `s == s2` (both secret) | throws |
| **`s == 5`, `s == nil`** | **silently `false`** — the known gap, see below |

**The `==` gap.** Lua 5.1 calls `__eq` only when both operands are userdata (or both
tables), so `secret == 5` cannot throw in the bench while it throws in game. The project's
API-boundary lint (`nag lint`, see `docs/PLAN.md` section 6) covers it: only files marked
`-- nag: game-api-boundary` may call secret-capable functions, and those are reviewed for
`==`.

Secret under the combat restriction (unless `set_secrecy(false)`):
`UnitPower("player", 3)` and `UnitPower("player")`, `UnitPowerMax("player", 3)`, both returns
of `GetPowerRegen()`, `UnitHealth(unit)`, `UnitHealthMax(unit)`, `C_Spell.GetSpellCooldown(id)` fields `startTime`, `duration`, `modRate`,
every field of aura data from `C_UnitAuras.GetAuraDataByIndex`, and aura instance IDs in
`UNIT_AURA` payloads. `GetPlayerAuraBySpellID` and `GetAuraDataBySpellName` return `nil` while
the aura is secret. An `AuraDef` with `secret: false` stays readable.

Plain in combat: combo points (`GetComboPoints`, `UnitPower("player", 4)`,
`UnitPowerMax("player", 4)`), `C_Spell.IsSpellUsable`, `GetSpellPowerCost`, `GetSpellInfo`, the cooldown
flags `isActive`, `isEnabled`, `isOnGCD`, the `UNIT_SPELLCAST_SUCCEEDED` payload,
`C_Secrets.*`, `InCombatLockdown`, `C_RestrictedActions.*`.

`GetComboPoints` stays plain on purpose: the Blizzard docs flag it
`SecretWhenUnitPowerRestricted` (and `nag lint` lists it), but Forever addons such as
ForeverAuras and FreeAuras read combo points in combat. If that ever changes in game, make
it secret here too.

## What the mock covers

- Frames: `CreateFrame("Frame", name)` (a name makes a global), `RegisterEvent`,
  `RegisterUnitEvent`, `UnregisterEvent`, `UnregisterAllEvents`, `IsEventRegistered`,
  `SetScript`/`GetScript`/`HookScript` for `OnEvent`, `OnUpdate`, `OnShow`, `OnHide`,
  `Show`, `Hide`, `SetShown`, `IsShown`, `GetName`. Events reach frames in registration
  order (re-registering moves a frame to the end); hidden frames still get events but no
  `OnUpdate`. Unknown events error, `COMBAT_LOG_EVENT_UNFILTERED` errors.
- `C_Timer.After`, `NewTimer`, `NewTicker` (with iterations), `:Cancel()`, `:IsCancelled()`.
- Units: `UnitExists`, `UnitCanAttack`, `UnitHealth`, `UnitHealthMax`, `UnitPower`,
  `UnitPowerMax`, `GetPowerRegen`, `GetComboPoints` (player and target only).
- Spells: `IsPlayerSpell`, `C_Spell.GetSpellCooldown`, `IsSpellUsable` (ignores cooldowns
  and the GCD, as in game), `GetSpellPowerCost` (one energy entry), `GetSpellInfo`.
- Auras: `C_UnitAuras.GetAuraDataByIndex` (filters `HELPFUL` default, `HARMFUL`),
  `GetPlayerAuraBySpellID`, `GetAuraDataBySpellName`.
- `issecretvalue`, `C_Secrets.ShouldSpellAuraBeSecret`, `GetSpellAuraSecrecy`,
  `ShouldCooldownsBeSecret`, `GetPowerTypeSecrecy`; `InCombatLockdown`,
  `C_RestrictedActions.GetAddOnRestrictionState`, `IsAddOnRestrictionActive`.
- Helpers: `wipe`, `tinsert`, `tremove`, `strtrim`, `strsplit`, `format`, `Enum`
  (`PowerType`, `AddOnRestrictionType`, `AddOnRestrictionState`, `SecrecyLevel`),
  `SlashCmdList`, and `print` (captured).

## What it does not cover

- UI widgets (textures, font strings, buttons, templates), XML files, saved variables,
  slash command dispatch, `/reload`: later stages add them. Any other frame method is `nil`,
  so calling it errors.
- Other units (party, focus, nameplates), other power types, cast times, channels, charges,
  item cooldowns, procs that add energy (use `set_energy`), haste.
- `getmetatable(secret)` returns `false`, and `rawequal(secret, v)` never throws.
- Errors stop the operation at the first failing handler. In game the error handler reports
  it and dispatch goes on to the other frames.
