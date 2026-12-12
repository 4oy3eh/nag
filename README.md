# Nag

A "next action" helper for **World of Warcraft: Forever**. Nag shows which ability to press
next, following a rotation exported from [WoWSims](https://github.com/wowsims) as SIML text.
It starts with the rogue; other classes follow.

> Status: early development. The plan and the stage status are in [docs/PLAN.md](docs/PLAN.md)
> (in Russian). Nothing to install yet.

## How it works

- A Rust tool (`nag`) parses a WoWSims SIML export and generates the rotation as Lua.
- The generated rotation runs inside a small standalone addon.
- WoW Forever hides many combat values from addons (energy, aura timers, cooldown
  timers). Nag only uses what the game exposes: it follows the player's own casts,
  combo points, "cooldown active" flags and whether a spell is usable, and estimates
  energy from those. It does not try to bypass the game's restrictions.

## Layout

| Path | What it is |
|---|---|
| `src/` | The `nag` build tool (Rust) |
| `rotations/` | SIML rotation exports, one file per rotation |
| `tools/NagProbe/` | An in-game diagnostic addon that dumps spell IDs and API behaviour |
| `docs/` | Plan and design notes |

## Development

Tools are pinned with [mise](https://mise.jdx.dev):

```bash
mise install            # rust, stylua, selene, hk, pkl
hk install --mise       # git hooks
mise run check          # formatting, clippy, selene, tests
```

## License

[MIT](LICENSE).

## Credits

Rotations come from WoWSims. World of Warcraft is a trademark of Blizzard Entertainment;
this project is not affiliated with Blizzard.
