//! Self-tests of the Lua test bench: secret values, the simulated world (energy, casts,
//! cooldowns, auras), events, timers and frames, and the proof that the bench is what catches
//! an unguarded comparison of a secret value.

mod lua_harness;

use std::path::PathBuf;

use lua_harness::{
    AuraDef, Bench, BenchResult, CastOutcome, PowerEventOrder, SpellDef, Target, Unit,
};

const SINISTER_STRIKE: u32 = 1752;
const SLICE_AND_DICE: u32 = 5171;
const RUPTURE: u32 = 1943;
const SPRINT: u32 = 2983;
const GCD_SPELL: u32 = 29515;

/// Lua that records the listed events (`EVENTS`) with their payload and time.
const RECORDER: &str = r##"
recorded, recorded_times = {}, {}
local recorder = CreateFrame("Frame")
for _, event in ipairs({ EVENTS }) do
    recorder:RegisterEvent(event)
end
recorder:SetScript("OnEvent", function(_, event, ...)
    local parts = { event }
    for index = 1, select("#", ...) do
        local value = select(index, ...)
        parts[#parts + 1] = type(value) == "table" and "<table>" or tostring(value)
    end
    recorded[#recorded + 1] = table.concat(parts, " ")
    recorded_times[#recorded_times + 1] = GetTime()
end)
"##;

fn sinister_strike() -> SpellDef {
    SpellDef {
        id: SINISTER_STRIKE,
        name: "Sinister Strike".into(),
        energy_cost: 40.0,
        combo_points_added: 1,
        ..SpellDef::default()
    }
}

fn slice_and_dice() -> SpellDef {
    SpellDef {
        id: SLICE_AND_DICE,
        name: "Slice and Dice".into(),
        energy_cost: 25.0,
        consumes_combo_points: true,
        aura: Some(AuraDef {
            unit: Unit::Player,
            duration: 6.0,
            duration_per_combo_point: 3.0,
            ..AuraDef::default()
        }),
        ..SpellDef::default()
    }
}

fn rupture() -> SpellDef {
    SpellDef {
        id: RUPTURE,
        name: "Rupture".into(),
        energy_cost: 25.0,
        consumes_combo_points: true,
        aura: Some(AuraDef {
            unit: Unit::Target,
            duration: 6.0,
            duration_per_combo_point: 2.0,
            ..AuraDef::default()
        }),
        ..SpellDef::default()
    }
}

fn sprint() -> SpellDef {
    SpellDef {
        id: SPRINT,
        name: "Sprint".into(),
        cooldown: 60.0,
        needs_target: false,
        aura: Some(AuraDef {
            duration: 15.0,
            secret: false,
            ..AuraDef::default()
        }),
        ..SpellDef::default()
    }
}

/// A bench with the rogue test spells and an attackable target.
fn rogue_bench() -> BenchResult<Bench> {
    let bench = Bench::new();
    for spell in [sinister_strike(), slice_and_dice(), rupture(), sprint()] {
        bench.define_spell(&spell)?;
    }
    bench.set_target(Some(&Target::default()))?;
    Ok(bench)
}

fn record(bench: &Bench, events: &[&str]) -> BenchResult<()> {
    let names: Vec<String> = events.iter().map(|event| format!("{event:?}")).collect();
    bench.exec(&RECORDER.replace("EVENTS", &names.join(", ")))
}

fn recorded(bench: &Bench) -> BenchResult<Vec<String>> {
    bench.eval("recorded")
}

fn recorded_times(bench: &Bench) -> BenchResult<Vec<f64>> {
    bench.eval("recorded_times")
}

/// Asserts that `result` failed with a message containing `needle`; returns the message.
fn expect_error<T>(result: BenchResult<T>, needle: &str) -> String {
    match result {
        Ok(_) => panic!("expected an error containing {needle:?}, but the call succeeded"),
        Err(error) => {
            let message = error.message().to_owned();
            assert!(
                message.contains(needle),
                "expected {needle:?} in:\n{message}"
            );
            message
        }
    }
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "expected {expected}, got {actual}"
    );
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/lua")
        .join(name)
}

// --- Secret values ---------------------------------------------------------------------

#[test]
fn secret_values_throw_on_comparison_math_length_index_and_call() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.enter_combat()?;
    let cases = [
        ("local _ = e < 5", "compare"),
        ("local _ = 5 >= e", "compare"),
        ("local _ = e <= e2", "attempt to compare a secret value"),
        ("local _ = e == e2", "attempt to compare a secret value"),
        (
            "local _ = e + 1",
            "attempt to perform arithmetic on a secret value",
        ),
        ("local _ = 100 - e", "arithmetic"),
        ("local _ = e * 2", "arithmetic"),
        ("local _ = e / 2", "arithmetic"),
        ("local _ = e % 2", "arithmetic"),
        ("local _ = e ^ 2", "arithmetic"),
        ("local _ = -e", "arithmetic"),
        (
            "local _ = #e",
            "attempt to get the length of a secret value",
        ),
        ("local _ = e.value", "attempt to index a secret value"),
        ("e.value = 1", "attempt to index a secret value"),
        ("e()", "attempt to call a secret value"),
        ("local _ = math.floor(e)", "number expected"),
    ];
    for (statement, needle) in cases {
        let code =
            format!("local e, e2 = UnitPower('player', 3), UnitPower('player', 3)\n{statement}");
        expect_error(bench.exec(&code), needle);
    }
    Ok(())
}

#[test]
fn secret_values_display_concatenate_and_are_truthy() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.enter_combat()?;
    bench.exec("e = UnitPower('player', 3)")?;
    assert_eq!(bench.eval::<String>("tostring(e)")?, "<secret>");
    assert_eq!(bench.eval::<String>("'energy: ' .. e")?, "energy: <secret>");
    assert_eq!(bench.eval::<String>("e .. 1")?, "<secret>1");
    assert_eq!(
        bench.eval::<String>("(function() if e then return 'truthy' end end)()")?,
        "truthy"
    );
    assert!(bench.eval::<bool>("issecretvalue(e)")?);
    assert!(!bench.eval::<bool>("issecretvalue(5)")?);
    assert!(!bench.eval::<bool>("issecretvalue(nil)")?);
    assert!(!bench.eval::<bool>("issecretvalue('<secret>')")?);
    bench.exec("print('energy', e)")?;
    assert_eq!(bench.printed()?, vec!["energy <secret>".to_owned()]);
    Ok(())
}

