//! Adversarial read-back fixtures. Provenance: CamCraft's own writer records and pocket goldens.

use super::*;
use camcraft_gcode::readback::{Check, RuleId};
use camcraft_gcode::{Dialect, ReferencePositions};

use crate::cl::{Move, MoveKind, Toolpath};
use crate::commands::{
    AddTool, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History, SetSetupPost,
    SetSetupWorkOffset, SetStock,
};
use crate::geometry::Point3;
use crate::operation::{Height, OpParams, SrcRef};
use crate::schema::{PatternKind, PatternOrder};
use crate::stock::StockShape;

#[test]
fn empty_report_is_not_checked() {
    let view = ReadbackView::from_report(&Report::default());
    assert_eq!(view.verdict, Verdict::NotChecked);
    assert!(!view.blocks_post);
    assert_eq!(view.rows.len(), 1);
    assert_eq!(view.rows[0].rule, NOT_RUN_RULE);
    assert!(view.rows[0].message.contains("no checks"));
}

#[test]
fn different_reasons_still_mean_nothing_was_checked() {
    let report = Report {
        checks: vec![
            Check { rule: RuleId::Coverage, status: Status::NotChecked("no planned cuts".into()) },
            Check { rule: RuleId::RapidInStock, status: Status::NotChecked("no stock".into()) },
        ],
        ..Report::default()
    };
    let view = ReadbackView::from_report(&report);
    assert_eq!(view.verdict, Verdict::NotChecked);
    assert!(!view.blocks_post);
    let rows: Vec<_> = view.rows.iter().map(|r| (r.rule.as_str(), r.message.as_str(), r.severity, r.line)).collect();
    assert_eq!(rows, [
        ("coverage", "no planned cuts", Severity::NotChecked, None),
        ("rapid-in-stock", "no stock", Severity::NotChecked, None),
    ]);
}

#[test]
fn omitted_findings_still_make_the_verdict_failed() {
    let view = ReadbackView::from_report(&Report { more: 3, ..Report::default() });
    assert_eq!(view.verdict, Verdict::Failed);
    assert_eq!(view.to_json()["more"], json!(3));
}

#[test]
fn transformed_writer_frames_are_not_checked_by_name() {
    let post = PostRef::Named(KLARTEXT.into());
    let cps = posting::builtin_post_text(KLARTEXT).expect("shipped script");
    // This cut along +X would move along -Y in a work frame yawed 90 degrees.
    let path = Toolpath::new(vec![Move::new(
        MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 0.0, 0.0), Some(200.0),
    )]);
    let machine = json!({});
    let square = crate::post::dump(&path, &crate::post::Dump::default());
    assert_eq!(qualify_source(Some(&post), cps, &square, &machine), Ok(()));
    let inverted = json!({ "invertedAxes": ["X"] });
    assert!(qualify_source(Some(&post), cps, &square, &inverted).unwrap_err().contains("machine axis inversion"));
    let yawed = crate::post::dump(&path, &crate::post::Dump { wcs_yaw: Some(90.0), ..Default::default() });
    let flipped = crate::post::dump(&path, &crate::post::Dump { wcs_flip: [true, false, false], ..Default::default() });
    for (records, reason) in [(yawed, "rotated work offset"), (flipped, "flipped work offset")] {
        let why = qualify_source(Some(&post), cps, &records, &machine).expect_err("frame was not qualified");
        let result = ReadbackView::not_checked(why);
        assert_eq!(result.verdict, Verdict::NotChecked);
        assert!(result.rows[0].message.contains(reason), "{result:?}");
    }
}

fn assert_frame_refused(record: Record, reason: &str) {
    let post = PostRef::Named(KLARTEXT.into());
    let cps = posting::builtin_post_text(KLARTEXT).expect("shipped script");
    let why = qualify_source(Some(&post), cps, &[record], &json!({}))
        .expect_err("frame was not qualified");
    assert!(why.contains(reason), "{why}");
}

#[test]
fn part_turn_and_shift_each_refuse_read_back() {
    let path = Toolpath::new(vec![Move::new(
        MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 0.0, 0.0), Some(200.0),
    )]);
    let records = crate::post::dump(&path, &crate::post::Dump {
        part_turn: Some([0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 5.0, 0.0, 0.0]),
        ..Default::default()
    });
    for param in ["PartTurn", "PartShift"] {
        let record = records.iter().find(|r| matches!(r, Record::Param { name, .. } if name == param))
            .expect("writer emitted the part transform");
        assert_frame_refused(record.clone(), "turned part");
    }
}

#[test]
fn part_in_spindle_refuses_read_back() {
    let record = Record::Param { name: "PartInSpindle".into(), value: json!(2) };
    assert_frame_refused(record, "part in the spindle");
}

#[test]
fn each_trunnion_parameter_refuses_read_back() {
    for param in ["TrunnionAPivot", "TrunnionWcsOffset", "TrunnionWorkDatum"] {
        let record = Record::Param { name: param.into(), value: json!("0 0 0") };
        assert_frame_refused(record, "trunnion setup");
    }
}

