---
name: siml-format
description: Use when parsing, generating code from, or explaining WoWSims SIML rotation exports (rotations/**/*.siml). Describes the grammar and the meaning of each construct as seen in real exports.
---

# WoWSims SIML format

SIML is the text form of a WoWSims rotation (APL). This description comes from real
exports; when a new export shows something not listed here, add it here first.

## File layout

```
siml 1
spec rogue

var ${Name With Spaces} = <expr>
...

prepull:
  -3s cast blade_flurry
  -1s cast stealth if <expr>

priority:
  <action> [if <expr>]
  ...

group "Name":
  <action> [if <expr>]
```

- Header: `siml <version>`, `spec <class>`.
- `var ${Display Name} = <expr>` defines a variable. The expression may continue on the
  following lines, indented. It is referenced as `$snake_case_name` (lowercase, spaces and
  punctuation turned into `_`, runs collapsed: `${Expose - Low Duration}` ->
  `$expose_low_duration`, `${Hemo+Ghostly - Check for Timers}` ->
  `$hemo_ghostly_check_for_timers`).
- A `var` whose whole value is `true` or `false` is a user toggle (Nag shows it as an option).
- Blocks: `prepull:`, `priority:`, `group "Name":`. Entries are indented two spaces; an `if`
  condition may continue on following lines with deeper indentation.
- Prepull times: `-3s`, `-2s`; one export has `-3` without unit — treat as seconds.

## Actions

| Action | Meaning |
|---|---|
| `cast <spell>` | Cast the spell if the condition holds and it can be cast |
| `group "Name"` | Evaluate the named group's entries in place |
| `strict_sequence(cast a, cast b)` | Cast a then b, only when the whole sequence can start |
| `strict_sequence(wait until <expr>)` | Pool: hold everything until the expression is true |
| `autocast_other_cooldowns` | Use remaining offensive cooldowns (trinkets, racials) |
| `cast other.offensive_potion` | The offensive potion slot |
| `cast item.<name>` | Use an item (e.g. `item.thistle_tea`) |

## Expressions

- Logic: `and`, `or`, `not`, parentheses. `and(x)` with one argument equals `x`.
  Binding from loosest to tightest: `or`, `and`, `not`, comparison, `+`. So
  `not a < b` is `not (a < b)` and `not a and b` is `(not a) and b`.
- Comparisons: `==`, `<`, `<=`, `>`, `>=`. Arithmetic: `+` (seen in cost sums).
- Literals: `true`, `false`, numbers, durations `2s`, `1.9m`, `0s`.
- Player and fight values: `current_energy`, `current_combo_points`, `current_time`
  (since combat start), `remaining_time` (fight time left — unknown in game, see below),
  `front_of_target`.
- `aura(<spell>)`: player aura — `.is_active`, `.is_active(include_reaction_time=true)`,
  `.remaining_time`.
- `target.aura(<spell>)`: aura on the target, same fields.
- `dot(<spell>)`: player's DoT on the target — `.is_active`, `.remaining_time`.
- `spell(<spell>)`: `.is_known`, `.is_ready`, `.time_to_ready`, `.full_cooldown`,
  `.current_cost`.
- `talent_is_known(<talent>)`; the talent may be a name or a backquoted JSON rank:
  ``talent_is_known(`{"spellId":1329286,"rank":5}`)``.
- Spell names are snake_case and may carry a spell ID suffix to pick a variant:
  `death_mark_1316709`, `ghostly_strike_1329326`, `mutilate_399956`.

## In-game meaning in Nag

- `remaining_time` cannot be known in combat (target health is secret): conditions that
  need it evaluate as if the fight goes on.
- `include_reaction_time=true` adds a short reaction delay (about 0.1 s) to the check.
- `front_of_target` comes from the "must be behind the target" cast error.
