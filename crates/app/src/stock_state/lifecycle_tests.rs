//! Provenance: document lifetime and cache ownership from the #6555 design.

use std::sync::Arc;

#[test]
fn stock_chain_world_destruction_releases_cache() {
    let mut other_context = 1u8;
    let world = crate::world::new_world();
    let store = super::store::of(&world);
    let weak = Arc::downgrade(&store);
    let ctx = (&raw mut other_context).cast();
    world.set_context(ctx, None);

    let same_store = super::store::of(&world);
    assert!(Arc::ptr_eq(&store, &same_store));
    assert_eq!(world.context(), ctx);
    drop(same_store);
    drop(store);
    assert!(weak.upgrade().is_some());
    drop(world);
    assert!(weak.upgrade().is_none());
}
