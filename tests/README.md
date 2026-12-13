# tests

Integration tests of the `nag` crate. Unit tests live next to the code (`#[cfg(test)]`).

| File | What it checks |
|---|---|
| `lua_lint.rs` | Game-API boundary lint on inline Lua: every rule (call, reference, alias, `_G`, legacy names) fires outside a boundary file and passes with the marker; readable APIs (`C_Spell.IsSpellUsable`, ...) pass; parse errors carry a line; directories are searched for `*.lua`; a missing path is an error; the committed `tools/NagProbe` passes; `nag lint` output and exit codes. |
| `siml_rogue.rs` | Parses the real export `rotations/rogue/subtlety_death_mark.siml`: block sizes, user toggles, prepull times, Death Mark entry, talent ranks, spell ID suffixes, the pooling sequence, items; error lines for broken variants of the file. |