#[test]
fn secret_values_keep_their_type_and_format_as_secret() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.enter_combat()?;
    bench.cast(SINISTER_STRIKE)?;
    bench.exec(
        "e = UnitPower('player', 3)
        cd = C_Spell.GetSpellCooldown(1752)",
    )?;
    assert_eq!(bench.eval::<String>("type(e)")?, "number");
    assert_eq!(bench.eval::<String>("type(cd.startTime)")?, "number");
    assert!(bench.eval::<bool>("issecretvalue(e) and type(e) == 'number'")?);
    assert_eq!(bench.eval::<String>("type({})")?, "table");
    assert_eq!(bench.eval::<String>("type(nil)")?, "nil");
    assert_eq!(bench.eval::<String>("format('%s/%s', e, 7)")?, "<secret>/7");
    assert_eq!(bench.eval::<String>("string.format('%s', e)")?, "<secret>");
    assert_eq!(bench.eval::<String>("('[%s]'):format(e)")?, "[<secret>]");
    expect_error(bench.exec("local _ = format('%d', e)"), "number expected");
    Ok(())
}

#[test]
fn secret_aura_fields_keep_their_types() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.enter_combat()?;
    bench.set_combo_points(1)?;
    bench.cast(SLICE_AND_DICE)?;
    let types: Vec<String> = bench.eval(
        "local aura = C_UnitAuras.GetAuraDataByIndex('player', 1)
        return { type(aura.name), type(aura.duration), type(aura.isHelpful) }",
    )?;
    assert_eq!(types, vec!["string", "number", "boolean"]);
    assert!(bench.eval::<bool>("issecretvalue(C_UnitAuras.GetAuraDataByIndex('player', 1).name)")?);
    Ok(())
}

#[test]
fn equality_with_a_plain_value_is_silently_false_the_known_gap() -> BenchResult<()> {
    // Lua 5.1 calls __eq only for two userdata, so this cannot throw in the bench. In game
    // it throws; the API boundary lint covers it.
    let bench = rogue_bench()?;
    bench.enter_combat()?;
    assert!(!bench.eval::<bool>("UnitPower('player', 3) == 100")?);
    assert!(!bench.eval::<bool>("UnitPower('player', 3) == nil")?);
    Ok(())
}

// --- Power -----------------------------------------------------------------------------

#[test]
fn energy_is_plain_out_of_combat_and_secret_in_combat() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.set_combo_points(2)?;
    assert_eq!(bench.eval::<i64>("UnitPower('player', 3)")?, 100);
    assert_eq!(bench.eval::<i64>("UnitPower('player')")?, 100);
    assert_eq!(bench.eval::<(f64, f64)>("GetPowerRegen()")?, (10.0, 10.0));
    assert_eq!(bench.eval::<i64>("UnitPowerMax('player', 3)")?, 100);
    assert_eq!(bench.eval::<i64>("UnitHealthMax('target')")?, 100_000);
    assert!(!bench.eval::<bool>("C_Secrets.ShouldCooldownsBeSecret()")?);
    bench.enter_combat()?;
    assert!(bench.eval::<bool>("issecretvalue(UnitPower('player', 3))")?);
    assert!(bench.eval::<bool>("issecretvalue((GetPowerRegen()))")?);
    assert!(bench.eval::<bool>("issecretvalue(select(2, GetPowerRegen()))")?);
    assert!(bench.eval::<bool>("issecretvalue(UnitHealth('target'))")?);
    assert_eq!(bench.eval::<i64>("UnitPower('player', 4)")?, 2);
    assert_eq!(bench.eval::<i64>("GetComboPoints('player', 'target')")?, 2);
    assert!(bench.eval::<bool>("issecretvalue(UnitPowerMax('player', 3))")?);
    assert!(bench.eval::<bool>("issecretvalue(UnitHealthMax('target'))")?);
    assert_eq!(bench.eval::<i64>("UnitPowerMax('player', 4)")?, 5);
    assert_eq!(bench.eval::<i64>("C_Secrets.GetPowerTypeSecrecy(3)")?, 2);
    assert_eq!(bench.eval::<i64>("C_Secrets.GetPowerTypeSecrecy(4)")?, 0);
    bench.leave_combat()?;
    assert!(!bench.eval::<bool>("issecretvalue(UnitPower('player', 3))")?);
    Ok(())
}

