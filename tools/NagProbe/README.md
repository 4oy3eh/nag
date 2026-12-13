# NagProbe

A small diagnostic addon for the WoW Forever client. It collects the facts the
Nag rotation helper needs and cannot get outside the game.

| Data | Why it is needed |
|---|---|
| Build, interface version, locale, WeakAuras version, which APIs exist | Pick the right API calls (`GetSpellCooldown` vs `C_Spell.*`) |
| Spellbook dump (name, rank, spell ID) | Map SIML names (`shank`, `death_mark`, ...) to real spell IDs |
| Talents (name, rank) and `IsPlayerSpell` on SIML talent IDs | Detect talents at run time |
| Main-hand weapon class/subclass | Switch Backstab/Ambush on with a dagger |
| Combat snapshots: energy, combo points, target health, cooldowns, auras | Find out which values the client hides as secret in combat |
| `UI_ERROR_MESSAGE`, `UNIT_SPELLCAST_SUCCEEDED`, combat log access | Detect "must be behind the target" and track casts |

`NagProbe.lua` is a game-API boundary file (`-- nag: game-api-boundary`): it reads
raw game values on purpose and guards each with `issecretvalue`, so the boundary
lint (`nag lint`) lets it call secret-capable APIs.

## Install

Copy the `NagProbe` folder to `World of Warcraft\_forever_\Interface\AddOns\`
(the client folder name may differ). If the addon list says it is out of date,
tick "Load out of date AddOns".

## Use

1. Log in as the rogue and type `/nagprobe` (full scan).
2. Fight a target dummy for 15-20 seconds: Slice and Dice up, Garrote and
   Rupture on the target, cast Death Mark. A snapshot is taken automatically
   4 seconds into combat; type `/nagprobe snap` for more.
3. Stand in front of the dummy and try Backstab once (records the
   "must be behind" error).
4. Type `/reload`, then send
   `WTF\Account\<ACCOUNT>\SavedVariables\NagProbe.lua`.

`/nagprobe reset` clears the collected data.
