//! Parts on a sheet file that is placed more than once carry one designator
//! per placement. That is ordinary KiCad data: every lookup accepts any of the
//! names, shared edits keep them all, and a rename reaches only the placement
//! it was asked for.

use crate::mcp::error::extract_error_kind;
use crate::mcp::protocol::{CallToolResult, ToolContent};
use crate::tools::{ServerConfig, ToolContext};
use konnect_sexp::schematic::{extract_symbol_instances, SymbolInstance};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const PATH_A: &str = "/10000000-0000-4000-8000-000000000001/20000000-0000-4000-8000-00000000000a";
const PATH_B: &str = "/10000000-0000-4000-8000-000000000001/20000000-0000-4000-8000-00000000000b";
const CAP: &str = "30000000-0000-4000-8000-000000000001";
const AMP_1: &str = "30000000-0000-4000-8000-000000000002";
const AMP_2: &str = "30000000-0000-4000-8000-000000000003";

fn placed(lib: &str, uuid: &str, unit: u32, at: (f64, f64), names: [&str; 2]) -> String {
    let (x, y) = at;
    let [a, b] = names;
    format!(
        r#"	(symbol
		(lib_id "{lib}")
		(at {x} {y} 0)
		(unit {unit})
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(dnp no)
		(uuid "{uuid}")
		(property "Reference" "{a}"
			(at {x} {y} 0)
			(effects (font (size 1.27 1.27)))
		)
		(property "Value" "OLD"
			(at {x} {y} 0)
			(effects (font (size 1.27 1.27)))
		)
		(property "Footprint" ""
			(at {x} {y} 0)
			(effects (font (size 1.27 1.27)))
		)
		(property "Datasheet" ""
			(at {x} {y} 0)
			(effects (font (size 1.27 1.27)))
		)
		(property "LCSC" "C1"
			(at {x} {y} 0)
			(effects (font (size 1.27 1.27)))
		)
		(instances
			(project "demo"
				(path "{PATH_A}"
					(reference "{a}")
					(unit {unit})
				)
				(path "{PATH_B}"
					(reference "{b}")
					(unit {unit})
				)
			)
		)
	)
"#
    )
}

fn library(name: &str, units: &[&[(&str, f64)]]) -> String {
    let short = name.split(':').nth(1).unwrap();
    let mut out = format!(
        "\t\t(symbol \"{name}\"\n\t\t\t(exclude_from_sim no)\n\t\t\t(in_bom yes)\n\t\t\t(on_board yes)\n"
    );
    for (index, pins) in units.iter().enumerate() {
        out += &format!("\t\t\t(symbol \"{short}_{}_1\"\n", index + 1);
        for (number, y) in *pins {
            out += &format!(
                "\t\t\t\t(pin passive line (at 0 {y} 0) (length 0) \
                 (name \"P{number}\" (effects (font (size 1.27 1.27)))) \
                 (number \"{number}\" (effects (font (size 1.27 1.27)))))\n"
            );
        }
        out += "\t\t\t)\n";
    }
    out + "\t\t)\n"
}

fn child(symbols: &[String]) -> String {
    format!(
        "(kicad_sch\n\t(version 20260306)\n\t(generator \"eeschema\")\n\t(uuid \"40000000-0000-4000-8000-000000000001\")\n\t(paper \"A4\")\n\t(lib_symbols\n{}{}{}\t)\n{})\n",
        library("Test:CAP", &[&[("1", 3.81), ("2", -3.81)]]),
        library("Test:CAP_NEW", &[&[("1", 3.81), ("2", -3.81)]]),
        library("Test:AMP", &[&[("1", 2.54), ("2", -2.54)], &[("3", 2.54), ("4", -2.54)]]),
        symbols.concat()
    )
}

fn default_symbols() -> Vec<String> {
    vec![
        placed("Test:CAP", CAP, 1, (50.8, 50.8), ["C294", "C295"]),
        placed("Test:AMP", AMP_1, 1, (76.2, 50.8), ["U149", "U155"]),
        placed("Test:AMP", AMP_2, 2, (101.6, 50.8), ["U149", "U155"]),
    ]
}

