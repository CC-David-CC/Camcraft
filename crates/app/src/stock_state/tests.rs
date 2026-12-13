//! Provenance: generated paths and stock fixtures from the issue #6555 design notes.

use crate::cl::{Move, MoveKind, Toolpath as ClPath};
use crate::commands::{History, SetStock};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::model;
use crate::operation::{Height, OpParams, SrcRef};
use crate::rest::{self, atoms, chain_of, nose_tips, simulate_ahead};
use crate::schema::{Operation, OperationMeta, ToolDef, Toolpath};
use crate::stock::StockShape;
use crate::stock_sim::carry::{Held, first_held};
use crate::stock_sim::{self, Backend, Dexel, SimOp, Stock};
use crate::tools::{ToolKind, catalog};
use crate::world::new_world;
use flecs_ecs::prelude::{Entity, World};

const TOOL_RADIUS: f64 = 1.0;

fn blank() -> World {
    let world = new_world();
    let stock = StockShape::Box { dx: 4.0, dy: 4.0, dz: 3.0 };
    History::default().execute(&world, SetStock::new(&world, stock, Default::default()).unwrap());
    world
}

fn add_op(world: &World, i: u32, kind: ToolKind, radius: f64, moves: Vec<Move>) -> Entity {
    let tool = format!("tool {i}");
    let mut definition = catalog().into_iter().find(|(name, _)| *name == "EM-0400-2FL").unwrap().1;
    definition.kind = kind;
    definition.diameter = radius * 2.0;
    definition.shank_d = radius * 2.0;
    definition.corner_r = if kind == ToolKind::BullNose { radius * 0.25 } else { 0.0 };
    definition.tip_angle = if matches!(kind, ToolKind::Drill | ToolKind::Taper) { 118.0 } else { 0.0 };
    definition.nose_radius = if kind == ToolKind::Bore { radius * 0.5 } else { 0.0 };
    model::spawn(world, &tool).entity_view(world).set(ToolDef { tool: definition, number: None });
    let name = op_name(i);
    let e = model::spawn(world, &name);
    e.entity_view(world)
        .set(Operation {
            tool,
            src: SrcRef::Stock,
            params: OpParams::Drill {
                break_through: None,
                break_through_from: Default::default(),
                clearance_z: Height::fixed(5.0),
                retract_z: None,
                top_z: Height::fixed(3.0),
                bottom_z: None,
                cycle: crate::drilling::CycleChoice::Drill,
                peck: 0.0,
                dwell: 0.0,
                feed: 120.0,
                plunge_feed: 80.0,
                holes: vec![],
                cross: vec![],
                picks: Default::default(),
            },
            stamp: None,
            setup: None,
            area: Default::default(),
            coolant: Default::default(),
            after: Default::default(),
            suppressed: false,
        })
        .set(OperationMeta { order: Some(i), ..Default::default() });
    set_path(world, e, moves);
    e
}

fn set_path(world: &World, e: Entity, moves: Vec<Move>) {
    e.entity_view(world).set(Toolpath::new(ClPath { moves, ..Default::default() }, vec![]));
}

fn op_name(i: u32) -> String {
    format!("op {i}")
}

fn feed(from: Point3, to: Point3) -> Move {
    Move::new(MoveKind::Feed, from, to, Some(120.0))
}

fn pass(y: f64, z: f64) -> Move {
    feed(Point3::new(-2.0, y, z), Point3::new(2.0, y, z))
}

