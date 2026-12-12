//! Parses the real rogue SIML export and checks what the parser read from it.

use nag::siml::ast::{
    Action, AuraField, AuraUnit, CompareOp, Document, Expr, Query, SpellKind, SpellRef, TalentRef,
};
use nag::siml::parse_document;

const ROGUE: &str = include_str!("../rotations/rogue/subtlety_death_mark.siml");

fn rogue() -> Document {
    parse_document(ROGUE).expect("the rogue export parses")
}

fn spell(name: &str) -> SpellRef {
    SpellRef {
        kind: SpellKind::Spell,
        name: name.into(),
        spell_id: None,
    }
}

#[test]
fn reads_headers_and_block_sizes() {
    let document = rogue();
    assert_eq!(document.version, 1);
    assert_eq!(document.spec, "rogue");
    assert_eq!(document.variables.len(), 27);
    assert_eq!(document.prepull.len(), 3);
    assert_eq!(document.priority.len(), 29);
    let names: Vec<&str> = document
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(names, ["Maintain Expose", "Energy Pooling Checks"]);
}

#[test]
fn finds_user_toggles() {
    let document = rogue();
    let toggles: Vec<(&str, bool)> = document
        .variables
        .iter()
        .filter_map(|variable| Some((variable.key.as_str(), variable.toggle_default()?)))
        .collect();
    assert_eq!(
        toggles,
        [
            ("use_backstab", false),
            ("start_in_stealth", false),
            ("use_ambush_opener", false),
            ("use_expose_armor", false),
            ("use_vanish_for_damage", true),
            ("use_ambush_with_ghostly", false),
            ("prio_slice_and_dice", false),
        ]
    );
}

#[test]
fn reads_prepull_times() {
    let offsets: Vec<f64> = rogue()
        .prepull
        .iter()
        .map(|prepull| prepull.offset_seconds)
        .collect();
    assert_eq!(offsets, [-3.0, -2.0, -1.0]);
}

#[test]
fn reads_death_mark_entry_with_spell_id_free_name() {
    let document = rogue();
    let entry = document
        .priority
        .iter()
        .find(|entry| matches!(&entry.action, Action::Cast(target) if target.name == "death_mark"))
        .expect("death mark is in the priority list");
    assert_eq!(
        entry.condition,
        Some(Expr::Compare(
            Box::new(Expr::Query(Query::CurrentComboPoints)),
            CompareOp::GreaterOrEqual,
            Box::new(Expr::Number(4.0)),
        ))
    );
}

#[test]
fn reads_talent_ranks_and_spell_id_suffixes() {
    let document = rogue();
    let boot_knife = document
        .variable("boot_knife_known")
        .expect("variable exists");
    let first_rank = Query::TalentKnown(TalentRef::Rank {
        spell_id: 1_329_286,
        rank: 5,
    });
    assert!(contains_query(&boot_knife.value, &first_rank));

    let ghostly = document
        .variable("vanish_ghostly_missed")
        .expect("variable exists");
    let buff = Query::Aura {
        unit: AuraUnit::Player,
        spell: SpellRef {
            spell_id: Some(1_329_326),
            ..spell("ghostly_strike")
        },
        field: AuraField::IsActive {
            include_reaction_time: true,
        },
    };
    assert!(contains_query(&ghostly.value, &buff));
}

#[test]
fn reads_energy_pooling_sequence() {
    let document = rogue();
    let pooling = document
        .group("Energy Pooling Checks")
        .expect("group exists");
    let Action::StrictSequence(steps) = &pooling.entries[0].action else {
        panic!("expected a strict_sequence");
    };
    assert!(matches!(steps.as_slice(), [Action::WaitUntil(_)]));
    assert_eq!(
        pooling.entries[0].condition,
        Some(Expr::Variable("gnome_eureka_should_cast".into()))
    );
}

#[test]
fn reads_items_and_generic_slots() {
    let casts: Vec<SpellRef> = rogue()
        .priority
        .iter()
        .filter_map(|entry| match &entry.action {
            Action::Cast(target) if target.kind != SpellKind::Spell => Some(target.clone()),
            _ => None,
        })
        .collect();
    let names: Vec<(SpellKind, &str)> = casts
        .iter()
        .map(|target| (target.kind, target.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            (SpellKind::Other, "offensive_potion"),
            (SpellKind::Item, "thistle_tea")
        ]
    );
}

#[test]
fn reports_errors_with_line_numbers() {
    let broken = ROGUE.replace("dot(rupture).is_active", "dot(rupture).is_ticking");
    let error = parse_document(&broken).expect_err("unknown field is rejected");
    let first_use = ROGUE
        .lines()
        .position(|line| line.contains("dot(rupture).is_active"))
        .expect("the export uses dot(rupture).is_active")
        + 1;
    assert_eq!(error.line, first_use);
    assert!(error.message.contains("is_ticking"), "{}", error.message);
}

#[test]
fn reports_unknown_variables_and_groups() {
    let unknown_variable = ROGUE.replace("if $use_expose_armor", "if $use_expose_armour");
    let error = parse_document(&unknown_variable).expect_err("unknown variable is rejected");
    assert!(
        error.message.contains("use_expose_armour"),
        "{}",
        error.message
    );

    let unknown_group = ROGUE.replace("group \"Maintain Expose\" if", "group \"Keep Expose\" if");
    let error = parse_document(&unknown_group).expect_err("unknown group is rejected");
    assert!(error.message.contains("Keep Expose"), "{}", error.message);
}

/// Whether `query` appears anywhere inside `expr`.
fn contains_query(expr: &Expr, query: &Query) -> bool {
    match expr {
        Expr::Query(found) => found == query,
        Expr::Not(inner) => contains_query(inner, query),
        Expr::And(left, right)
        | Expr::Or(left, right)
        | Expr::Add(left, right)
        | Expr::Compare(left, _, right) => {
            contains_query(left, query) || contains_query(right, query)
        }
        _ => false,
    }
}
