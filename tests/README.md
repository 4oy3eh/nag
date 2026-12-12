# tests

Integration tests of the `nag` crate. Unit tests live next to the code (`#[cfg(test)]`).

| File | What it checks |
|---|---|
| `siml_rogue.rs` | Parses the real export `rotations/rogue/subtlety_death_mark.siml`: block sizes, user toggles, prepull times, Death Mark entry, talent ranks, spell ID suffixes, the pooling sequence, items; error lines for broken variants of the file. |
