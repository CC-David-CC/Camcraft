//! The earlier operations that supply a rest reading's stock (#6386), cached
//! on `State`. Provenance: our own UI over `camcraft_app::rest::rest_sources`,
//! the generator's chain filtered on `cut`; no vendor material consulted.
//!
//! The key is the input the list is a function of: the operation, its
//! effective setup and `prior_digest`, the hash of the cut paths ahead (the
//! same digest the operation's stamp reads; it moves with a name, an order,
//! a regenerated path or a refused carry). A still frame walks no chain.

use camcraft_app::rest;
use flecs_ecs::prelude::World;

type Sources = Result<Vec<String>, String>;
/// Operation name, effective setup and the digest of the cut paths ahead.
type Key = (String, Option<String>, Option<u64>);

#[derive(Default)]
pub(crate) struct RestSourcesCache {
    entry: Option<(Key, Sources)>,
    #[cfg(test)]
    builds: usize,
}

impl RestSourcesCache {
    /// The names of the earlier operations that cut, or the carry refusal.
    pub(crate) fn read(&mut self, world: &World, name: &str, setup: Option<&str>) -> Sources {
        let _span = crate::frame_cost::span("ui/properties.op.fields.rest_sources");
        let key = (name.to_owned(), setup.map(str::to_owned), rest::prior_digest(world, name, setup));
        if let Some((k, v)) = &self.entry
            && *k == key
        {
            return v.clone();
        }
        let v = rest::rest_sources(world, name, setup);
        self.entry = Some((key, v.clone()));
        #[cfg(test)]
        {
            self.builds += 1;
        }
        v
    }

    #[cfg(test)]
    pub(crate) fn builds(&self) -> usize {
        self.builds
    }
}
