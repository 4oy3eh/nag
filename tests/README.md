# tests

Integration tests of the `nag` crate. Unit tests live next to the code (`#[cfg(test)]`).

| File | What it checks |
|---|---|
| `lua_lint.rs` | Game-API boundary lint on inline Lua: every rule (call, reference, alias through parentheses and `and`/`or`, `_G`, legacy names) and every escape route (`getfenv`/`setfenv`, `_G` or a namespace used as a value) fires outside a boundary file and passes with the marker; readable APIs and existence guards pass; a marker inside a `--[[ ]]` block does not count; parse errors carry a line; the directory walk skips `target`, `reference`, `tests`, hidden directories and symlink loops but explicit paths are linted; a missing path is an error; the committed `tools/NagProbe` passes; `nag lint` output, `--help` and exit codes. |
| `siml_rogue.rs` | Parses the real export `rotations/rogue/subtlety_death_mark.siml`: block sizes, user toggles, prepull times, Death Mark entry, talent ranks, spell ID suffixes, the pooling sequence, items; error lines for broken variants of the file. |
| `lua_bench.rs` | Self-tests of the Lua test bench (`lua_harness/`): secret value semantics and the `==` gap; energy, regen and power events; spell usability and `SPELL_UPDATE_USABLE` at the energy crossing; cooldown and GCD secrecy; cast effects, misses and failures; timers; frames and event order; the combat restriction sequence; the closed combat log; aura secrecy and lookups; error tracebacks; addon loading; the proof that the bench catches an unguarded comparison. |

| Folder | What it holds |
|---|---|
| `lua_harness/` | The Lua test bench: `Bench` (Rust) over a mocked WoW Forever API (`wow_mock.lua`). See its README. |
| `fixtures/` | Inputs for the tests, including small addons for the bench. See its README. |