/// A project whose root places `child.kicad_sch` twice.
fn project(symbols: &[String]) -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let sheet = |uuid: &str, name: &str, y: f64, page: u32| {
        format!(
            "\t(sheet\n\t\t(at 50.8 {y})\n\t\t(size 25.4 12.7)\n\t\t(stroke (width 0) (type solid))\n\t\t(fill (color 0 0 0 0))\n\t\t(uuid \"{uuid}\")\n\t\t(property \"Sheetname\" \"{name}\" (at 50.8 {y} 0) (effects (font (size 1.27 1.27))))\n\t\t(property \"Sheetfile\" \"child.kicad_sch\" (at 50.8 {y} 0) (effects (font (size 1.27 1.27))))\n\t\t(instances (project \"demo\" (path \"/10000000-0000-4000-8000-000000000001\" (page \"{page}\"))))\n\t)\n"
        )
    };
    std::fs::write(
        directory.path().join("demo.kicad_sch"),
        format!(
            "(kicad_sch\n\t(version 20260306)\n\t(generator \"eeschema\")\n\t(uuid \"10000000-0000-4000-8000-000000000001\")\n\t(paper \"A4\")\n\t(lib_symbols)\n{}{}\t(sheet_instances (path \"/\" (page \"1\")))\n)\n",
            sheet("20000000-0000-4000-8000-00000000000a", "left", 50.8, 2),
            sheet("20000000-0000-4000-8000-00000000000b", "right", 76.2, 3),
        ),
    )
    .unwrap();
    std::fs::write(directory.path().join("demo.kicad_pro"), "{}").unwrap();
    let path = directory.path().join("child.kicad_sch");
    std::fs::write(&path, child(symbols)).unwrap();
    (directory, path)
}

async fn call(tool: &str, path: &Path, mut args: Value) -> CallToolResult {
    args["schematic"] = json!(path);
    let context = Arc::new(ToolContext::new(
        ServerConfig {
            kicad_cli: String::new(),
            kicad_binary: String::new(),
            ipc_address: String::new(),
            project_dir: None,
            jlcpcb_db_path: None,
            auto_load_toolsets: false,
            eager_toolsets: false,
        },
        Arc::new(crate::router::ToolRouter::new()),
    ));
    let definition = [
        super::sch_components::tools(),
        super::sch_batch::tools(),
        super::sch_wiring::tools(),
        super::sch_analysis::tools(),
    ]
    .into_iter()
    .flatten()
    .find(|definition| definition.name == tool)
    .unwrap_or_else(|| panic!("no tool {tool}"));
    (definition.handler)(&args, context).await.unwrap()
}

fn text(result: &CallToolResult) -> &str {
    match result.content.first() {
        Some(ToolContent::Text { text }) => text,
        other => panic!("expected text, got {other:?}"),
    }
}

async fn ok(tool: &str, path: &Path, args: Value) -> Value {
    let result = call(tool, path, args).await;
    assert!(!result.is_error, "{tool}: {}", text(&result));
    serde_json::from_str(text(&result)).unwrap()
}

/// The refusal's kind, after proving the call wrote nothing.
async fn refused(tool: &str, path: &Path, args: Value) -> (Option<String>, String) {
    let before = std::fs::read(path).unwrap();
    let result = call(tool, path, args).await;
    assert!(result.is_error, "{tool} succeeded: {}", text(&result));
    assert_eq!(std::fs::read(path).unwrap(), before, "{tool} wrote");
    (extract_error_kind(&result), text(&result).to_owned())
}

fn symbol(path: &Path, uuid: &str) -> SymbolInstance {
    let content = std::fs::read_to_string(path).unwrap();
    extract_symbol_instances(&konnect_sexp::parse_sexp(&content).unwrap())
        .into_iter()
        .find(|instance| instance.uuid.as_deref() == Some(uuid))
        .unwrap_or_else(|| panic!("no symbol {uuid}"))
}

