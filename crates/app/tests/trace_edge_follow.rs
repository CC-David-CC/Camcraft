//! The Trace's edge follow (#6509) through the application: a picked
//! model edge is ridden at its own height less the control point height,
//! offset by the control point radius to the stated side; a side into the
//! part is a gouge under the keep law (no mark credit); the record saves
//! under v99 and reads back byte for byte; a planar Trace keeps its file
//! version.
//!
//! Provenance: our own fixtures (a 40 x 40 brick, a 30 mm round boss);
//! no vendor material.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetOperationGeometry, SetStock};
use camcraft_app::geometry::{Point3, cube, cylinder, feature};
use camcraft_app::model;
use camcraft_app::operation::{self, EdgeFollow, EdgeFollowSide, FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const MILL: &str = "EM-0600-4FL";
const EPS: f64 = 1e-6;

/// A 40 x 40 brick, z 0..10, in a 60 x 60 x 12 box stock, with a 6 mm end mill.
fn brick() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
    // A box stock round the brick: the brick stays the judged part.
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 12.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
    (world, h)
}

/// The brick's top edge at y = -20 (z 10), its own open chain.
fn front_top_edge(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "plate").expect("model");
    let f = model::features_of(world, &e).expect("features");
    let c = feature::chains(&f)
        .into_iter()
        .find(|c| {
            let p = feature::chain_points(&f, c);
            !c.closed && p.len() >= 2 && p.iter().all(|q| (q[2] - 10.0).abs() < EPS && (q[1] + 20.0).abs() < EPS)
        })
        .expect("the front top edge is its own open chain");
    vec![GeoSel { entity: "plate".into(), feature: FeatureSel::Chain(c.id) }]
}

fn trace(edge: Option<EdgeFollow>) -> OpParams {
    OpParams::Trace {
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 10.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        tilt: None,
        picks: Default::default(),
        edge,
    }
}

fn follow(side: EdgeFollowSide) -> EdgeFollow {
    EdgeFollow { radial: 5.0, depth: 2.0, side, keep: None }
}

/// A Trace named T1 on the brick's front top edge.
fn traced(world: &World, h: &mut History, edge: Option<EdgeFollow>) {
    h.execute(world, CreateOperation::new(world, "T1", MILL, SrcRef::Entity("plate".into()), trace(edge)).expect("create"));
    h.execute(world, SetOperationGeometry::new(world, "T1", front_top_edge(world)).expect("pick"));
}

fn generate(world: &World) -> Result<(Toolpath, Vec<Warning>), String> {
    let op = model::find_by_name(world, "T1").and_then(|e| model::operation_of(world, &e)).expect("op");
    operation::generate(world, &op, "T1").map_err(|e| e.to_string())
}

/// Generate T1 through the command; its cached warnings (the verdicts).
fn judged(world: &World, h: &mut History) -> Vec<Warning> {
    h.execute(world, GenerateOperation::new(world, "T1").expect("generate"));
    let e = model::find_by_name(world, "T1").expect("op");
    model::toolpath_of(world, &e).expect("cached path").warnings.clone()
}

/// Whether the setup posts; nothing is written when it is refused.
fn posts(world: &World, tag: &str) -> bool {
    let out = std::env::temp_dir().join(format!("camcraft-edge-follow-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let ok = posting::post_setup(world, &out).is_ok();
    assert_eq!(ok, out.exists(), "{tag}: a refused post writes nothing");
    let _ = std::fs::remove_file(&out);
    ok
}

fn feeds(t: &Toolpath) -> Vec<Point3> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to).collect()
}

fn gouges(w: &[Warning]) -> usize {
    w.iter().filter(|w| matches!(w, Warning::Gouge { .. })).count()
}

#[test]
fn the_edge_is_ridden_at_the_radius_and_under_its_height_and_a_side_into_the_part_gouges() {
    let mut ys = Vec::new();
    for side in [EdgeFollowSide::Left, EdgeFollowSide::Right] {
        let (world, mut h) = brick();
        traced(&world, &mut h, Some(follow(side)));
        let (path, _) = generate(&world).unwrap_or_else(|e| panic!("{side:?}: {e}"));
        let warnings = judged(&world, &mut h);
        let f = feeds(&path);
        assert!(!f.is_empty(), "{side:?}: no feed");
        let y = f[0].y;
        for p in &f {
            assert!(((p.y + 20.0).abs() - 5.0).abs() < 1e-3, "{side:?}: the axis is 5 mm from the edge: {p:?}");
            assert!((p.y - y).abs() < 1e-3, "{side:?}: one side only: {p:?}");
            assert!((p.z - 8.0).abs() < 1e-3, "{side:?}: the tip rides 2 mm under the edge: {p:?}");
            assert!(p.x.abs() <= 20.0 + 1e-3, "{side:?}: within the edge's length: {p:?}");
        }
        let outside = y < -20.0;
        if outside {
            assert_eq!(gouges(&warnings), 0, "{side:?}: off the part: {warnings:?}");
            assert!(posts(&world, "outside"), "{side:?}: a ride off the part posts");
        } else {
            assert!(gouges(&warnings) > 0, "{side:?}: a cut into the part is a gouge, not a mark: {warnings:?}");
            assert!(!posts(&world, "inside"), "{side:?}: the gouge blocks the post");
        }
        ys.push(y);
    }
    assert!(ys[0] * ys[1] > 0.0 && (ys[0] - ys[1]).abs() > 9.0, "left and right stand on the two sides: {ys:?}");
}