#[test]
fn energy_regenerates_continuously_up_to_the_maximum() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.set_energy(0.0)?;
    bench.advance(2.55)?;
    assert_close(bench.energy()?, 25.5);
    assert_eq!(bench.eval::<i64>("UnitPower('player', 3)")?, 25);
    bench.set_energy_regen(20.0)?;
    bench.advance(1.0)?;
    assert_close(bench.energy()?, 45.5);
    bench.advance(10.0)?;
    assert_close(bench.energy()?, 100.0);
    bench.set_max_energy(120.0)?;
    bench.advance(10.0)?;
    assert_close(bench.energy()?, 120.0);
    Ok(())
}

#[test]
fn power_updates_fire_as_energy_changes() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.set_energy(50.0)?;
    record(&bench, &["UNIT_POWER_FREQUENT"])?;
    bench.advance(1.0)?;
    let events = recorded(&bench)?;
    assert_eq!(events.len(), 10, "one per whole energy point: {events:?}");
    assert!(
        events
            .iter()
            .all(|event| event == "UNIT_POWER_FREQUENT player ENERGY")
    );
    bench.set_energy(100.0)?;
    bench.exec("recorded = {}")?;
    bench.advance(1.0)?;
    assert!(recorded(&bench)?.is_empty(), "no updates at full energy");
    Ok(())
}

// --- Usability and cooldowns -----------------------------------------------------------

/// Lua that logs every `SPELL_UPDATE_USABLE` with its time and Sinister Strike's usability.
const USABLE_LOG: &str = "
usable_times, usable_flags = {}, {}
local frame = CreateFrame('Frame')
frame:RegisterEvent('SPELL_UPDATE_USABLE')
frame:SetScript('OnEvent', function()
    usable_times[#usable_times + 1] = GetTime()
    usable_flags[#usable_flags + 1] = (C_Spell.IsSpellUsable(1752))
end)
";

fn sinister_strike_usable(bench: &Bench) -> BenchResult<(bool, bool)> {
    bench.eval("C_Spell.IsSpellUsable(1752)")
}

/// Starts at 0 energy (10 per second, Sinister Strike costs 40) with the usable log on.
/// Returns the time regeneration crosses 40.
fn start_usable_run(bench: &Bench) -> BenchResult<f64> {
    bench.set_energy(0.0)?;
    bench.exec(USABLE_LOG)?;
    Ok(bench.now()? + 4.0)
}

#[test]
fn spell_usable_flips_exactly_when_energy_crosses_the_cost() -> BenchResult<()> {
    let bench = rogue_bench()?;
    let crossing = start_usable_run(&bench)?;
    assert_eq!(sinister_strike_usable(&bench)?, (false, true));
    bench.advance(3.9)?;
    assert_eq!(sinister_strike_usable(&bench)?, (false, true));
    bench.advance(1.1)?;
    assert_eq!(sinister_strike_usable(&bench)?, (true, false));
    let times: Vec<f64> = bench.eval("usable_times")?;
    assert_eq!(times.len(), 1, "one SPELL_UPDATE_USABLE: {times:?}");
    assert_close(times[0], crossing);
    assert_eq!(bench.eval::<Vec<bool>>("usable_flags")?, vec![true]);
    Ok(())
}

#[test]
fn usable_event_latency_delays_only_the_event() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.set_usable_event_latency(0.25)?;
    let crossing = start_usable_run(&bench)?;
    bench.advance(4.1)?;
    assert_eq!(sinister_strike_usable(&bench)?, (true, false));
    assert!(
        bench.eval::<Vec<f64>>("usable_times")?.is_empty(),
        "event not yet fired"
    );
    bench.advance(0.9)?;
    let times: Vec<f64> = bench.eval("usable_times")?;
    assert_eq!(times.len(), 1, "one SPELL_UPDATE_USABLE: {times:?}");
    assert_close(times[0], crossing + 0.25);
    assert_eq!(bench.eval::<Vec<bool>>("usable_flags")?, vec![true]);
    expect_error(
        bench.set_usable_event_latency(-1.0),
        "bad usable event latency",
    );
    Ok(())
}

#[test]
fn usability_needs_a_target_and_combo_points() -> BenchResult<()> {
    let bench = rogue_bench()?;
    let usable = "return C_Spell.IsSpellUsable(...)";
    let check = |id: u32| bench.lua().load(usable).call::<(bool, bool)>(id);
    assert_eq!(check(SLICE_AND_DICE)?, (false, false));
    bench.set_combo_points(1)?;
    assert_eq!(check(SLICE_AND_DICE)?, (true, false));
    bench.set_target(None)?;
    assert_eq!(check(SINISTER_STRIKE)?, (false, false));
    assert_eq!(check(SPRINT)?, (true, false));
    assert_eq!(check(12345)?, (false, false));
    assert!(bench.eval::<bool>("IsPlayerSpell(1752)")?);
    assert!(!bench.eval::<bool>("IsPlayerSpell(12345)")?);
    Ok(())
}

#[test]
fn cooldown_times_are_secret_in_combat_but_flags_stay_plain() -> BenchResult<()> {
    let bench = rogue_bench()?;
    let start = bench.now()?;
    bench.cast(SPRINT)?;
    bench.advance(1.5)?;
    let (cd_start, duration, active, on_gcd): (f64, f64, bool, bool) = bench.eval(
        "local cd = C_Spell.GetSpellCooldown(2983)
        return cd.startTime, cd.duration, cd.isActive, cd.isOnGCD",
    )?;
    assert_close(cd_start, start);
    assert_close(duration, 60.0);
    assert!(active && !on_gcd);
    bench.enter_combat()?;
    let secret: Vec<bool> = bench.eval(
        "local cd = C_Spell.GetSpellCooldown(2983)
        return { issecretvalue(cd.startTime), issecretvalue(cd.duration),
            issecretvalue(cd.modRate), cd.isActive, cd.isEnabled, cd.isOnGCD }",
    )?;
    assert_eq!(secret, vec![true, true, true, true, true, false]);
    assert!(bench.eval::<bool>("C_Secrets.ShouldCooldownsBeSecret()")?);
    assert!(bench.eval::<bool>("C_Spell.GetSpellCooldown(12345) == nil")?);
    Ok(())
}

#[test]
fn global_cooldown_shows_on_spells_that_trigger_it() -> BenchResult<()> {
    let bench = rogue_bench()?;
    record(&bench, &["SPELL_UPDATE_COOLDOWN"])?;
    let start = bench.now()?;
    bench.cast(SINISTER_STRIKE)?;
    let gcd = "local cd = C_Spell.GetSpellCooldown(...)
        return cd.isActive, cd.isOnGCD, cd.duration";
    let read = |id: u32| bench.lua().load(gcd).call::<(bool, bool, f64)>(id);
    assert_eq!(read(GCD_SPELL)?, (true, true, 1.0));
    assert_eq!(read(RUPTURE)?, (true, true, 1.0));
    assert_eq!(read(SINISTER_STRIKE)?, (true, true, 1.0));
    bench.advance(1.0)?;
    assert_eq!(read(GCD_SPELL)?, (false, false, 0.0));
    assert_eq!(
        recorded(&bench)?,
        vec!["SPELL_UPDATE_COOLDOWN 1752", "SPELL_UPDATE_COOLDOWN"]
    );
    assert_close(recorded_times(&bench)?[1], start + 1.0);
    Ok(())
}

#[test]
fn ending_cooldown_fires_cooldown_and_usable_updates() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.cast(SPRINT)?;
    bench.advance(2.0)?;
    record(&bench, &["SPELL_UPDATE_COOLDOWN", "SPELL_UPDATE_USABLE"])?;
    bench.advance(58.5)?;
    assert_eq!(
        recorded(&bench)?,
        vec!["SPELL_UPDATE_COOLDOWN 2983", "SPELL_UPDATE_USABLE"]
    );
    assert!(!bench.eval::<bool>("C_Spell.GetSpellCooldown(2983).isActive")?);
    Ok(())
}

