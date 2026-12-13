//! The Lua test bench: addon Lua 5.1 runs inside `mlua` against a mocked WoW Forever API
//! (`wow_mock.lua`) with secret values, a simulated clock, energy, casts, auras and events.
//!
//! Every test crate that needs the bench declares `mod lua_harness;`.

#![allow(
    dead_code,
    reason = "each test crate uses a different part of the bench API"
)]

use std::fmt;
use std::path::Path;

use mlua::{FromLuaMulti, Function, IntoLua, IntoLuaMulti, Lua, Table, Value};

/// Source of the mocked game API, run once per bench.
const MOCK_SOURCE: &str = include_str!("wow_mock.lua");

/// Globals the game client does not give addons; the bench removes them.
const ABSENT_GLOBALS: [&str; 7] = [
    "io", "package", "require", "dofile", "loadfile", "module", "debug",
];

/// Result type of every bench operation.
pub type BenchResult<T> = Result<T, BenchError>;

/// An error from the bench or from Lua code. It carries the Lua message and traceback, and
/// prints them as is, so a failing test shows the Lua stack.
pub struct BenchError {
    message: String,
}

impl BenchError {
    /// Creates an error with a plain message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// The full message, including the Lua traceback when there is one.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for BenchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl fmt::Debug for BenchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for BenchError {}

impl From<mlua::Error> for BenchError {
    fn from(error: mlua::Error) -> Self {
        Self::new(error.to_string())
    }
}

/// A unit that can carry auras in the bench.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// The player (`"player"`); auras on it are buffs.
    Player,
    /// The current target (`"target"`); auras on it are the player's debuffs.
    Target,
}

impl Unit {
    /// The unit token the game uses.
    pub fn token(self) -> &'static str {
        match self {
            Unit::Player => "player",
            Unit::Target => "target",
        }
    }
}

/// How a cast lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastOutcome {
    /// The cast hits: combo points change and the aura is applied.
    Hit,
    /// The cast misses: energy is spent, no combo point changes, no aura.
    Missed,
}

/// Where a cast's energy `UNIT_POWER_FREQUENT` comes relative to its
/// `UNIT_SPELLCAST_SUCCEEDED`. The game's order is not confirmed, so scenarios that depend on
/// casts should pass under both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PowerEventOrder {
    /// The energy event comes first (the default).
    #[default]
    BeforeCast,
    /// The energy event comes right after `UNIT_SPELLCAST_SUCCEEDED`.
    AfterCast,
}

/// The aura a spell applies when its cast hits.
#[derive(Clone, Debug, PartialEq)]
pub struct AuraDef {
    /// Who gets the aura.
    pub unit: Unit,
    /// Base duration in seconds.
    pub duration: f64,
    /// Extra seconds per combo point the cast consumed (Slice and Dice, Rupture).
    pub duration_per_combo_point: f64,
    /// Whether the aura's data is secret in combat. Most auras are.
    pub secret: bool,
}

impl Default for AuraDef {
    fn default() -> Self {
        Self {
            unit: Unit::Player,
            duration: 0.0,
            duration_per_combo_point: 0.0,
            secret: true,
        }
    }
}

/// A spell the simulated player knows. The aura it applies has the spell's ID and name.
#[derive(Clone, Debug, PartialEq)]
pub struct SpellDef {
    /// Spell ID.
    pub id: u32,
    /// Spell name (also the aura name).
    pub name: String,
    /// Energy cost.
    pub energy_cost: f64,
    /// Own cooldown in seconds (0 for none).
    pub cooldown: f64,
    /// Whether the cast starts the global cooldown.
    pub triggers_gcd: bool,
    /// Combo points added by a hit.
    pub combo_points_added: u32,
    /// Whether a hit consumes all combo points (finishers); also needs at least one to cast.
    pub consumes_combo_points: bool,
    /// Whether the spell is usable only with an attackable target.
    pub needs_target: bool,
    /// Whether the player knows the spell (`IsPlayerSpell`).
    pub known: bool,
    /// The aura a hit applies.
    pub aura: Option<AuraDef>,
}

