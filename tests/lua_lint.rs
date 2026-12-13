//! Game-API boundary lint: every rule and escape route fires on inline Lua
//! outside a boundary file and stays quiet inside one; readable APIs and
//! existence guards pass; the marker is read from real line comments; the
//! directory walk skips what it should; the committed NagProbe passes;
//! `nag lint` prints findings and sets its exit code.

use std::path::{Path, PathBuf};
use std::process::Command;

use nag::lua_lint::{
    BOUNDARY_MARKER, Finding, LintError, SKIPPED_DIRECTORIES, lint_paths, lint_source,
};

/// Lints `source` as a non-boundary file.
fn lint(source: &str) -> Vec<Finding> {
    lint_source("snippet.lua", source)
}

/// Lints `source` with the boundary marker prepended.
fn lint_as_boundary(source: &str) -> Vec<Finding> {
    lint_source("boundary.lua", &format!("{BOUNDARY_MARKER}\n{source}"))
}

/// Asserts exactly one finding, on `line`, whose message contains every
/// part of `expected`.
fn assert_single(findings: &[Finding], line: usize, expected: &[&str]) {
    assert_eq!(findings.len(), 1, "findings: {findings:#?}");
    assert_eq!(findings[0].line, line, "finding: {:?}", findings[0]);
    for part in expected {
        assert!(
            findings[0].message.contains(part),
            "{:?} lacks {part:?}",
            findings[0].message
        );
    }
}

/// Asserts one finding per entry of `expected`, in order: its line and the
/// parts its message contains.
fn assert_findings(findings: &[Finding], expected: &[(usize, &[&str])]) {
    assert_eq!(findings.len(), expected.len(), "findings: {findings:#?}");
    for (finding, (line, parts)) in findings.iter().zip(expected) {
        assert_eq!(finding.line, *line, "finding: {finding:?}");
        for part in *parts {
            assert!(
                finding.message.contains(part),
                "{:?} lacks {part:?}",
                finding.message
            );
        }
    }
}

/// The repository root.
fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// A fresh empty scratch directory for one test.
fn scratch_dir(test_name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("nag-lua-lint-{}-{test_name}", std::process::id()));
    if directory.exists() {
        std::fs::remove_dir_all(&directory).expect("clear scratch directory");
    }
    std::fs::create_dir_all(&directory).expect("create scratch directory");
    directory
}

/// One snippet per rule, with the line and message parts its finding has.
const RULE_CASES: &[(&str, &str, &[&str])] = &[
    (
        "global call",
        "local energy = UnitPower(\"player\", 3)",
        &["call to", "`UnitPower`"],
    ),
    (
        "namespaced call",
        "local info = C_Spell.GetSpellCooldown(1752)",
        &["call to", "`C_Spell.GetSpellCooldown`"],
    ),
    (
        "call then field",
        "local active = C_Spell.GetSpellCooldown(1752).isActive",
        &["call to", "`C_Spell.GetSpellCooldown`"],
    ),
    (
        "existence check",
        "if C_UnitAuras.GetAuraDataByIndex then end",
        &["reference to"],
    ),
    (
        "plain reference",
        "local readPower = UnitPower",
        &["reference to", "`UnitPower`"],
    ),
    (
        "function alias",
        "local getCooldown = C_Spell.GetSpellCooldown",
        &["reference to", "`C_Spell.GetSpellCooldown`"],
    ),
    (
        "passed as value",
        "pcall(GetPowerRegen)",
        &["reference to", "`GetPowerRegen`"],
    ),
    (
        "table value",
        "local api = { read = UnitHealth }",
        &["reference to", "`UnitHealth`"],
    ),
    (
        "_G dot",
        "_G.UnitPower(\"player\")",
        &["_G access to", "`UnitPower`"],
    ),
    (
        "_G brackets",
        "local f = _G[\"GetComboPoints\"]",
        &["_G access to", "`GetComboPoints`"],
    ),
    (
        "_G namespace",
        "_G.C_Spell.GetSpellCooldown(1752)",
        &["_G access to", "`C_Spell.GetSpellCooldown`"],
    ),
    (
        "_G brackets namespace",
        "local f = _G[\"C_UnitAuras\"][\"GetAuraDataByIndex\"]",
        &["_G access to", "`C_UnitAuras.GetAuraDataByIndex`"],
    ),
    (
        "legacy UnitAura",
        "UnitAura(\"player\", 1, \"HELPFUL\")",
        &["call to", "`UnitAura`"],
    ),
    (
        "legacy UnitBuff",
        "UnitBuff(\"player\", 1)",
        &["call to", "`UnitBuff`"],
    ),
    (
        "legacy UnitDebuff",
        "UnitDebuff(\"target\", 1)",
        &["call to", "`UnitDebuff`"],
    ),
    (
        "legacy GetSpellCooldown",
        "GetSpellCooldown(1752)",
        &["call to", "`GetSpellCooldown`"],
    ),
];