// --- Casts -----------------------------------------------------------------------------

/// Casts Sinister Strike with the given power event order; returns the recorded events.
fn cast_events(order: PowerEventOrder) -> BenchResult<Vec<String>> {
    let bench = rogue_bench()?;
    bench.set_power_event_order(order)?;
    record(
        &bench,
        &[
            "UNIT_POWER_FREQUENT",
            "UNIT_SPELLCAST_SUCCEEDED",
            "SPELL_UPDATE_COOLDOWN",
            "SPELL_UPDATE_USABLE",
        ],
    )?;
    bench.cast(SINISTER_STRIKE)?;
    assert_close(bench.energy()?, 60.0);
    assert_eq!(bench.combo_points()?, 1);
    recorded(&bench)
}

const ENERGY_EVENT: &str = "UNIT_POWER_FREQUENT player ENERGY";
const SUCCEEDED_EVENT: &str = "UNIT_SPELLCAST_SUCCEEDED player Cast-3-0-0-0-1752-0000000001 1752";
const AFTER_CAST_EVENTS: [&str; 3] = [
    "UNIT_POWER_FREQUENT player COMBO_POINTS",
    "SPELL_UPDATE_COOLDOWN 1752",
    "SPELL_UPDATE_USABLE",
];

#[test]
fn cast_fires_energy_event_before_succeeded_by_default() -> BenchResult<()> {
    let mut expected = vec![ENERGY_EVENT, SUCCEEDED_EVENT];
    expected.extend(AFTER_CAST_EVENTS);
    assert_eq!(cast_events(PowerEventOrder::default())?, expected);
    assert_eq!(cast_events(PowerEventOrder::BeforeCast)?, expected);
    Ok(())
}

#[test]
fn cast_can_fire_energy_event_after_succeeded() -> BenchResult<()> {
    let mut expected = vec![SUCCEEDED_EVENT, ENERGY_EVENT];
    expected.extend(AFTER_CAST_EVENTS);
    assert_eq!(cast_events(PowerEventOrder::AfterCast)?, expected);
    Ok(())
}

#[test]
fn succeeded_payload_is_plain_in_combat() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.enter_combat()?;
    bench.exec(
        "local frame = CreateFrame('Frame')
        frame:RegisterUnitEvent('UNIT_SPELLCAST_SUCCEEDED', 'player')
        frame:SetScript('OnEvent', function(_, _, unit, guid, spell_id)
            cast_seen = { unit, type(guid), spell_id, issecretvalue(spell_id) }
        end)",
    )?;
    bench.cast(SINISTER_STRIKE)?;
    let seen: (String, String, u32, bool) =
        bench.eval("cast_seen[1], cast_seen[2], cast_seen[3], cast_seen[4]")?;
    assert_eq!(
        seen,
        ("player".into(), "string".into(), SINISTER_STRIKE, false)
    );
    Ok(())
}

