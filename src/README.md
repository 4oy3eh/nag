# src

The `nag` build tool.

| Path | Purpose |
|---|---|
| `main.rs` | Command line: `nag explain <rotation.siml>` prints a rotation as readable text; `nag lint <path>...` checks addon Lua against the game-API boundary. |
| `lib.rs` | Library root. |
| `siml/` | WoWSims SIML parser and syntax tree (see its README). |
| `lua_lint/` | Game-API boundary lint: secret-capable game APIs only in files marked `-- nag: game-api-boundary` (see its README). |
| `explain.rs` | `explain(&Document) -> String`: options, variables, prepull, priority and groups in plain words, with only the parentheses the precedence needs. |