#[test]
fn each_rule_fires_outside_a_boundary_file() {
    for (name, source, expected) in RULE_CASES {
        let findings = lint(&format!("{source}\n"));
        assert_eq!(findings.len(), 1, "{name}: {findings:#?}");
        for part in *expected {
            assert!(
                findings[0].message.contains(part),
                "{name}: {:?}",
                findings[0].message
            );
        }
    }
}

#[test]
fn each_rule_passes_in_a_boundary_file() {
    for (name, source, _) in RULE_CASES {
        let findings = lint_as_boundary(&format!("{source}\n"));
        assert!(findings.is_empty(), "{name}: {findings:#?}");
    }
}

#[test]
fn findings_point_at_line_and_column() {
    let source = "local x = 1\n\n    local energy = UnitPower(\"player\", 3)\n";
    let finding = &lint(source)[0];
    assert_eq!(
        (finding.label.as_str(), finding.line, finding.column),
        ("snippet.lua", 3, 20)
    );
}

/// Message part of every escape-route finding.
const ESCAPE: &str = "escape route around the game-API boundary";

#[test]
fn namespace_alias_is_caught() {
    let findings = lint("local Spell = C_Spell\nlocal info = Spell.GetSpellCooldown(1752)\n");
    assert_findings(
        &findings,
        &[
            (1, &["namespace `C_Spell`", ESCAPE]),
            (
                2,
                &[
                    "call to",
                    "`C_Spell.GetSpellCooldown`",
                    "through alias `Spell`",
                ],
            ),
        ],
    );
}

#[test]
fn global_table_alias_is_caught() {
    let findings = lint("local G = _G\nlocal health = G.UnitHealth(\"target\")\n");
    assert_findings(
        &findings,
        &[
            (1, &["`_G` used as a value", ESCAPE]),
            (2, &["_G access to", "`UnitHealth`", "through alias `G`"]),
        ],
    );
}

#[test]
fn namespace_alias_through_global_table_is_caught() {
    let findings =
        lint("Auras = _G.C_UnitAuras\nlocal aura = Auras.GetAuraDataByIndex(\"player\", 1)\n");
    assert_findings(
        &findings,
        &[
            (1, &["namespace `C_UnitAuras`", ESCAPE]),
            (
                2,
                &[
                    "call to",
                    "`C_UnitAuras.GetAuraDataByIndex`",
                    "through alias `Auras`",
                ],
            ),
        ],
    );
}

#[test]
fn alias_through_or_and_is_caught() {
    for source in [
        "local S = C_Spell or {}\nS.GetSpellCooldown(1)\n",
        "local S = {} or C_Spell\nS.GetSpellCooldown(1)\n",
        "local S = ok and (C_Spell) or nil\nS.GetSpellCooldown(1)\n",
    ] {
        let findings = lint(source);
        let last = findings.last().expect("a finding");
        assert_eq!(last.line, 2, "{source}: {findings:#?}");
        assert!(
            last.message.contains("through alias `S`"),
            "{source}: {findings:#?}"
        );
    }
}

#[test]
fn alias_through_parentheses_is_caught() {
    let findings = lint("local E = (_G)\nE.UnitPower(\"player\")\n");
    assert_findings(
        &findings,
        &[
            (1, &["`_G` used as a value", ESCAPE]),
            (2, &["_G access to", "`UnitPower`", "through alias `E`"]),
        ],
    );
}