/// Property, then the designator on placements A and B.
fn names(path: &Path, uuid: &str) -> [String; 3] {
    let found = symbol(path, uuid);
    let on = |wanted: &str| {
        found
            .sheet_placements
            .iter()
            .find(|entry| entry.path == wanted)
            .unwrap()
            .reference
            .clone()
    };
    [found.reference.clone(), on(PATH_A), on(PATH_B)]
}

#[tokio::test]
async fn either_name_finds_the_same_part() {
    let (_directory, path) = project(&default_symbols());
    for name in ["C294", "C295"] {
        let found = ok("get_schematic_component", &path, json!({"reference": name})).await;
        assert_eq!(found["reference"], name);
        assert_eq!(found["uuid"], CAP);
        assert_eq!(found["sheet_placements"][0]["reference"], "C294");
        assert_eq!(found["sheet_placements"][1]["reference"], "C295");
        assert_eq!(found["sheet_placements"][1]["path"], PATH_B);
    }
    for name in ["U149", "U155"] {
        let found = ok("get_schematic_component", &path, json!({"reference": name})).await;
        assert_eq!(found["unit_count"], 2, "{name}: {found}");
        let pins = ok(
            "get_schematic_pin_locations",
            &path,
            json!({"reference": name}),
        )
        .await;
        assert_eq!(pins["pins"].as_array().unwrap().len(), 4, "{name}");
        let nets = ok("get_component_nets", &path, json!({"reference": name})).await;
        assert_eq!(nets["pins"].as_array().unwrap().len(), 4, "{name}");
    }
}

#[tokio::test]
async fn shared_edits_through_either_name_keep_every_designator() {
    for (cap, amp) in [("C294", "U149"), ("C295", "U155")] {
        let (_directory, path) = project(&default_symbols());
        let edit = "edit_schematic_component";
        ok(
            edit,
            &path,
            json!({"reference": cap, "value": "10u", "fields": {"LCSC": "C2"}}),
        )
        .await;
        ok(
            edit,
            &path,
            json!({"reference": cap,
            "field_placements": {"Reference": {"x": 55.0, "y": 51.0}}}),
        )
        .await;
        ok(
            "replace_component",
            &path,
            json!({"reference": cap, "new_lib_id": "Test:CAP_NEW"}),
        )
        .await;
        ok(
            "move_schematic_component",
            &path,
            json!({"reference": cap, "x": 63.5, "y": 50.8}),
        )
        .await;
        ok(
            "rotate_schematic_component",
            &path,
            json!({"reference": cap, "rotation": 90}),
        )
        .await;
        ok(
            "add_component_annotation",
            &path,
            json!({"reference": amp, "key": "MPN", "value": "X"}),
        )
        .await;
        ok(
            "group_components",
            &path,
            json!({"references": ["C294", "C295", amp], "group_name": "G"}),
        )
        .await;
        ok(edit, &path, json!({"reference": amp, "value": "LM358"})).await;

        let part = symbol(&path, CAP);
        assert_eq!(
            (part.lib_id.as_str(), part.value.as_str()),
            ("Test:CAP_NEW", "10u")
        );
        assert_eq!((part.x, part.rotation), (63.5, 90.0));
        assert_eq!(names(&path, CAP), ["C294", "C294", "C295"]);
        for unit in [AMP_1, AMP_2] {
            assert_eq!(symbol(&path, unit).value, "LM358");
            assert_eq!(names(&path, unit), ["U149", "U149", "U155"]);
        }
    }
}

#[tokio::test]
async fn a_rename_reaches_only_the_placement_it_names() {
    let (_directory, path) = project(&default_symbols());
    let edit = "edit_schematic_component";

    // The property shows C294, so it follows that placement and only that one.
    let reply = ok(
        edit,
        &path,
        json!({"reference": "C294", "new_reference": "C300"}),
    )
    .await;
    assert_eq!(reply["reference"], "C300");
    assert_eq!(reply["sheet_placements"][1]["reference"], "C295");
    assert_eq!(names(&path, CAP), ["C300", "C300", "C295"]);

    // A field edited in the same call lands on the renamed part.
    let reply = ok(
        edit,
        &path,
        json!({"reference": "C295", "new_reference": "C301", "value": "1u"}),
    )
    .await;
    assert_eq!(reply["reference"], "C301");
    assert_eq!(names(&path, CAP), ["C300", "C300", "C301"]);
    assert_eq!(symbol(&path, CAP).value, "1u");

    ok(
        edit,
        &path,
        json!({"reference": "U155", "new_reference": "U7"}),
    )
    .await;
    for unit in [AMP_1, AMP_2] {
        assert_eq!(names(&path, unit), ["U149", "U149", "U7"]);
    }
}

