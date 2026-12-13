//! Provenance: prefix replay of the current stock APIs, from the #6555 design.
//!
//! The job owns its input, including a cached base pinned against eviction.

mod key;
#[cfg(test)]
mod lifecycle_tests;
mod stage;
mod store;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use camcraft_motion::cancel::check_inner;

use crate::cl::Move;
use crate::stock_sim::carry::Held;
use crate::stock_sim::{self, Dexel, SimOp, Stock};
use store::{ChainStore, State};

pub(super) use stage::{load_moves, stage, stage_rest};

/// Number of operations swept by this world's column prefix cache.
#[must_use]
pub fn op_sweeps(world: &flecs_ecs::prelude::World) -> usize {
    store::of(world).op_sweeps()
}

/// Number of prior reads that needed a sweep beyond the cached prefix.
#[must_use]
pub fn chain_misses(world: &flecs_ecs::prelude::World) -> usize {
    store::of(world).chain_misses()
}


#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Left,
    Sure,
}

pub(super) enum Source {
    Batch(Held),
    Chain(Box<Plan>),
}

#[derive(Clone, Copy)]
struct Cutter {
    radius: f64,
    ball: bool,
    cone: Option<f64>,
    corner: Option<f64>,
    drill: bool,
}

impl Cutter {
    fn of(op: &super::ahead::Ahead) -> Self {
        Self { radius: op.radius, ball: op.ball, cone: op.cone, corner: op.corner, drill: op.drill }
    }

    fn atom(self, moves: &[Move]) -> SimOp<'_> {
        SimOp { moves, radius: self.radius, ball: self.ball, cone: self.cone, corner: self.corner }
    }
}

struct Run {
    cutter: Cutter,
    moves: Vec<Move>,
}

impl Run {
    fn atom(&self) -> SimOp<'_> {
        self.cutter.atom(&self.moves)
    }
}

type Bounds = (f64, f64, f64, f64);

pub(super) struct Plan {
    store: Arc<ChainStore>,
    root: u64,
    keys: Vec<u64>,
    left: (usize, State),
    sure: Option<(usize, State)>,
    runs_from: usize,
    runs: Vec<Run>,
    cap: Option<(Bounds, Vec<Run>)>,
    batch: bool,
}

impl Plan {
    pub(super) fn simulate(&self, kind: Kind, cap_box: bool) -> Result<Dexel, String> {
        check_inner().map_err(|e| e.to_string())?;
        let (start, base) = match kind {
            Kind::Left => &self.left,
            Kind::Sure => self.sure.as_ref().ok_or("only a same-setup column stock has a sure grid")?,
        };
        let fresh = self.store.deepest(kind, self.root, &self.keys, self.batch)
            .filter(|(i, _)| i >= start);
        let (start, base) = fresh.as_ref().map_or((*start, base), |(i, state)| (*i, state));
        let dex = base.as_deref().map_err(|e| e.to_string())?.clone();
        if start < self.keys.len() {
            return self.extend(kind, start, dex, cap_box);
        }
        Ok(self.finish(dex, cap_box))
    }

    fn finish(&self, mut dex: Dexel, cap_box: bool) -> Dexel {
        if cap_box && let Some((bounds, runs)) = &self.cap {
            let ops: Vec<_> = runs.iter().map(Run::atom).collect();
            if let Some(top) = stock_sim::sure_box_top(&ops, *bounds, dex.stock_z) {
                stock_sim::cap_finite_top(&mut dex, top);
            }
        }
        dex
    }

    fn extend(&self, kind: Kind, start: usize, dex: Dexel, cap_box: bool) -> Result<Dexel, String> {
        self.store.miss();
        let mut pending = self.store.pending();
        let runs = &self.runs[start - self.runs_from..];
        let mut held = Held::Plain(Stock::Column(dex));
        let mut refusal = None;
        if self.batch {
            if let Err(e) = cut_batch(kind, &mut held, runs) {
                if e == crate::machining2d::GenError::Cancelled.to_string() {
                    return Err(e);
                }
                refusal = Some(Arc::<str>::from(e));
            }
        } else {
            for (run, &key) in runs.iter().zip(&self.keys[start..]) {
                check_inner().map_err(|e| e.to_string())?;
                self.store.sweep();
                if let Err(e) = cut_one(kind, &mut held, run) {
                    refusal = Some(Arc::<str>::from(e));
                    break;
                }
                let grid = column(&mut held)?;
                grid.discard_dormant_cut_receipts();
                pending.push(kind, key, Ok(Arc::new(grid.clone())));
            }
        }
        let tail = *self.keys.last().ok_or("the stock chain has no cutting predecessor")?;
        if let Some(error) = &refusal {
            pending.push(kind, tail, Err(Arc::clone(error)));
        }
        let result = match refusal {
            Some(error) => Err(error.to_string()),
            None => held.into_tops().map(|d| self.finish(d, cap_box)),
        };
        self.store.publish(kind, self.root, tail, pending).map_err(|e| e.to_string())?;
        result
    }
}

fn column(held: &mut Held) -> Result<&mut Dexel, String> {
    let Held::Plain(Stock::Column(dex)) = held else {
        return Err("only a same-setup column stock can use the stock chain".into());
    };
    Ok(dex)
}

fn cut_one(kind: Kind, held: &mut Held, run: &Run) -> Result<(), String> {
    let op = run.atom();
    match kind {
        Kind::Left if run.cutter.drill => held.simulate_drill(&[op]),
        Kind::Left => held.simulate(&[op]),
        Kind::Sure => stock_sim::simulate_sure(column(held)?, &[op]).map_err(|e| e.to_string()),
    }
}

fn cut_batch(kind: Kind, held: &mut Held, runs: &[Run]) -> Result<(), String> {
    match kind {
        Kind::Left => {
            let atoms: Vec<_> = runs.iter().map(|r| (r.atom(), r.cutter.drill)).collect();
            super::simulate_ahead(held, &atoms)
        }
        Kind::Sure => {
            let atoms: Vec<_> = runs.iter().map(Run::atom).collect();
            stock_sim::simulate_sure(column(held)?, &atoms).map_err(|e| e.to_string())
        }
    }
}