#[test]
fn parenthesised_prefixes_are_one_finding() {
    let cases: &[(&str, &[&str])] = &[
        (
            "local e = (_G).UnitPower(\"player\")",
            &["_G access to", "`UnitPower`"],
        ),
        (
            "local i = (C_Spell).GetSpellCooldown(1)",
            &["call to", "`C_Spell.GetSpellCooldown`"],
        ),
        (
            "local i = ((C_Spell)).GetSpellCooldown(1)",
            &["call to", "`C_Spell.GetSpellCooldown`"],
        ),
        (
            "local i = (C_Spell.GetSpellCooldown)(1)",
            &["`C_Spell.GetSpellCooldown`"],
        ),
        (
            "local i = (_G.C_Spell).GetSpellCooldown(1)",
            &["_G access to", "`C_Spell.GetSpellCooldown`"],
        ),
    ];
    for (source, parts) in cases {
        assert_findings(&lint(source), &[(1, parts)]);
    }
}

/// Escape routes around the boundary, with the message part each finding has.
const ESCAPE_CASES: &[(&str, &str)] = &[
    ("getfenv(0).UnitPower(\"player\")", "`getfenv`"),
    ("local env = getfenv", "`getfenv`"),
    ("setfenv(1, {})", "`setfenv`"),
    ("_G.getfenv(0)", "`getfenv`"),
    ("rawget(_G, \"UnitPower\")", "`_G` used as a value"),
    (
        "local k = \"UnitPower\"\nlocal f = _G[k]",
        "`_G` used as a value",
    ),
    ("f(_G)", "`_G` used as a value"),
    ("M.api = _G", "`_G` used as a value"),
    ("setmetatable({}, { __index = _G })", "`_G` used as a value"),
    ("local t = { _G }", "`_G` used as a value"),
    ("_G(1)", "`_G` used as a value"),
    ("local t = { C_Spell = C_Spell }", "namespace `C_Spell`"),
    ("local S = C_Spell", "namespace `C_Spell`"),
    ("local C_UnitAuras = C_UnitAuras", "namespace `C_UnitAuras`"),
    ("pass(C_UnitAuras)", "namespace `C_UnitAuras`"),
    ("local f = C_Spell[name]", "namespace `C_Spell`"),
    ("local t = _G.C_Spell", "namespace `C_Spell`"),
    ("local t = _G[\"C_Spell\"]", "namespace `C_Spell`"),
    ("C_Spell:GetSpellCooldown(1)", "namespace `C_Spell`"),
    ("local S = C_Spell or {}", "namespace `C_Spell`"),
];

#[test]
fn each_escape_route_fires_outside_a_boundary_file() {
    for (source, subject) in ESCAPE_CASES {
        let findings = lint(&format!("{source}\n"));
        assert_eq!(findings.len(), 1, "{source}: {findings:#?}");
        let message = &findings[0].message;
        assert!(
            message.contains(subject) && message.contains(ESCAPE),
            "{source}: {message}"
        );
    }
}

#[test]
fn each_escape_route_passes_in_a_boundary_file() {
    for (source, _) in ESCAPE_CASES {
        let findings = lint_as_boundary(&format!("{source}\n"));
        assert!(findings.is_empty(), "{source}: {findings:#?}");
    }
}