#[tokio::test]
async fn a_sheet_path_narrows_a_rename_and_separates_two_parts() {
    // One name on both placements: without a path both follow, as before.
    let same = placed("Test:CAP", CAP, 1, (50.8, 50.8), ["C5", "C5"]);
    let (_directory, path) = project(std::slice::from_ref(&same));
    let edit = "edit_schematic_component";
    ok(
        edit,
        &path,
        json!({"reference": "C5", "new_reference": "C6"}),
    )
    .await;
    assert_eq!(names(&path, CAP), ["C6", "C6", "C6"]);
    ok(
        edit,
        &path,
        json!({"reference": "C6", "new_reference": "C7",
        "sheet_instance_path": PATH_B}),
    )
    .await;
    let [shown, a, b] = names(&path, CAP);
    assert_eq!((a.as_str(), b.as_str()), ("C6", "C7"));
    assert!(shown == a || shown == b);

    let (kind, message) = refused(
        edit,
        &path,
        json!({"reference": "C6",
        "new_reference": "C9", "sheet_instance_path": PATH_B}),
    )
    .await;
    assert_eq!(kind.as_deref(), Some("stale_target"));
    assert!(message.contains("C7"), "names what is there: {message}");

    // Two parts called C2, on different placements.
    let other = "30000000-0000-4000-8000-000000000009";
    let (_directory, path) = project(&[
        placed("Test:CAP", CAP, 1, (50.8, 50.8), ["C1", "C2"]),
        placed("Test:CAP", other, 1, (76.2, 50.8), ["C2", "C3"]),
    ]);
    for tool in ["delete_schematic_component", edit] {
        let (kind, _) = refused(tool, &path, json!({"reference": "C2", "value": "X"})).await;
        assert_eq!(kind.as_deref(), Some("ambiguous_target"), "{tool}");
    }
    ok(
        edit,
        &path,
        json!({"reference": "C2", "new_reference": "C8",
        "sheet_instance_path": PATH_B}),
    )
    .await;
    assert_eq!(names(&path, CAP), ["C1", "C1", "C8"]);
    assert_eq!(names(&path, other), ["C2", "C2", "C3"]);
}

#[tokio::test]
async fn units_may_show_different_placements_in_their_property() {
    let mut symbols = default_symbols();
    symbols[2] = symbols[2].replace(
        "(property \"Reference\" \"U149\"",
        "(property \"Reference\" \"U155\"",
    );
    let (_directory, path) = project(&symbols);
    ok(
        "edit_schematic_component",
        &path,
        json!({"reference": "U149", "new_reference": "U1"}),
    )
    .await;
    assert_eq!(names(&path, AMP_1), ["U1", "U1", "U155"]);
    assert_eq!(names(&path, AMP_2), ["U155", "U1", "U155"]);
}

#[tokio::test]
async fn damaged_records_are_still_refused() {
    let edit = "edit_schematic_component";
    let kind_for = |from: &'static str, to: &'static str, index: usize, reference: &'static str| {
        let mut symbols = default_symbols();
        let damaged = symbols[index].replacen(from, to, 1);
        assert_ne!(damaged, symbols[index]);
        symbols[index] = damaged;
        async move {
            let (_directory, path) = project(&symbols);
            refused(edit, &path, json!({"reference": reference, "value": "X"}))
                .await
                .0
        }
    };
    // A property that names no placement.
    let stale = kind_for("\"Reference\" \"C294\"", "\"Reference\" \"C9\"", 0, "C9").await;
    assert_eq!(stale.as_deref(), Some("stale_target"));
    // A placement without a designator.
    let missing = kind_for("(reference \"C295\")", "", 0, "C294").await;
    assert_eq!(missing.as_deref(), Some("stale_target"));
    // Units of one part that disagree about a placement.
    for name in ["U149", "U155"] {
        let split = kind_for("(reference \"U155\")", "(reference \"U156\")", 2, name).await;
        assert_eq!(split.as_deref(), Some("ambiguous_target"), "{name}");
    }
    // Two symbols with one UUID.
    let duplicate = kind_for(AMP_1, CAP, 1, "C294").await;
    assert_eq!(duplicate.as_deref(), Some("ambiguous_target"));
}

