//! Cached [`operation::stale_reason`] lookup for [`super::rows`].
//!
//! Frame cost law: keyed on the document revision and full stale-reason inputs
//! (never `doc_version` alone), retaining zero still-frame rebuilds while
//! invalidating cleanly across geometry edits, parameter changes, and undo.

use std::cell::{Cell, RefCell};
use std::sync::{Arc, Weak};

use camcraft_app::geometry::{Aabb, Triangle};
use camcraft_app::model;
use camcraft_app::operation;
use camcraft_app::schema::Operation;
use camcraft_app::tools::Tool;
use flecs_ecs::prelude::Entity;

use crate::state::State;

const CAP: usize = 32;

#[derive(Clone, PartialEq)]
struct EntitySig {
    name: String,
    rev: u64,
    facets: Option<(usize, usize)>,
    sketch_ptr: Option<usize>,
}

#[derive(Clone, PartialEq)]
struct Key {
    docs: u64,
    name: String,
    op: Option<Operation>,
    tool: Option<Tool>,
    stock: Option<Aabb>,
    entities: Vec<EntitySig>,
}

struct Entry {
    key: Key,
    weak_facets: Vec<Weak<[Triangle]>>,
    why: String,
}

thread_local! {
    static MEMO: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    static BUILDS: Cell<u64> = const { Cell::new(0) };
}

fn key_of(state: &State, e: &Entity, name: &str) -> (Key, Vec<Weak<[Triangle]>>) {
    let w = &state.world;
    let op = model::operation_of(w, e);
    let setup = op.as_ref().and_then(|o| o.setup.as_deref());
    let tool = op
        .as_ref()
        .and_then(|o| model::find_by_name(w, &o.tool))
        .and_then(|te| model::tool_of(w, &te));
    let stock = model::stock_world_aabb_for(w, setup);
    let mut weak_facets = Vec::new();
    let entities = model::named_entities(w)
        .into_iter()
        .map(|(ename, ent)| {
            let rev = model::rev_of(w, &ent);
            let facets = model::facets_of(w, &ent).map(|tris| {
                let ptr = Arc::as_ptr(&tris) as *const () as usize;
                let len = tris.len();
                weak_facets.push(Arc::downgrade(&tris));
                (ptr, len)
            });
            let sketch_ptr = camcraft_app::sketch::sketch_of(w, &ent)
                .map(|s| Arc::as_ptr(&s.data) as *const () as usize);
            EntitySig {
                name: ename,
                rev,
                facets,
                sketch_ptr,
            }
        })
        .collect();
    let key = Key {
        docs: state.doc_version,
        name: name.to_owned(),
        op,
        tool,
        stock,
        entities,
    };
    (key, weak_facets)
}

/// Cached stale reason for a `Word::Stale` operation row or pill.
pub(crate) fn reason_of(state: &State, e: &Entity, name: &str) -> String {
    let (key, weak_facets) = key_of(state, e, name);
    let hit = MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        memo.retain(|entry| entry.weak_facets.iter().all(|w| w.strong_count() > 0));
        let i = memo.iter().position(|entry| entry.key == key)?;
        let entry = memo.remove(i);
        let why = entry.why.clone();
        memo.push(entry);
        Some(why)
    });
    if let Some(why) = hit {
        return why;
    }
    let _span = crate::frame_cost::span("ui/issues.stale_reason");
    BUILDS.with(|n| n.set(n.get().saturating_add(1)));
    let why = operation::stale_reason(&state.world, e)
        .unwrap_or_else(|| "its inputs changed".to_owned());
    MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        if memo.len() >= CAP {
            memo.remove(0);
        }
        memo.push(Entry {
            key,
            weak_facets,
            why: why.clone(),
        });
    });
    why
}

/// Drop every kept reason (#6629): a closed or replaced document's rows
/// never show again, and each entry's `Weak` handles would keep the old
/// meshes' allocations alive until the next stale row. The memo is the
/// UI thread's own, and the document is replaced on that thread.
pub(crate) fn forget_document() {
    MEMO.with(|memo| memo.borrow_mut().clear());
}

/// Whether a kept reason on this thread names the allocation `w` points at.
#[cfg(test)]
pub(crate) fn holds(w: &Weak<[Triangle]>) -> bool {
    MEMO.with(|memo| memo.borrow().iter().any(|e| e.weak_facets.iter().any(|v| Weak::ptr_eq(v, w))))
}

/// The reasons kept on this thread.
#[cfg(test)]
pub(crate) fn kept() -> usize {
    MEMO.with(|memo| memo.borrow().len())
}

/// Rebuilds performed by [`reason_of`] on this thread, for frame-cost counter tests.
#[cfg(test)]
pub(crate) fn stale_reason_builds() -> u64 {
    BUILDS.with(Cell::get)
}