#[test]
fn readable_apis_and_plain_global_access_pass() {
    let source = r#"
local usable, noPower = C_Spell.IsSpellUsable(1752)
local costs = C_Spell.GetSpellPowerCost(1752)
local alsoUsable = (C_Spell).IsSpellUsable(1752)
local viaGlobal = _G.C_Spell.IsSpellUsable(1752)
local now = GetTime()
local name = "UnitPower"
local record = { UnitPower = 1 }
local field = record.UnitPower
local Timer = C_Timer
local timer = Timer.After(0, function() end)
local secret = issecretvalue(now)
_G.SLASH_NAG1 = "/nag"
local saved = _G["NagDB"]
"#;
    let findings = lint(source);
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn existence_guards_on_namespaces_pass() {
    let source = r#"
if C_Spell and C_Spell.IsSpellUsable then end
if not C_UnitAuras then return end
if C_UnitAuras then elseif C_Spell then end
while not C_Spell do end
repeat until C_Spell
local cost = C_Spell and C_Spell.GetSpellPowerCost(1752)
if _G.C_Spell then end
"#;
    let findings = lint(source);
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn namespace_value_after_a_guard_is_still_reported() {
    // Only the guard is exempt; the right operand of `and` flows on.
    let findings = lint("local S = C_Spell and C_Spell\n");
    assert_findings(&findings, &[(1, &["namespace `C_Spell`", ESCAPE])]);
}

#[test]
fn marker_inside_a_leading_block_comment_does_not_count() {
    let source = "--[[\n-- nag: game-api-boundary\n]]\nlocal e = UnitPower(\"player\")\n";
    assert_findings(&lint(source), &[(4, &["`UnitPower`"])]);
}

#[test]
fn marker_after_a_leading_block_comment_counts() {
    let source = "--[[ header ]]\n-- nag: game-api-boundary\nlocal e = UnitPower(\"player\")\n";
    assert!(lint(source).is_empty());
}

#[test]
fn marker_after_code_does_not_make_a_boundary() {
    let findings = lint(&format!(
        "local x = 1\n{BOUNDARY_MARKER}\nlocal e = UnitPower(\"player\")\n"
    ));
    assert_single(&findings, 3, &["`UnitPower`"]);
}

#[test]
fn shadowing_local_is_still_reported() {
    // The lint ignores scope on purpose; a local named like a listed API
    // must be renamed.
    let findings = lint("local UnitPower = 1\nprint(UnitPower)\n");
    assert_single(&findings, 2, &["reference to", "`UnitPower`"]);
}

#[test]
fn parse_errors_are_reported_with_a_line() {
    let findings = lint("local ok = true\nlocal = 1\n");
    assert!(!findings.is_empty());
    assert_eq!(findings[0].line, 2);
    assert!(
        findings
            .iter()
            .all(|finding| finding.message.starts_with("parse error:"))
    );
}

#[test]
fn nag_probe_passes_as_committed() {
    let probe = repo_root().join("tools/NagProbe/NagProbe.lua");
    let findings = lint_paths(&[probe]).expect("lint NagProbe");
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn nag_probe_without_its_marker_is_reported() {
    let probe = std::fs::read_to_string(repo_root().join("tools/NagProbe/NagProbe.lua"))
        .expect("read NagProbe");
    let unmarked = probe.replace(BOUNDARY_MARKER, "-- (marker removed)");
    assert!(!lint(&unmarked).is_empty());
}

#[test]
fn missing_path_is_an_error() {
    let missing = repo_root().join("no/such/file.lua");
    assert!(matches!(
        lint_paths(&[missing]),
        Err(LintError::MissingPath(_))
    ));
}

#[test]
fn directories_are_searched_for_lua_files() {
    let directory = scratch_dir("directories");
    std::fs::create_dir_all(directory.join("nested")).expect("create nested directory");
    let bad = "local e = UnitPower(\"player\")\n";
    std::fs::write(directory.join("nested/bad.lua"), bad).expect("write bad.lua");
    std::fs::write(directory.join("notes.txt"), bad).expect("write notes.txt");
    std::fs::write(directory.join("good.lua"), "local t = GetTime()\n").expect("write good.lua");
    let findings = lint_paths(&[&directory]).expect("lint directory");
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(
        findings[0].label.ends_with("bad.lua"),
        "{}",
        findings[0].label
    );
    std::fs::remove_dir_all(&directory).expect("remove scratch directory");
}

#[test]
fn cli_is_silent_and_succeeds_on_clean_files() {
    let output = Command::new(env!("CARGO_BIN_EXE_nag"))
        .args(["lint", "."])
        .current_dir(repo_root())
        .output()
        .expect("run nag lint");
    assert!(output.status.success(), "{output:?}");
    assert!(
        output.stdout.is_empty() && output.stderr.is_empty(),
        "{output:?}"
    );
}

#[test]
fn cli_prints_findings_and_fails() {
    let directory = scratch_dir("cli");
    let file = directory.join("bad.lua");
    std::fs::write(&file, "local energy = UnitPower(\"player\", 3)\n").expect("write bad.lua");
    let output = Command::new(env!("CARGO_BIN_EXE_nag"))
        .arg("lint")
        .arg(&file)
        .output()
        .expect("run nag lint");
    assert!(!output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("utf-8 output");
    let expected_start = format!("{}:1:16: call to", file.display());
    assert!(stdout.starts_with(&expected_start), "{stdout}");
    std::fs::remove_dir_all(&directory).expect("remove scratch directory");
}

#[test]
fn cli_fails_on_a_missing_path() {
    let output = Command::new(env!("CARGO_BIN_EXE_nag"))
        .args(["lint", "no/such/dir"])
        .current_dir(repo_root())
        .output()
        .expect("run nag lint");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("no such file or directory"));
}

#[test]
fn directory_walk_skips_build_test_reference_and_hidden_directories() {
    let directory = scratch_dir("skips");
    let bad = "local e = UnitPower(\"player\")\n";
    let skipped = [
        "target",
        "reference",
        "tests",
        ".git",
        ".claude",
        ".hidden",
        "src/tests",
    ];
    let linted = ["dist", "addon", "src"];
    for subdirectory in skipped.iter().chain(&linted) {
        std::fs::create_dir_all(directory.join(subdirectory)).expect("create directory");
        std::fs::write(directory.join(subdirectory).join("bad.lua"), bad).expect("write bad.lua");
    }
    let findings = lint_paths(&[&directory]).expect("lint directory");
    let mut labels: Vec<String> = findings
        .iter()
        .map(|finding| {
            let path = Path::new(&finding.label);
            let parent = path.parent().expect("parent").file_name().expect("name");
            parent.to_string_lossy().into_owned()
        })
        .collect();
    labels.sort();
    assert_eq!(labels, ["addon", "dist", "src"]);
    std::fs::remove_dir_all(&directory).expect("remove scratch directory");
}

#[test]
fn explicit_paths_in_skipped_directories_are_linted() {
    let directory = scratch_dir("explicit");
    let bad = "local e = UnitPower(\"player\")\n";
    for subdirectory in ["tests", ".hidden"] {
        std::fs::create_dir_all(directory.join(subdirectory)).expect("create directory");
        std::fs::write(directory.join(subdirectory).join("bad.lua"), bad).expect("write bad.lua");
    }
    let file = directory.join("tests/bad.lua");
    assert_eq!(lint_paths(&[&file]).expect("lint file").len(), 1);
    let hidden_root = directory.join(".hidden");
    assert_eq!(
        lint_paths(&[&hidden_root]).expect("lint directory").len(),
        1
    );
    std::fs::remove_dir_all(&directory).expect("remove scratch directory");
}

/// Creates a directory symbolic link. On Windows without the symlink
/// privilege it falls back to a junction, which Rust also reports as a
/// symbolic link. Returns false if neither can be made.
fn try_symlink_dir(target: &Path, link: &Path) -> bool {
    #[cfg(unix)]
    let created = std::os::unix::fs::symlink(target, link).is_ok();
    #[cfg(windows)]
    let created = std::os::windows::fs::symlink_dir(target, link).is_ok()
        || Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(link)
            .arg(target)
            .output()
            .is_ok_and(|output| output.status.success());
    if !created {
        eprintln!("skipping the symlink part: cannot create a directory link");
    }
    created
}

#[test]
fn directory_walk_skips_symlinks_and_survives_a_loop() {
    let directory = scratch_dir("symlinks");
    std::fs::create_dir_all(directory.join("real")).expect("create directory");
    let bad = "local e = UnitPower(\"player\")\n";
    std::fs::write(directory.join("real/bad.lua"), bad).expect("write bad.lua");
    if try_symlink_dir(&directory, &directory.join("real").join("loop")) {
        let findings = lint_paths(&[&directory]).expect("lint directory");
        assert_eq!(findings.len(), 1, "{findings:#?}");
    }
    std::fs::remove_dir_all(&directory).expect("remove scratch directory");
}

#[test]
fn cli_help_lists_the_skipped_directories() {
    let output = Command::new(env!("CARGO_BIN_EXE_nag"))
        .arg("--help")
        .output()
        .expect("run nag --help");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("utf-8 output");
    for name in SKIPPED_DIRECTORIES {
        assert!(stdout.contains(name), "{name} missing from {stdout}");
    }
    assert!(stdout.contains("hidden directories") && stdout.contains("symbolic links"));
}
