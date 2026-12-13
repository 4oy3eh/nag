# src/siml

Parser for WoWSims SIML rotation exports. Entry point: `parse_document(&str) -> Result<Document, ParseError>`.
The grammar is described in `.claude/skills/siml-format/SKILL.md`.

| File | Purpose |
|---|---|
| `ast.rs` | The syntax tree. Semantic: every game-state read is a `Query` variant (`Aura`, `Dot`, `Spell`, `TalentKnown`, `CurrentEnergy`, ...), so later stages never meet an unknown construct. `SpellRef::from_ident` splits `death_mark_1316709` into name and spell ID. |
| `document.rs` | File structure: headers, `var`, `prepull:`, `priority:`, `group "...":`; indentation and continuation lines. `variable_key` turns `${Expose - Low Duration}` into `expose_low_duration`. |
| `entry.rs` | One entry: `cast`, `group`, `strict_sequence(...)`, `wait until`, `autocast_other_cooldowns`, an optional `if`; prepull offsets. |
| `expr.rs` | Expressions. Binding from loosest: `or`, `and`, `not`, comparison, `+`; call form `and(x)`. |
| `query.rs` | Dotted queries such as `target.aura(x).is_active(include_reaction_time=true)` and talent ranks given as JSON. |
| `lexer.rs` | Tokens with line numbers (continuation lines keep their own lines). |
| `cursor.rs` | Token cursor shared by the parsers; builds errors that name what was found. |
| `validate.rs` | Every `$variable` and `group "..."` reference must exist; variables are unique. |
| `error.rs` | `ParseError { line, message }`. |

Errors always carry the 1-based line of the SIML file. Unknown constructs are errors, never skipped.
