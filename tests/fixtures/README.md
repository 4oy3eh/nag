# tests/fixtures

Input files for the integration tests.

## lua/

Tiny addons the Lua test bench (`tests/lua_harness`) loads by their `.toc`, as the client
would. Their Lua is linted with selene and formatted with stylua like addon code.

| Addon | What it does | Used by |
|---|---|---|
| `GuardedEnergy` | Reads energy on every `UNIT_POWER_FREQUENT` and checks `issecretvalue` before comparing it with 40. Its private table counts secret readings (`hidden`) and the plain comparison's branches (`below`, `at_or_above`), and keeps `last_plain` and the decision `ready`; it prints `GuardedEnergy loaded` at login. Runs cleanly through a fight, and the test checks that both branches of the plain comparison ran. | `lua_bench.rs`: `guarded_fixture_runs_cleanly_through_a_fight` |
| `UnguardedEnergy` | The same reading without the guard: `energy >= 40` throws once energy is secret in combat. That line carries the marker comment `-- bench: unguarded comparison`; the test finds the line number from it, so keep the marker on the comparison. | `lua_bench.rs`: `proof_the_bench_catches_an_unguarded_comparison` (passes with secrecy off, throws with it on) |
