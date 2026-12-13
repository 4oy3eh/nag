# src

The `nag` build tool.

| Path | Purpose |
|---|---|
| `main.rs` | Command line: `nag explain <rotation.siml>` prints a rotation as readable text. |
| `lib.rs` | Library root. |
| `siml/` | WoWSims SIML parser and syntax tree (see its README). |
| `explain.rs` | `explain(&Document) -> String`: options, variables, prepull, priority and groups in plain words, with only the parentheses the precedence needs. |