#[test]
fn finisher_consumes_combo_points_and_sets_aura_by_points() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.set_combo_points(3)?;
    record(&bench, &["UNIT_AURA"])?;
    bench.cast(SLICE_AND_DICE)?;
    assert_eq!(bench.combo_points()?, 0);
    assert_close(bench.energy()?, 75.0);
    assert_eq!(
        bench.aura_remaining(Unit::Player, SLICE_AND_DICE)?,
        Some(15.0)
    );
    let (name, duration, helpful): (String, f64, bool) = bench.eval(
        "local aura = C_UnitAuras.GetPlayerAuraBySpellID(5171)
        return aura.name, aura.duration, aura.isHelpful",
    )?;
    assert_eq!(
        (name.as_str(), duration, helpful),
        ("Slice and Dice", 15.0, true)
    );
    bench.advance(14.9)?;
    assert!(
        bench
            .aura_remaining(Unit::Player, SLICE_AND_DICE)?
            .is_some()
    );
    bench.advance(0.2)?;
    assert_eq!(bench.aura_remaining(Unit::Player, SLICE_AND_DICE)?, None);
    assert_eq!(recorded(&bench)?, vec!["UNIT_AURA player <table>"; 2]);
    assert!(bench.eval::<bool>("C_UnitAuras.GetPlayerAuraBySpellID(5171) == nil")?);
    Ok(())
}

#[test]
fn recast_refreshes_the_aura() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.set_combo_points(1)?;
    bench.cast(RUPTURE)?;
    assert_eq!(bench.aura_remaining(Unit::Target, RUPTURE)?, Some(8.0));
    bench.advance(5.0)?;
    bench.set_combo_points(5)?;
    bench.cast(RUPTURE)?;
    assert_eq!(bench.aura_remaining(Unit::Target, RUPTURE)?, Some(16.0));
    let count: i64 = bench.eval(
        "local count = 0
        while C_UnitAuras.GetAuraDataByIndex('target', count + 1, 'HARMFUL') do
            count = count + 1
        end
        return count",
    )?;
    assert_eq!(count, 1);
    Ok(())
}

#[test]
fn missed_cast_spends_energy_but_changes_nothing_else() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.set_combo_points(2)?;
    bench.cast_with(RUPTURE, CastOutcome::Missed)?;
    assert_close(bench.energy()?, 75.0);
    assert_eq!(bench.combo_points()?, 2);
    assert_eq!(bench.aura_remaining(Unit::Target, RUPTURE)?, None);
    bench.advance(1.0)?;
    bench.cast_with(SINISTER_STRIKE, CastOutcome::Missed)?;
    assert_eq!(bench.combo_points()?, 2);
    Ok(())
}

#[test]
fn cast_fails_without_energy_target_or_while_cooling_down() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.set_energy(10.0)?;
    expect_error(bench.cast(SINISTER_STRIKE), "not enough energy");
    expect_error(bench.cast(SLICE_AND_DICE), "no combo points");
    bench.set_energy(100.0)?;
    bench.cast(SINISTER_STRIKE)?;
    expect_error(bench.cast(SINISTER_STRIKE), "global cooldown");
    bench.advance(1.0)?;
    bench.cast(SPRINT)?;
    bench.advance(1.0)?;
    expect_error(bench.cast(SPRINT), "on cooldown");
    bench.set_target(None)?;
    expect_error(bench.cast(SINISTER_STRIKE), "no attackable target");
    expect_error(bench.cast(12345), "not defined");
    Ok(())
}

// --- Timers ----------------------------------------------------------------------------

#[test]
fn timers_run_in_due_order_on_frames_and_can_be_cancelled() -> BenchResult<()> {
    let bench = Bench::new();
    bench.exec(
        "order = {}
        local function note(label) order[#order + 1] = label end
        C_Timer.After(0.6, function() note('b') end)
        C_Timer.After(0.2, function() note('a') end)
        cancelled = C_Timer.NewTimer(0.3, function() note('cancelled') end)
        cancelled:Cancel()
        ticker = C_Timer.NewTicker(0.25, function(self) note(self == ticker and 'tick' or '?') end, 3)
        C_Timer.After(0, function() note('next frame') end)",
    )?;
    assert!(
        bench.eval::<Vec<String>>("order")?.is_empty(),
        "nothing runs before a frame"
    );
    bench.advance(2.0)?;
    assert_eq!(
        bench.eval::<Vec<String>>("order")?,
        vec!["next frame", "a", "tick", "tick", "b", "tick"]
    );
    assert!(bench.eval::<bool>("cancelled:IsCancelled()")?);
    assert!(
        bench.eval::<bool>("ticker:IsCancelled()")?,
        "a finished ticker is done"
    );
    Ok(())
}

#[test]
fn timer_callbacks_see_the_bench_clock() -> BenchResult<()> {
    let bench = Bench::new();
    bench.set_frame_step(0.1)?;
    let start = bench.now()?;
    bench.exec("C_Timer.After(0.45, function() fired_at = GetTime() end)")?;
    bench.advance(1.0)?;
    let fired_at: f64 = bench.eval("fired_at")?;
    assert!(fired_at >= start + 0.45 && fired_at <= start + 0.55 + 1e-9);
    bench.exec("ticks = 0; endless = C_Timer.NewTicker(0.1, function() ticks = ticks + 1 end)")?;
    bench.advance(1.0)?;
    bench.exec("endless:Cancel()")?;
    bench.advance(1.0)?;
    let ticks: i64 = bench.eval("ticks")?;
    assert!((9..=11).contains(&ticks), "about ten ticks, got {ticks}");
    Ok(())
}

// --- Combat restriction ----------------------------------------------------------------

/// Lua that logs restriction events with lockdown, energy secrecy and restriction state.
const RESTRICTION_LOG: &str = "
log = {}
local function note(label)
    local state = C_RestrictedActions.GetAddOnRestrictionState(0)
    log[#log + 1] = label .. ' lockdown=' .. tostring(InCombatLockdown())
        .. ' secret=' .. tostring(issecretvalue(UnitPower('player', 3))) .. ' state=' .. state
end
local frame = CreateFrame('Frame')
frame:RegisterEvent('PLAYER_REGEN_DISABLED')
frame:RegisterEvent('PLAYER_REGEN_ENABLED')
frame:RegisterEvent('ADDON_RESTRICTION_STATE_CHANGED')
frame:SetScript('OnEvent', function(_, event, kind, state)
    note(kind and (event .. ' ' .. kind .. ' ' .. state) or event)
    if state == Enum.AddOnRestrictionState.Activating then
        C_Timer.After(0, function() note('next frame') end)
    end
end)
";

#[test]
fn combat_restriction_events_come_in_order() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.exec(RESTRICTION_LOG)?;
    bench.enter_combat()?;
    bench.advance(1.0)?;
    bench.leave_combat()?;
    assert_eq!(
        bench.eval::<Vec<String>>("log")?,
        vec![
            "PLAYER_REGEN_DISABLED lockdown=false secret=false state=0",
            "ADDON_RESTRICTION_STATE_CHANGED 0 1 lockdown=true secret=false state=1",
            "next frame lockdown=true secret=true state=2",
            "ADDON_RESTRICTION_STATE_CHANGED 0 0 lockdown=true secret=false state=0",
            "PLAYER_REGEN_ENABLED lockdown=false secret=false state=0",
        ]
    );
    Ok(())
}

#[test]
fn secrecy_switch_turns_secret_values_off() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.set_secrecy(false)?;
    bench.enter_combat()?;
    assert!(bench.eval::<bool>("InCombatLockdown()")?);
    assert!(bench.eval::<bool>("C_RestrictedActions.IsAddOnRestrictionActive(0)")?);
    assert_eq!(bench.eval::<i64>("UnitPower('player', 3)")?, 100);
    bench.set_secrecy(true)?;
    assert!(bench.eval::<bool>("issecretvalue(UnitPower('player', 3))")?);
    Ok(())
}