fn assert_grid_bits(actual: &Dexel, expected: &Dexel) {
    assert_eq!((actual.nx, actual.ny), (expected.nx, expected.ny));
    for (a, b) in [
        (actual.x0, expected.x0),
        (actual.y0, expected.y0),
        (actual.stock_z, expected.stock_z),
        (actual.cell, expected.cell),
    ] {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    for k in 0..actual.nx * actual.ny {
        assert_eq!(actual.top_at(k).to_bits(), expected.top_at(k).to_bits(), "column {k}");
    }
}

/// The two batch readings at the same consumer, using the old choice of
/// atom, cell, drill/mill chunks and final box cap.
fn batch(world: &World, name: &str, radius: f64, stage_mask: bool) -> (Dexel, Dexel) {
    let ahead: Vec<_> = chain_of(world, name, None, true).unwrap().into_ops().into_iter().filter(|a| a.cut).collect();
    let min_r = ahead.iter()
        .map(|a| if stage_mask { a.radius } else { a.nose.unwrap_or(a.radius) })
        .filter(|r| *r > 0.0)
        .fold(radius, f64::min);
    let mut left = first_held(world, None, min_r).unwrap();
    let Held::Plain(Stock::Column(raw)) = &left else { panic!("expected a column blank") };
    let mut sure = raw.clone();
    let tips = nose_tips(&ahead);
    let ops = if stage_mask {
        ahead.iter().map(|a| (SimOp {
            moves: &a.moves,
            radius: a.radius,
            ball: a.ball,
            cone: a.cone,
            corner: a.corner,
        }, a.drill)).collect()
    } else {
        atoms(&ahead, &tips)
    };
    simulate_ahead(&mut left, &ops).unwrap();
    let mut left = left.into_tops().unwrap();
    stock_sim::simulate_sure(&mut sure, &ops.iter().map(|(op, _)| *op).collect::<Vec<_>>()).unwrap();
    if !stage_mask {
        let cover_ops: Vec<_> = ops.iter().filter(|(_, drill)| !drill).map(|(op, _)| *op).collect();
        let bounds = stock_sim::stock_box_xy(world, None).unwrap();
        if let Some(top) = stock_sim::sure_box_top(&cover_ops, bounds, left.stock_z) {
            stock_sim::cap_finite_top(&mut left, top);
            stock_sim::cap_finite_top(&mut sure, top);
        }
    }
    (left, sure)
}

fn assert_prefixes(world: &World, end: u32, radius: f64, yaw: f64) {
    for cut in 1..=end {
        let name = op_name(cut);
        let (batch_left, batch_sure) = batch(world, &name, radius, false);
        let (batch_mask, _) = batch(world, &name, radius, true);
        let plan = rest::prior_plan(world, &name, None, radius).unwrap().unwrap();
        let left = plan.simulate().unwrap();
        let sure = plan.simulate_sure().unwrap();
        let mask = rest::stage_prior(world, &name, None, radius).unwrap().simulate().unwrap();
        assert_grid_bits(&left, &batch_left);
        assert_grid_bits(&sure, &batch_sure);
        assert_grid_bits(&mask.grid.unwrap(), &batch_mask);
        assert_eq!(mask.digest, rest::prior_digest(world, &name, None));
        let pivot = Point2::new(0.25, -0.5);
        for (actual, expected) in [(left, batch_left), (sure, batch_sure)] {
            assert_grid_bits(
                &actual.rotated_z_conservative(pivot, yaw).unwrap(),
                &expected.rotated_z_conservative(pivot, yaw).unwrap(),
            );
        }
    }
}

#[test]
fn stock_chain_prefixes_match_batch_bit_for_bit() {
    stock_sim::with_carry_engine(Backend::Column, || {
        // Include adjacent mill and drill operations to exercise batch chunks.
        for case in 0..32_u32 {
            let world = blank();
            let x = f64::from(case % 7) * 0.25 - 0.75;
            let y = f64::from(case % 5) * 0.25 - 0.5;
            let z = f64::from(case % 9) * 0.125 + 0.25;
            let r = f64::from(case % 4) * 0.125 + 0.625;
            let yaw = f64::from(case) * 0.079 - 1.1;
            let arc = feed(Point3::new(x + 0.5, y, z), Point3::new(x, y + 0.5, z + 0.25))
                .with_arc(Point2::new(x, y), case % 2 == 0);
            let drill = |x, y| Move::new(MoveKind::Plunge, Point3::new(x, y, 4.0), Point3::new(x, y, z), Some(80.0));
            add_op(&world, 0, ToolKind::EndMill, r, vec![pass(y, z)]);
            add_op(&world, 1, ToolKind::BallNose, r, vec![arc]);
            add_op(&world, 2, ToolKind::Drill, r, vec![drill(x, y)]);
            add_op(&world, 3, ToolKind::Drill, r, vec![drill(y, x)]);
            add_op(&world, 4, ToolKind::BullNose, r, vec![pass(-y, z + 0.5)]);
            add_op(&world, 5, ToolKind::Taper, r, vec![arc]);
            add_op(&world, 6, ToolKind::EndMill, r, vec![]);
            assert_prefixes(&world, 6, TOOL_RADIUS, yaw);
        }
    });
}

#[test]
fn stock_chain_bore_nose_keeps_the_two_legacy_readings() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
        add_op(&world, 1, ToolKind::Bore, TOOL_RADIUS, vec![pass(1.0, 2.0)]);
        add_op(&world, 2, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        assert_prefixes(&world, 2, TOOL_RADIUS, 0.27);
        let name = op_name(2);
        let (nose, _) = batch(&world, &name, TOOL_RADIUS, false);
        let (disc, _) = batch(&world, &name, TOOL_RADIUS, true);
        assert!(nose.cell < disc.cell, "the Bore nose must affect only the prior-plan lattice");
    });
}