impl Default for SpellDef {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            energy_cost: 0.0,
            cooldown: 0.0,
            triggers_gcd: true,
            combo_points_added: 0,
            consumes_combo_points: false,
            needs_target: true,
            known: true,
            aura: None,
        }
    }
}

/// The player's target.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// Whether the player can attack it.
    pub attackable: bool,
    /// Current health.
    pub health: f64,
    /// Maximum health.
    pub max_health: f64,
}

impl Default for Target {
    fn default() -> Self {
        Self {
            attackable: true,
            health: 100_000.0,
            max_health: 100_000.0,
        }
    }
}

/// A Lua 5.1 state with the mocked WoW Forever API and a simulated world.
///
/// The world starts out of combat at `GetTime() == 100` with 100/100 energy regenerating at
/// 10 per second, no combo points, no target and no spells.
pub struct Bench {
    lua: Lua,
    control: Table,
}

impl Default for Bench {
    fn default() -> Self {
        Self::new()
    }
}

impl Bench {
    /// Creates a bench. Panics only if the mock itself is broken.
    pub fn new() -> Self {
        let lua = Lua::new();
        remove_absent_globals(&lua).expect("the bench can edit Lua globals");
        let control: Table = lua
            .load(MOCK_SOURCE)
            .set_name("@tests/lua_harness/wow_mock.lua")
            .call(lua.globals())
            .unwrap_or_else(|error| panic!("the WoW mock failed to load:\n{error}"));
        Self { lua, control }
    }

    /// The underlying Lua state, for checks the bench API does not cover.
    pub fn lua(&self) -> &Lua {
        &self.lua
    }

    /// Calls a function of the mock's control table.
    fn control<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> BenchResult<R> {
        let function: Function = self.control.get(name)?;
        Ok(function.call(args)?)
    }