#[test]
fn combat_log_registration_raises() -> BenchResult<()> {
    let bench = Bench::new();
    expect_error(
        bench.exec("CreateFrame('Frame'):RegisterEvent('COMBAT_LOG_EVENT_UNFILTERED')"),
        "COMBAT_LOG_EVENT_UNFILTERED is not available to addons",
    );
    expect_error(
        bench.exec("CreateFrame('Frame'):RegisterEvent('NOT_AN_EVENT')"),
        "unknown event 'NOT_AN_EVENT'",
    );
    expect_error(bench.fire("NOT_AN_EVENT", ()), "unknown event");
    Ok(())
}

// --- Auras -----------------------------------------------------------------------------

#[test]
fn aura_lookups_return_nil_and_aura_fields_are_secret_in_combat() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.enter_combat()?;
    bench.set_combo_points(2)?;
    bench.cast(SLICE_AND_DICE)?;
    assert!(bench.eval::<bool>("C_Secrets.ShouldSpellAuraBeSecret(5171)")?);
    assert!(bench.eval::<bool>("C_UnitAuras.GetPlayerAuraBySpellID(5171) == nil")?);
    assert!(
        bench.eval::<bool>(
            "C_UnitAuras.GetAuraDataBySpellName('player', 'Slice and Dice') == nil"
        )?
    );
    let secret: Vec<bool> = bench.eval(
        "local aura = C_UnitAuras.GetAuraDataByIndex('player', 1)
        return { issecretvalue(aura.duration), issecretvalue(aura.expirationTime),
            issecretvalue(aura.spellId), issecretvalue(aura.name) }",
    )?;
    assert_eq!(secret, vec![true; 4]);
    bench.leave_combat()?;
    assert!(!bench.eval::<bool>("C_Secrets.ShouldSpellAuraBeSecret(5171)")?);
    let duration: f64 = bench.eval("C_UnitAuras.GetPlayerAuraBySpellID(5171).duration")?;
    assert_close(duration, 12.0);
    Ok(())
}

#[test]
fn target_debuffs_follow_filters_and_target_changes() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.enter_combat()?;
    bench.set_combo_points(1)?;
    bench.cast(RUPTURE)?;
    let by_index = "C_UnitAuras.GetAuraDataByIndex('target', 1, 'HARMFUL|PLAYER')";
    assert!(bench.eval::<bool>(&format!("issecretvalue({by_index}.duration)"))?);
    assert!(bench.eval::<bool>("C_UnitAuras.GetAuraDataByIndex('target', 1) == nil")?);
    assert!(bench.eval::<bool>(&format!("{by_index}.isHarmful ~= nil"))?);
    bench.set_target(Some(&Target::default()))?;
    assert_eq!(bench.aura_remaining(Unit::Target, RUPTURE)?, None);
    bench.set_target(None)?;
    expect_error(bench.apply_aura(Unit::Target, RUPTURE, 5.0), "no target");
    Ok(())
}

#[test]
fn readable_auras_stay_plain_in_combat() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.enter_combat()?;
    bench.cast(SPRINT)?;
    assert!(!bench.eval::<bool>("C_Secrets.ShouldSpellAuraBeSecret(2983)")?);
    assert_eq!(bench.eval::<i64>("C_Secrets.GetSpellAuraSecrecy(2983)")?, 0);
    assert_eq!(bench.eval::<i64>("C_Secrets.GetSpellAuraSecrecy(5171)")?, 2);
    let duration: f64 = bench.eval("C_UnitAuras.GetPlayerAuraBySpellID(2983).duration")?;
    assert_close(duration, 15.0);
    bench.apply_aura(Unit::Player, 13750, 15.0)?;
    assert!(bench.eval::<bool>("C_UnitAuras.GetPlayerAuraBySpellID(13750) == nil")?);
    Ok(())
}