#[test]
fn a_closed_side_on_an_open_edge_is_refused_by_name() {
    let (world, mut h) = brick();
    traced(&world, &mut h, Some(follow(EdgeFollowSide::Outside)));
    let why = generate(&world).expect_err("an open edge has no outside");
    assert!(why.contains("open chain"), "{why}");
}

#[test]
fn the_record_saves_under_a_version_an_older_reader_refuses() {
    let (world, mut h) = brick();
    traced(&world, &mut h, None);
    let plain: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("save")).expect("json");
    assert_ne!(plain["version"], serde_json::json!(project::EDGE_FOLLOW_PROJECT_VERSION), "a planar Trace keeps its version");
    assert!(!plain.to_string().contains("\"edge\""));

    let (world, mut h) = brick();
    let mut e = follow(EdgeFollowSide::Left);
    e.keep = Some([[-10.0, -20.0], [10.0, -20.0]]);
    traced(&world, &mut h, Some(e));
    let text = project::save_text(&world).expect("save");
    let file: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(file["version"], serde_json::json!(project::EDGE_FOLLOW_PROJECT_VERSION));
    const { assert!(project::EDGE_FOLLOW_PROJECT_VERSION > project::WCS_FROM_PIVOT_PROJECT_VERSION) };
    const { assert!(project::EDGE_FOLLOW_PROJECT_VERSION > project::SHARED_GEOMETRY_PROJECT_VERSION) };
    const { assert!(project::NEWEST_PROJECT_VERSION >= project::EDGE_FOLLOW_PROJECT_VERSION) };
    let back = new_world();
    project::open(&back, &text).expect("the file reloads");
    let op = model::find_by_name(&back, "T1").and_then(|x| model::operation_of(&back, &x)).expect("op");
    match op.params {
        OpParams::Trace { edge, .. } => assert_eq!(edge, Some(e)),
        other => panic!("not a trace: {other:?}"),
    }
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-stable");
}

/// A 30 mm round boss, z 0..10, whose top rim is one closed chain, picked
/// as the Trace's geometry.
fn boss_rim_traced(side: EdgeFollowSide) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", cylinder(30.0, 10.0, 64)));
    let stock = SetStock::new(&world, camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 12.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog mill");
    h.execute(&world, AddTool::new(&world, MILL, t).expect("tool"));
    let e = model::find_by_name(&world, "plate").expect("model");
    let f = model::features_of(&world, &e).expect("features");
    let c = feature::chains(&f)
        .into_iter()
        .find(|c| c.closed && feature::chain_points(&f, c).iter().all(|q| (q[2] - 10.0).abs() < EPS))
        .expect("the top rim is one closed chain");
    h.execute(&world, CreateOperation::new(&world, "T1", MILL, SrcRef::Entity("plate".into()), trace(Some(follow(side)))).expect("create"));
    h.execute(&world, SetOperationGeometry::new(&world, "T1", vec![GeoSel { entity: "plate".into(), feature: FeatureSel::Chain(c.id) }]).expect("pick"));
    (world, h)
}

/// #6509: a picked closed chain arrives without its closing point; it is
/// still read as a loop, so outside and inside are taken and ridden.
#[test]
fn a_picked_closed_chain_takes_outside_and_inside() {
    for (side, r) in [(EdgeFollowSide::Outside, 20.0), (EdgeFollowSide::Inside, 10.0)] {
        let (world, mut h) = boss_rim_traced(side);
        let (path, _) = generate(&world).unwrap_or_else(|e| panic!("{side:?}: {e}"));
        let f = feeds(&path);
        assert!(f.len() >= 32, "{side:?}: the whole rim is ridden: {} feeds", f.len());
        for p in &f {
            let d = p.x.hypot(p.y);
            assert!((d - r).abs() < 0.2, "{side:?}: the axis is 5 mm off the rim: {p:?} at {d}");
            assert!((p.z - 8.0).abs() < 1e-3, "{side:?}: the tip rides 2 mm under the rim: {p:?}");
        }
        if side == EdgeFollowSide::Outside {
            assert_eq!(gouges(&judged(&world, &mut h)), 0, "outside the boss is off the part");
        }
    }
    let (world, _h) = boss_rim_traced(EdgeFollowSide::Left);
    let why = generate(&world).expect_err("a loop has no left");
    assert!(why.contains("closed loop"), "{why}");
}