#[tokio::test]
async fn deletion_reports_every_placement_it_removes() {
    let (_directory, path) = project(&default_symbols());
    let reply = ok(
        "delete_schematic_component",
        &path,
        json!({"reference": "C295"}),
    )
    .await;
    let gone = reply["deleted_sheet_placements"].as_array().unwrap();
    assert_eq!(gone.len(), 2, "{reply}");
    assert_eq!(gone[0]["reference"], "C294");

    let reply = ok(
        "batch_delete_schematic_components",
        &path,
        json!({"references": ["U149", "U155"]}),
    )
    .await;
    assert_eq!(
        reply["deleted_components"][1]["deleted_units"], 2,
        "{reply}"
    );
    assert!(!std::fs::read_to_string(&path).unwrap().contains("(lib_id "));
}

#[tokio::test]
async fn batch_tools_accept_either_name_once() {
    let (_directory, path) = project(&default_symbols());
    let batch = "batch_edit_schematic_components";
    let reply = ok(
        batch,
        &path,
        json!({"edits": [
            {"reference": "C295", "fields": {"LCSC": "C9"}},
            {"reference": "C294", "fields": {"LCSC": "C8"}},
            {"reference": "C404", "value": "X"}
        ]}),
    )
    .await;
    assert_eq!(reply["updated_count"], 1, "{reply}");
    let errors = reply["errors"].to_string();
    assert!(errors.contains("Duplicate assignment"), "{errors}");
    assert!(errors.contains("Component 'C404' not found"), "{errors}");
    let content = std::fs::read_to_string(&path).unwrap();
    assert!(content.contains("(property \"LCSC\" \"C9\""));

    let reply = ok(
        "bulk_move_schematic_components",
        &path,
        json!({"references": ["C294", "C295"], "dx": 2.54, "dy": 0}),
    )
    .await;
    assert_eq!(symbol(&path, CAP).x, 53.34, "moved once: {reply}");
    assert_eq!(names(&path, CAP), ["C294", "C294", "C295"]);
}

/// KiCad's own `multichannel` demo sheet, placed four times.
#[tokio::test]
async fn an_eeschema_authored_sheet_renames_one_of_four_placements() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("strip.kicad_sch");
    std::fs::write(
        &path,
        include_str!("../../tests/fixtures/multichannel_channel_strip.kicad_sch"),
    )
    .unwrap();
    let content = std::fs::read_to_string(&path).unwrap();
    let before = extract_symbol_instances(&konnect_sexp::parse_sexp(&content).unwrap())
        .into_iter()
        .find(|part| {
            part.reference.starts_with('R')
                && part
                    .sheet_placements
                    .iter()
                    .any(|entry| entry.reference != part.reference)
        })
        .unwrap();
    let uuid = before.uuid.clone().unwrap();
    let target = before
        .sheet_placements
        .iter()
        .find(|entry| entry.reference != before.reference)
        .unwrap()
        .clone();
    ok(
        "edit_schematic_component",
        &path,
        json!({"reference": target.reference, "new_reference": "R9001"}),
    )
    .await;

    let after = symbol(&path, &uuid);
    assert_eq!(after.reference, before.reference);
    for (old, new) in before.sheet_placements.iter().zip(&after.sheet_placements) {
        let expected = if old == &target {
            "R9001"
        } else {
            &old.reference
        };
        assert_eq!(new.reference, expected);
    }
    // Nothing but that one designator changed in the file.
    let written = std::fs::read_to_string(&path).unwrap();
    assert_eq!(
        written.replace("\"R9001\"", &format!("\"{}\"", target.reference)),
        content
    );
}