#[test]
fn stock_chain_box_cap_stays_out_of_the_rest_mask() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS + 0.0625, vec![pass(-1.0, 1.0)]);
        add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![pass(1.0625, 1.0)]);
        add_op(&world, 2, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        assert_prefixes(&world, 2, TOOL_RADIUS, -0.52);
        let name = op_name(2);
        let (_, capped_sure) = batch(&world, &name, TOOL_RADIUS, false);
        let (_, uncapped_sure) = batch(&world, &name, TOOL_RADIUS, true);
        assert!((0..capped_sure.nx * capped_sure.ny).any(|k| capped_sure.top_at(k) < uncapped_sure.top_at(k)));
    });
}

fn verify_plan(world: &World, i: u32, radius: f64) -> rest::PriorPlan {
    rest::prior_plan(world, &op_name(i), None, radius).unwrap().unwrap()
}

fn read_prefixes(world: &World, end: u32, radius: f64) {
    for i in 1..=end {
        let plan = verify_plan(world, i, radius);
        let rest = rest::stage_prior(world, &op_name(i), None, radius).unwrap();
        rest.simulate().unwrap();
        plan.simulate().unwrap();
        plan.simulate_sure().unwrap();
    }
}

#[test]
fn stock_chain_sweeps_one_suffix_per_grid_kind_and_cell() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        let first = add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
        let second = add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
        add_op(&world, 2, ToolKind::EndMill, TOOL_RADIUS, vec![pass(1.0, 1.0)]);
        add_op(&world, 3, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        let store = super::store::of(&world);
        let warm = |radius| read_prefixes(&world, 3, radius);
        warm(TOOL_RADIUS);
        let cold = store.stats();
        assert_eq!(cold.0, 6, "three cutting operations times two grid kinds");
        warm(TOOL_RADIUS);
        assert_eq!(store.stats(), cold, "an unchanged regeneration makes no sweeps or misses");

        let before_rename = rest::prior_digest(&world, &op_name(3), None);
        first.entity_view(&world).set(crate::schema::Name("renamed predecessor".into()));
        assert_ne!(rest::prior_digest(&world, &op_name(3), None), before_rename);
        warm(TOOL_RADIUS);
        assert_eq!(store.stats(), cold, "the stock key does not read operation names");

        set_path(&world, second, vec![pass(0.0, 1.25)]);
        warm(TOOL_RADIUS);
        assert_eq!(store.stats().0 - cold.0, 4, "only the changed operation and its suffix sweep");
        let edited = store.stats();
        set_path(&world, second, vec![pass(0.0, 1.0)]);
        warm(TOOL_RADIUS);
        assert_eq!(store.stats(), edited, "undo content reuses the first chain");

        warm(TOOL_RADIUS * 0.5);
        assert_eq!(store.stats().0 - edited.0, 6, "each cell needs its own prefix states");
    });
}

#[test]
fn stock_chain_path_changes_below_stamp_resolution_are_visible() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        let cut = add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
        add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        let original = verify_plan(&world, 1, TOOL_RADIUS).simulate().unwrap();
        let stamp = model::toolpath_of(&world, &cut).unwrap().path_sig();
        set_path(&world, cut, vec![pass(0.0, 1.000_000_25)]);
        assert_eq!(model::toolpath_of(&world, &cut).unwrap().path_sig(), stamp);
        let revised = verify_plan(&world, 1, TOOL_RADIUS).simulate().unwrap();
        let (expected, _) = batch(&world, &op_name(1), TOOL_RADIUS, false);
        assert_grid_bits(&revised, &expected);
        let column = revised.col(Point2::new(0.0, 0.0)).unwrap();
        assert_ne!(original.top_at(column).to_bits(), revised.top_at(column).to_bits());

        let mut posed = pass(0.0, 1.000_000_25);
        posed.axis = Some([1.0, 0.0, 0.0]);
        set_path(&world, cut, vec![posed]);
        assert_eq!(model::toolpath_of(&world, &cut).unwrap().path_sig(), stamp);
        let error = verify_plan(&world, 1, TOOL_RADIUS).simulate().unwrap_err();
        assert!(error.contains(stock_sim::POSED_REFUSAL), "{error}");
    });
}