    /// Loads an addon folder the way the client does: reads `<folder>/<folder>.toc`, runs the
    /// listed Lua files in order (each gets `...` = addon name, shared private table), then
    /// fires `ADDON_LOADED`, `PLAYER_LOGIN` and `PLAYER_ENTERING_WORLD`.
    pub fn load_addon(&self, folder: impl AsRef<Path>) -> BenchResult<()> {
        let folder = folder.as_ref();
        let addon = folder
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| BenchError::new(format!("bad addon folder {}", folder.display())))?;
        let toc_path = folder.join(format!("{addon}.toc"));
        for file in toc_files(&read_file(&toc_path)?)? {
            let source = read_file(&folder.join(&file))?;
            self.load_chunk(addon, &format!("{addon}/{file}"), &source)?;
        }
        self.control("login", addon)
    }

    /// Runs one chunk as a file of `addon`: `...` is the addon name and its private table.
    /// `chunk_name` shows in error messages and tracebacks.
    pub fn load_chunk(&self, addon: &str, chunk_name: &str, source: &str) -> BenchResult<()> {
        let private = self.addon_table(addon)?;
        self.lua
            .load(source)
            .set_name(format!("@{chunk_name}"))
            .call::<()>((addon, private))?;
        Ok(())
    }

    /// The private table an addon's files share (the second value of `...`).
    pub fn addon_table(&self, addon: &str) -> BenchResult<Table> {
        self.control("private_table", addon)
    }

    /// Runs Lua statements in the global environment.
    pub fn exec(&self, code: &str) -> BenchResult<()> {
        Ok(self.lua.load(code).set_name("=bench").exec()?)
    }

    /// Evaluates a Lua expression (or statements ending in `return`).
    pub fn eval<T: FromLuaMulti>(&self, code: &str) -> BenchResult<T> {
        Ok(self.lua.load(code).set_name("=bench").eval()?)
    }

    /// Moves the clock forward. In time order it regenerates energy, expires auras, ends
    /// cooldowns, fires `SPELL_UPDATE_USABLE` when energy crosses a spell cost, and runs frame
    /// ticks (restriction switch, `UNIT_POWER_FREQUENT`, due timers, `OnUpdate`).
    pub fn advance(&self, seconds: f64) -> BenchResult<()> {
        if !(seconds >= 0.0 && seconds.is_finite()) {
            return Err(BenchError::new(format!(
                "cannot advance by {seconds} seconds"
            )));
        }
        self.control("advance", seconds)
    }

    /// Sets the time between frame ticks (default 1/30 s).
    pub fn set_frame_step(&self, seconds: f64) -> BenchResult<()> {
        self.control("set_frame_step", seconds)
    }

    /// Sets where a cast's energy event comes relative to `UNIT_SPELLCAST_SUCCEEDED`.
    pub fn set_power_event_order(&self, order: PowerEventOrder) -> BenchResult<()> {
        let order = match order {
            PowerEventOrder::BeforeCast => "before",
            PowerEventOrder::AfterCast => "after",
        };
        self.control("set_power_event_order", order)
    }

    /// Delays `SPELL_UPDATE_USABLE` by `seconds` after regeneration lifts energy over a spell
    /// cost (default 0: at the crossing). `IsSpellUsable` changes at the crossing either way.
    /// Usability changes from casts, cooldowns and the target still fire at once.
    pub fn set_usable_event_latency(&self, seconds: f64) -> BenchResult<()> {
        if !(seconds >= 0.0 && seconds.is_finite()) {
            return Err(BenchError::new(format!(
                "bad usable event latency {seconds}"
            )));
        }
        self.control("set_usable_event_latency", seconds)
    }

    /// Turns secret values on or off. Off, every API returns plain values in combat; the
    /// restriction events still fire.
    pub fn set_secrecy(&self, enabled: bool) -> BenchResult<()> {
        self.control("set_secrecy", enabled)
    }

    /// Enters combat: `PLAYER_REGEN_DISABLED`, then `ADDON_RESTRICTION_STATE_CHANGED(Combat,
    /// Activating)` while values are readable, then one frame later values are secret.
    /// Returns after that frame.
    pub fn enter_combat(&self) -> BenchResult<()> {
        self.control("enter_combat", ())
    }

    /// Leaves combat: values readable, `ADDON_RESTRICTION_STATE_CHANGED(Combat, Inactive)`,
    /// then `PLAYER_REGEN_ENABLED`.
    pub fn leave_combat(&self) -> BenchResult<()> {
        self.control("leave_combat", ())
    }

    /// Defines or replaces a spell the player knows.
    pub fn define_spell(&self, spell: &SpellDef) -> BenchResult<()> {
        let fields = self.lua.create_table()?;
        fields.set("id", spell.id)?;
        fields.set("name", spell.name.as_str())?;
        fields.set("energy_cost", spell.energy_cost)?;
        fields.set("cooldown", spell.cooldown)?;
        fields.set("triggers_gcd", spell.triggers_gcd)?;
        fields.set("combo_points_added", spell.combo_points_added)?;
        fields.set("consumes_combo_points", spell.consumes_combo_points)?;
        fields.set("needs_target", spell.needs_target)?;
        fields.set("known", spell.known)?;
        if let Some(aura) = &spell.aura {
            let aura_fields = self.lua.create_table()?;
            aura_fields.set("unit", aura.unit.token())?;
            aura_fields.set("duration", aura.duration)?;
            aura_fields.set("duration_per_combo_point", aura.duration_per_combo_point)?;
            aura_fields.set("secret", aura.secret)?;
            fields.set("aura", aura_fields)?;
        }
        self.control("define_spell", fields)
    }

    /// Casts a spell that hits. See [`Bench::cast_with`].
    pub fn cast(&self, spell_id: u32) -> BenchResult<()> {
        self.cast_with(spell_id, CastOutcome::Hit)
    }

    /// Casts a spell: checks it can be cast (GCD, cooldown, `IsSpellUsable`), spends energy,
    /// starts its cooldown and the GCD, then fires `UNIT_POWER_FREQUENT(ENERGY)`,
    /// `UNIT_SPELLCAST_SUCCEEDED`, `UNIT_POWER_FREQUENT(COMBO_POINTS)`, `UNIT_AURA`,
    /// `SPELL_UPDATE_COOLDOWN` and `SPELL_UPDATE_USABLE` as they apply. Errors when the
    /// spell cannot be cast now.
    pub fn cast_with(&self, spell_id: u32, outcome: CastOutcome) -> BenchResult<()> {
        self.control("cast", (spell_id, outcome == CastOutcome::Missed))
    }

    /// Fires any known game event with the given payload, e.g.
    /// `bench.fire("UI_ERROR_MESSAGE", (51, "You must be behind your target."))`.
    pub fn fire(&self, event: &str, args: impl IntoLuaMulti) -> BenchResult<()> {
        let mut values = args.into_lua_multi(&self.lua)?;
        values.push_front(event.into_lua(&self.lua)?);
        self.control("fire", values)
    }

    /// Lines the Lua code printed, oldest first.
    pub fn printed(&self) -> BenchResult<Vec<String>> {
        self.control("printed", ())
    }

    /// Sets the player's energy (clamped to 0..max) and fires the update events.
    pub fn set_energy(&self, energy: f64) -> BenchResult<()> {
        self.control("set_energy", energy)
    }

    /// Sets the player's maximum energy.
    pub fn set_max_energy(&self, max_energy: f64) -> BenchResult<()> {
        self.control("set_max_energy", max_energy)
    }

    /// Sets energy regeneration per second.
    pub fn set_energy_regen(&self, per_second: f64) -> BenchResult<()> {
        self.control("set_energy_regen", per_second)
    }

    /// Sets the combo points (clamped to 0..5) and fires the update events.
    pub fn set_combo_points(&self, points: u32) -> BenchResult<()> {
        self.control("set_combo_points", points)
    }

    /// Sets or clears the target. Fires `PLAYER_TARGET_CHANGED`; target auras are dropped.
    pub fn set_target(&self, target: Option<&Target>) -> BenchResult<()> {
        let value = match target {
            None => Value::Nil,
            Some(target) => {
                let fields = self.lua.create_table()?;
                fields.set("attackable", target.attackable)?;
                fields.set("health", target.health)?;
                fields.set("max_health", target.max_health)?;
                Value::Table(fields)
            }
        };
        self.control("set_target", value)
    }

    /// Puts an aura from the player on a unit (a proc, a buff from before the test), or
    /// refreshes it, and fires `UNIT_AURA`.
    pub fn apply_aura(&self, unit: Unit, spell_id: u32, duration: f64) -> BenchResult<()> {
        self.control("apply_aura", (unit.token(), spell_id, duration))
    }

    /// The bench clock (`GetTime()`).
    pub fn now(&self) -> BenchResult<f64> {
        self.control("now", ())
    }

    /// The true energy, with its fractional part.
    pub fn energy(&self) -> BenchResult<f64> {
        self.control("energy", ())
    }

    /// The true combo points.
    pub fn combo_points(&self) -> BenchResult<u32> {
        self.control("combo_points", ())
    }

    /// Seconds left on an aura, or `None` when the unit does not have it.
    pub fn aura_remaining(&self, unit: Unit, spell_id: u32) -> BenchResult<Option<f64>> {
        self.control("aura_remaining", (unit.token(), spell_id))
    }
}

/// Removes the standard globals the game client does not have, and trims `os`.
fn remove_absent_globals(lua: &Lua) -> mlua::Result<()> {
    let globals = lua.globals();
    for name in ABSENT_GLOBALS {
        globals.raw_set(name, Value::Nil)?;
    }
    let os: Table = globals.get("os")?;
    let trimmed = lua.create_table()?;
    for name in ["clock", "date", "time"] {
        trimmed.set(name, os.get::<Value>(name)?)?;
    }
    globals.set("os", trimmed)
}

/// Reads a text file, with the path in the error.
fn read_file(path: &Path) -> BenchResult<String> {
    std::fs::read_to_string(path)
        .map_err(|error| BenchError::new(format!("cannot read {}: {error}", path.display())))
}

/// The files a `.toc` lists, in order, with `/` separators. Only Lua files are supported.
fn toc_files(toc: &str) -> BenchResult<Vec<String>> {
    let mut files = Vec::new();
    for line in toc.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let file = line.replace('\\', "/");
        if !file.ends_with(".lua") {
            return Err(BenchError::new(format!(
                "the bench loads only .lua files from a .toc, not {file}"
            )));
        }
        files.push(file);
    }
    Ok(files)
}