/// KiCad agrees: the netlist carries both the renamed and the untouched name.
#[tokio::test]
#[ignore = "requires kicad-cli"]
async fn kicad_netlist_shows_every_placement_after_a_rename() {
    let (directory, path) = project(&default_symbols());
    for (from, to) in [("C294", "C300"), ("U155", "U7")] {
        ok(
            "edit_schematic_component",
            &path,
            json!({"reference": from, "new_reference": to}),
        )
        .await;
    }
    let netlist = directory.path().join("demo.net");
    let output = std::process::Command::new("kicad-cli")
        .args(["sch", "export", "netlist", "-o"])
        .arg(&netlist)
        .arg(directory.path().join("demo.kicad_sch"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let netlist = std::fs::read_to_string(netlist).unwrap();
    for name in ["C300", "C295", "U149", "U7"] {
        assert!(
            netlist.contains(&format!("(ref \"{name}\")")),
            "{name}: {netlist}"
        );
    }
    for name in ["C294", "U155"] {
        assert!(!netlist.contains(&format!("(ref \"{name}\")")), "{name}");
    }
}

#[tokio::test]
async fn annotation_can_start_from_a_chosen_number() {
    let symbols = [
        placed("Test:CAP", CAP, 1, (50.8, 50.8), ["C?", "C?"]),
        placed("Test:CAP", AMP_1, 1, (76.2, 50.8), ["C101", "C5"]),
    ];
    let (_directory, path) = project(&symbols);
    let (kind, _) = refused("annotate_schematic", &path, json!({"start_number": 0})).await;
    assert_eq!(kind.as_deref(), Some("invalid_argument"));
    ok("annotate_schematic", &path, json!({"start_number": 101})).await;
    assert_eq!(names(&path, CAP), ["C102", "C102", "C103"]);
    assert_eq!(names(&path, AMP_1), ["C101", "C101", "C5"]);
}

fn wires(path: &Path) -> Vec<[f64; 4]> {
    let content = std::fs::read_to_string(path).unwrap();
    konnect_sexp::schematic::extract_wires(&konnect_sexp::parse_sexp(&content).unwrap())
        .into_iter()
        .map(|wire| [wire.x1, wire.y1, wire.x2, wire.y2])
        .collect()
}

#[tokio::test]
async fn wires_end_on_half_grid_pins_and_report_any_move() {
    // Pins at (59.69, 76.835) and (59.69, 84.455): half a grid step off in y.
    let symbols = [placed("Test:CAP", CAP, 1, (59.69, 80.645), ["C1", "C2"])];
    let (_directory, path) = project(&symbols);
    // A route leaving the pin sideways, its corner listed before the pin wire.
    let reply = ok(
        "batch_add_wire",
        &path,
        json!({"wires": [
            {"x1": 69.85, "y1": 84.455, "x2": 69.85, "y2": 95.25},
            {"x1": 59.69, "y1": 84.455, "x2": 69.85, "y2": 84.455}
        ]}),
    )
    .await;
    assert_eq!(reply["warnings"], json!([]), "{reply}");
    assert_eq!(reply["wires"][1]["y1"], 84.455);
    assert_eq!(
        wires(&path),
        [
            [69.85, 84.455, 69.85, 95.25],
            [59.69, 84.455, 69.85, 84.455]
        ]
    );

    // Continuing from an existing off-grid wire end stays joined.
    let reply = ok(
        "add_wire",
        &path,
        json!({"x1": 69.85, "y1": 84.455, "x2": 80.01, "y2": 84.455}),
    )
    .await;
    assert_eq!(reply["added_wire"]["y2"], 84.455, "{reply}");

    // Nothing there to meet: the grid wins, and the reply says so.
    let reply = ok(
        "batch_add_wire",
        &path,
        json!({"wires": [
            {"x1": 120.65, "y1": 84.455, "x2": 120.65, "y2": 75.565}
        ]}),
    )
    .await;
    let warnings = reply["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{reply}");
    assert!(warnings[0].as_str().unwrap().contains("84.455"));
    assert_ne!(reply["wires"][0]["y1"], 84.455);
}