#[test]
fn stock_chain_cancel_inserts_nothing_and_a_refusal_is_reused() {
    use super::Kind;
    use camcraft_motion::cancel::Scope;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        let posed = pass(0.0, 1.0).with_axis([1.0, 0.0, 0.0]);
        let invalid = pass(1.0, f64::NAN);
        add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
        add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![posed]);
        add_op(&world, 2, ToolKind::EndMill, TOOL_RADIUS, vec![invalid]);
        add_op(&world, 3, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        let store = super::store::of(&world);
        let plan = verify_plan(&world, 2, TOOL_RADIUS);
        let before = store.usage();
        let mut pending = store.pending();
        let cut = Arc::new(stock_sim::stock_grid(&world, None, TOOL_RADIUS).unwrap());
        pending.push(Kind::Left, 1, Ok(cut));
        {
            let _scope = Scope::install(Arc::new(AtomicBool::new(true)));
            let message = plan.simulate().unwrap_err();
            assert!(message.contains("cancelled"), "{message}");
            assert!(store.publish(Kind::Left, 0, 1, pending).is_err());
            assert_eq!(store.usage(), before, "a cancelled read keeps no state");
        }
        let message = plan.simulate().unwrap_err();
        assert!(message.contains("op 1 move 0:"), "{message}");
        assert!(message.contains(stock_sim::POSED_REFUSAL), "{message}");
        assert!(store.usage().0 > before.0, "the deterministic refusal keeps a state");
        let refused = store.stats().0;
        assert_eq!(verify_plan(&world, 2, TOOL_RADIUS).simulate().unwrap_err(), message);
        assert_eq!(store.stats().0, refused, "the same refusing prefix is cached");
        let longer = verify_plan(&world, 3, TOOL_RADIUS).simulate().unwrap_err();
        assert!(longer.contains("op 2 carries a non-finite move"), "{longer}");
    });
}

#[test]
fn stock_chain_status_and_raw_top_face_do_not_sweep() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        let first = add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
        let face = add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        let op = Operation {
            params: OpParams::Face {
                floor_stock: 0.0,
                holes: Default::default(),
                blend_turns: false,
                blend_radius: None,
                tilt: None,
                stepover: 1.0,
                clearance_z: Height::fixed(5.0),
                cut_z: Height::fixed(2.0),
                top_z: Some(Height::fixed(3.0)),
                stepdown: Some(1.0),
                feed: 120.0,
                plunge_feed: 80.0,
                climb: true,
                picks: Default::default(),
            },
            ..model::operation_of(&world, &face).unwrap()
        };
        face.entity_view(&world).set(op.clone());
        let store = super::store::of(&world);
        let before = store.stats();
        for _ in 0..3 {
            let _ = crate::operation::status_of(&world, &first);
            let _ = crate::operation::status_of(&world, &face);
        }
        assert_eq!(store.stats(), before, "status does not enter the stock chain");
        let (path, _) = crate::operation::generate(&world, &op, &op_name(1)).unwrap();
        assert!(!path.moves.is_empty());
        assert_eq!(store.stats().0, before.0, "facing from the raw top does not ask for a prior sweep");
    });
}

#[test]
fn stock_chain_lru_bounds_tiles_and_keeps_staged_base_alive() {
    use super::{Kind, store::ChainStore};
    use std::sync::Arc;

    let mut grid = Dexel::block(-2.0, -2.0, 2.0, 2.0, 3.0, 0.125).unwrap();
    let raw_bytes = grid.prior_cache_bytes();
    grid.set(0, 2.0);
    assert!(grid.prior_cache_bytes() > raw_bytes, "a cut tile has resident storage");
    let publish = |store: &ChainStore, root, keys: &[u64]| {
        let mut pending = store.pending();
        for &key in keys {
            pending.push(Kind::Left, key, Ok(Arc::new(grid.clone())));
        }
        store.publish(Kind::Left, root, keys[keys.len() - 1], pending).unwrap();
    };
    let measure = ChainStore::new(usize::MAX);
    publish(&measure, 7, &[1]);
    let budget = 2 * measure.usage().1;
    let store = ChainStore::new(budget);
    publish(&store, 7, &[1, 2, 3]);
    assert_eq!(store.usage(), (2, budget));
    let (_, pinned) = store.deepest(Kind::Left, 7, &[2, 4], false).unwrap();
    publish(&store, 8, &[4]);
    assert_eq!(store.usage(), (2, budget));
    assert!(store.deepest(Kind::Left, 7, &[2], false).is_none());
    assert!(store.deepest(Kind::Left, 7, &[3], false).is_some());
    assert_grid_bits(&pinned.unwrap(), &grid);
}