// --- Frames ----------------------------------------------------------------------------

#[test]
fn events_reach_frames_in_registration_order() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.exec(
        "seen = {}
        local function make(label)
            local frame = CreateFrame('Frame')
            frame:SetScript('OnEvent', function(_, event, unit)
                seen[#seen + 1] = label .. ':' .. event .. ':' .. tostring(unit)
            end)
            return frame
        end
        first, second, target_only = make('first'), make('second'), make('target')
        second:RegisterEvent('PLAYER_TARGET_CHANGED')
        first:RegisterEvent('PLAYER_TARGET_CHANGED')
        target_only:RegisterUnitEvent('UNIT_AURA', 'target')",
    )?;
    bench.set_target(None)?;
    bench.exec("second:UnregisterEvent('PLAYER_TARGET_CHANGED')")?;
    bench.exec("second:RegisterEvent('PLAYER_TARGET_CHANGED')")?;
    bench.set_target(Some(&Target::default()))?;
    bench.apply_aura(Unit::Player, 13750, 5.0)?;
    bench.apply_aura(Unit::Target, RUPTURE, 5.0)?;
    bench.exec("target_only:UnregisterAllEvents()")?;
    bench.apply_aura(Unit::Target, RUPTURE, 6.0)?;
    assert_eq!(
        bench.eval::<Vec<String>>("seen")?,
        vec![
            "second:PLAYER_TARGET_CHANGED:nil",
            "first:PLAYER_TARGET_CHANGED:nil",
            "first:PLAYER_TARGET_CHANGED:nil",
            "second:PLAYER_TARGET_CHANGED:nil",
            "target:UNIT_AURA:target",
        ]
    );
    assert!(!bench.eval::<bool>("target_only:IsEventRegistered('UNIT_AURA')")?);
    Ok(())
}