/// A generated operation supplies the live Z settings and tool table. The cached moves use the
/// pocket golden so the two off-plan rapids have fixed line numbers in its matching NC fixture.
fn golden_pocket_world(tormach_offset_slot: Option<usize>) -> World {
    let world = crate::world::new_world();
    let mut history = History::default();
    let tool = "EM-0600-4FL";
    let def = crate::tools::catalog().into_iter().find(|(name, _)| *name == tool).expect("catalog tool").1;
    history.execute(&world, AddTool::new(&world, tool, def).expect("tool"));
    let stock = StockShape::Box { dx: 50.0, dy: 50.0, dz: 1.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    if let Some(slot) = tormach_offset_slot {
        history.execute(&world, CreateSetup::new(&world, None, None).expect("materialize setup"));
        let post = Some(PostRef::Named("Tormach PathPilot".into()));
        history.execute(&world, SetSetupPost::new(&world, "Setup1", post).expect("setup post"));
        history.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(slot)).expect("work offset"));
    }
    let slot = OpParams::Slot {
        links: crate::links::Links::PLANAR,
        a: crate::geo2d::Point2::new(-8.0, -2.0),
        b: crate::geo2d::Point2::new(17.0, 4.0),
        width: 10.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(5.0),
        retract_z: Some(Height::fixed(2.0)),
        top_z: Height::fixed(1.0),
        bottom_z: Height::fixed(0.5),
        stepdown: 0.5,
        stepover: 2.0,
        feed: 400.0,
        plunge_feed: 80.0,
        climb: true,
        entry: crate::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    };
    let name = "Pocket1";
    history.execute(&world, CreateOperation::new(&world, name, tool, SrcRef::Stock, slot).expect("operation"));
    history.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    let op = model::find_by_name(&world, name).expect("operation entity");
    let path = crate::cl::text::from_text(include_str!("../../tests/golden/pocket_zigzag_plate_with_island.cl"))
        .expect("golden CL");
    op.entity_view(&world).set(crate::schema::Toolpath::new(path, Vec::new()));
    world
}

#[test]
fn active_pattern_copies_refuse_the_read_back_plan() {
    let world = golden_pocket_world(None);
    let pattern = CreatePatternFolder::new(
        &world,
        &PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 60.0 },
        PatternOrder::ByTool,
        &["Pocket1".into()],
    ).expect("pattern with an active member");
    let name = pattern.name().to_owned();
    History::default().execute(&world, pattern);
    let why = plan_of(&world).err().expect("pattern copies were accepted");
    assert_eq!(why, format!("{name}: read-back cannot reproduce a posted pattern"));
}

#[test]
fn work_offset_above_six_refuses_the_read_back_plan() {
    let world = golden_pocket_world(Some(6));
    let why = plan_of(&world).err().expect("work offset above six was accepted");
    assert_eq!(why, "Pocket1: read-back cannot compare work offset 7");
}

#[test]
fn read_back_refuses_a_mismatched_operation_count() {
    let world = golden_pocket_world(None);
    let (plan, _) = plan_of(&world).expect("the active operation has a plan");
    assert_eq!(plan.ops.len(), 1);
    let posted = Posted {
        bundle_files: Vec::new(),
        controller_review: None,
        ops: 2,
        lines: 2,
        program: "0 BEGIN PGM TEST MM\n1 END PGM TEST MM\n".into(),
        readback_source: Ok(()),
        line_pos: Vec::new(),
        blocks: Vec::new(),
        not_judged: None,
    };
    let result = readback_of(&world, &posted);
    assert_eq!(result.verdict, Verdict::NotChecked, "{result:?}");
    assert_eq!(result.rows[0].rule, NOT_RUN_RULE);
    assert!(result.rows[0].message.contains("2 posted operations with 1 planned operations"), "{result:?}");
}

#[test]
fn clearance_and_retract_use_distinct_resolved_floors() {
    let world = golden_pocket_world(None);
    let (plan, ops) = plan_of(&world).expect("the active operation has a plan");
    let op = &plan.ops[0];
    assert_eq!((op.clearance_z, op.retract_z), (5.0, 2.0));
    let tool = op.tool_number;
    let nc = include_str!("../../tests/golden/nc/pocket_zigzag_plate_with_island.nc")
        .replace("T03", &format!("T{tool:02}"))
        .replace("H03", &format!("H{tool:02}"));
    let options = ParseOptions {
        dialect: Dialect::fanuc(), references: ReferencePositions::zero(), ..ParseOptions::default()
    };
    let report = |lines_and_height: &[(usize, &str)], z: f64| {
        let program = nc.lines().enumerate().map(|(i, line)| {
            if let Some(&(_, from)) = lines_and_height.iter().find(|(n, _)| *n == i + 1) {
                assert!(line.ends_with(from), "unexpected fixture line {}", i + 1);
                line.replace(from, &format!("Z{z:.2}"))
            } else {
                line.to_owned()
            }
        }).collect::<Vec<_>>().join("\n");
        check(&CheckInput {
            text: &program,
            options: &options,
            klartext: None,
            unit: Unit::Millimeters,
            plan: &plan,
            ops: &ops,
            travel: [None; 3],
            path_tolerance: None,
            blends: false,
            limits: Limits::DEFAULT,
        }, &|| false).expect("read-back completed")
    };
    // The approach is post-created. In the pocket, altering the lift and the next
    // lateral rapid takes that lateral rapid off the original Z5 path.
    for (line, edits, floor, scope) in [
        (12, &[(9, "Z5."), (12, "Z5.")][..], 5.0, "clearance"),
        (20, &[(19, "Z5."), (20, "Z5.")][..], 2.0, "retract"),
    ] {
        for (z, expected) in [(floor - 0.25, Status::Fail), (floor, Status::Pass), (floor + 0.25, Status::Pass)] {
            let result = report(edits, z);
            assert_eq!(result.status(RuleId::Clearance), Some(&expected), "Z{z}: {result:?}");
            if expected == Status::Fail {
                assert!(result.findings.iter().any(|finding|
                    finding.rule == RuleId::Clearance && finding.line == line && finding.message.contains(scope)
                ), "Z{z}: {result:?}");
            }
        }
    }
}