#[test]
fn scripts_hooks_and_on_update_follow_visibility() -> BenchResult<()> {
    let bench = Bench::new();
    bench.exec(
        "calls, updates, elapsed_total = {}, 0, 0
        frame = CreateFrame('Frame', 'NagBenchFrame')
        frame:SetScript('OnUpdate', function(_, elapsed)
            updates = updates + 1
            elapsed_total = elapsed_total + elapsed
        end)
        frame:SetScript('OnHide', function() calls[#calls + 1] = 'hide' end)
        frame:HookScript('OnHide', function() calls[#calls + 1] = 'hooked hide' end)",
    )?;
    bench.advance(1.0)?;
    let (updates, elapsed): (i64, f64) = bench.eval("updates, elapsed_total")?;
    assert_eq!(updates, 30);
    assert_close(elapsed, 1.0);
    bench.exec("frame:Hide(); frame:Hide()")?;
    bench.advance(1.0)?;
    assert_eq!(
        bench.eval::<i64>("updates")?,
        30,
        "hidden frames get no OnUpdate"
    );
    assert_eq!(
        bench.eval::<Vec<String>>("calls")?,
        vec!["hide", "hooked hide"]
    );
    assert!(bench.eval::<bool>("NagBenchFrame == frame and frame:GetName() == 'NagBenchFrame'")?);
    assert!(!bench.eval::<bool>("frame:IsShown()")?);
    assert!(bench.eval::<bool>("frame:GetScript('OnUpdate') ~= nil")?);
    Ok(())
}

#[test]
fn unmocked_frame_features_error() -> BenchResult<()> {
    let bench = Bench::new();
    expect_error(
        bench.exec("CreateFrame('Frame'):SetSize(10, 10)"),
        "SetSize",
    );
    expect_error(
        bench.exec("CreateFrame('Button')"),
        "frame type 'Button' is not mocked",
    );
    expect_error(
        bench.exec("CreateFrame('Frame', nil, nil, 'BackdropTemplate')"),
        "templates are not mocked",
    );
    expect_error(
        bench.exec("CreateFrame('Frame'):SetScript('OnClick', print)"),
        "'OnClick' is not supported",
    );
    expect_error(bench.exec("CreateFrame('Frame').Show()"), "use ':'");
    Ok(())
}

// --- Errors and loading ----------------------------------------------------------------

#[test]
fn lua_errors_surface_with_message_and_traceback() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.load_chunk(
        "Broken",
        "Broken/Core.lua",
        "local function explode()\n    error('boom')\nend\n\
         local frame = CreateFrame('Frame')\n\
         frame:RegisterEvent('PLAYER_TARGET_CHANGED')\n\
         frame:SetScript('OnEvent', function() explode() end)\n",
    )?;
    let message = expect_error(bench.set_target(None), "Broken/Core.lua:2: boom");
    assert!(
        message.contains("stack traceback"),
        "traceback in:\n{message}"
    );
    assert!(
        message.contains("Broken/Core.lua:6"),
        "caller line in:\n{message}"
    );
    expect_error(
        bench.load_chunk("Broken", "Broken/Bad.lua", "if then"),
        "Broken/Bad.lua",
    );
    Ok(())
}

#[test]
fn addon_files_get_name_and_shared_private_table() -> BenchResult<()> {
    let bench = Bench::new();
    bench.load_chunk(
        "Demo",
        "Demo/A.lua",
        "local name, private = ...\nprivate.first = name",
    )?;
    bench.load_chunk(
        "Demo",
        "Demo/B.lua",
        "local _, private = ...\nprivate.second = private.first .. '!'",
    )?;
    let private = bench.addon_table("Demo")?;
    assert_eq!(private.get::<String>("second")?, "Demo!");
    assert!(bench.eval::<bool>("io == nil and require == nil and loadfile == nil")?);
    assert!(bench.eval::<bool>("os.time ~= nil and os.execute == nil")?);
    Ok(())
}

#[test]
fn game_helpers_behave_like_the_client() -> BenchResult<()> {
    let bench = Bench::new();
    assert_eq!(
        bench.eval::<Vec<String>>("{ strsplit(',', 'a,b,,c') }")?,
        vec!["a", "b", "", "c"]
    );
    assert_eq!(
        bench.eval::<(String, String)>("strsplit(' ', 'a b c', 2)")?,
        ("a".into(), "b c".into())
    );
    assert_eq!(bench.eval::<String>("strtrim('  x y \\n')")?, "x y");
    assert_eq!(bench.eval::<String>("strtrim('--hi--', '-')")?, "hi");
    assert!(bench.eval::<bool>("next(wipe({ 1, 2, a = 3 })) == nil")?);
    assert_eq!(
        bench.eval::<i64>("local t = {} tinsert(t, 4) tinsert(t, 5) return tremove(t, 1)")?,
        4
    );
    assert_eq!(bench.eval::<String>("format('%d/%s', 3, 'x')")?, "3/x");
    assert_eq!(
        bench.eval::<(i64, i64)>("Enum.PowerType.Energy, Enum.PowerType.ComboPoints")?,
        (3, 4)
    );
    assert!(bench.eval::<bool>("type(SlashCmdList) == 'table'")?);
    Ok(())
}

// --- Fixtures and the proof test -------------------------------------------------------

/// A short fight: regen out of combat, enter combat, a cast, more regen, leave combat.
fn fight(bench: &Bench) -> BenchResult<()> {
    bench.set_energy(20.0)?;
    bench.advance(1.0)?;
    bench.enter_combat()?;
    bench.advance(3.0)?;
    bench.cast(SINISTER_STRIKE)?;
    bench.advance(2.0)?;
    bench.leave_combat()?;
    bench.advance(1.0)
}

#[test]
fn guarded_fixture_runs_cleanly_through_a_fight() -> BenchResult<()> {
    let bench = rogue_bench()?;
    bench.load_addon(fixture("GuardedEnergy"))?;
    assert_eq!(bench.printed()?, vec!["GuardedEnergy loaded"]);
    fight(&bench)?;
    let private = bench.addon_table("GuardedEnergy")?;
    let readings: i64 = private.get("readings")?;
    let hidden: i64 = private.get("hidden")?;
    let below: i64 = private.get("below")?;
    let at_or_above: i64 = private.get("at_or_above")?;
    assert!(hidden > 0, "energy was secret in combat");
    // The plain branch compared: 20..30 before the fight, 40+ after it.
    assert!(
        below > 0 && at_or_above > 0,
        "below {below}, at or above {at_or_above}"
    );
    assert_eq!(
        readings,
        hidden + below + at_or_above,
        "every reading took a branch"
    );
    // The fight ends out of combat at 50.33 energy: the last decision is "ready".
    assert_eq!(private.get::<i64>("last_plain")?, 50);
    assert!(private.get::<bool>("ready")?);
    Ok(())
}

/// The `file:line:` prefix Lua gives errors on the line of `fixture_file` marked with
/// `marker`.
fn marked_location(fixture_file: &str, marker: &str) -> String {
    let path = fixture(fixture_file);
    let source = std::fs::read_to_string(&path).expect("the fixture is readable");
    let line = source
        .lines()
        .position(|line| line.contains(marker))
        .unwrap_or_else(|| panic!("no {marker:?} in {}", path.display()));
    format!("{fixture_file}:{}:", line + 1)
}

#[test]
fn proof_the_bench_catches_an_unguarded_comparison() -> BenchResult<()> {
    // Without secrets the buggy addon runs: the bug is invisible to a plain Lua test.
    let plain = rogue_bench()?;
    plain.set_secrecy(false)?;
    plain.load_addon(fixture("UnguardedEnergy"))?;
    fight(&plain)?;
    assert!(plain.addon_table("UnguardedEnergy")?.get::<bool>("ready")?);

    // With secrets the same code throws in combat, at the marked comparison line.
    let secret = rogue_bench()?;
    secret.load_addon(fixture("UnguardedEnergy"))?;
    let location = marked_location(
        "UnguardedEnergy/UnguardedEnergy.lua",
        "-- bench: unguarded comparison",
    );
    let message = expect_error(fight(&secret), &location);
    assert!(message.contains("attempt to compare"), "{message}");
    Ok(())
}

#[test]
fn load_addon_rejects_missing_and_non_lua_files() -> std::io::Result<()> {
    let bench = Bench::new();
    expect_error(bench.load_addon(fixture("Missing")), "cannot read");
    let folder = std::env::temp_dir()
        .join(format!("nag-bench-{}", std::process::id()))
        .join("XmlAddon");
    std::fs::create_dir_all(&folder)?;
    std::fs::write(
        folder.join("XmlAddon.toc"),
        "## Interface: 16001\nFrames.xml\n",
    )?;
    expect_error(bench.load_addon(&folder), "only .lua files");
    std::fs::remove_dir_all(folder.parent().expect("temp folder"))
}
