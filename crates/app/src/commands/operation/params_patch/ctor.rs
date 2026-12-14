//! The patch constructors of the operation commands (#6883): a new or an
//! edited operation from a JSON params patch. The patch is read and checked
//! here, so that each front end gets the same refusals by name: an unknown
//! key (the typed round trip) and a stepover that the strategy never reads
//! (#5619). The refusal text is the patch reader's own, with no prefix.
//!
//! Provenance: our own command doors over this project's params patch.

use flecs_ecs::prelude::World;
use serde_json::Value;

use crate::commands::{CommandError, CreateOperation, EditOperationParams};
use crate::model;
use crate::operation::{OpParams, SrcRef};

/// Does the patch name an entry (#3863)?
fn names_entry(patch: &Value) -> bool {
    patch.as_object().is_some_and(|p| p.contains_key("entry"))
}

/// The diameter (mm) of the library tool `tool`, if there is one.
fn tool_diameter(world: &World, tool: &str) -> Option<f64> {
    model::find_by_name(world, tool)
        .and_then(|e| model::tool_of(world, &e))
        .map(|t| t.diameter)
}

/// `patch` over `base`, then the stepover law: both refusals as plain text.
fn read_patch(
    base: &OpParams,
    patch: &Value,
    tool_d: Option<f64>,
) -> Result<OpParams, CommandError> {
    let next = super::patched_with(base, patch, tool_d).map_err(CommandError::Needs)?;
    super::stepover_unread::refuse_unread(&next, patch).map_err(CommandError::Needs)?;
    Ok(next)
}

impl CreateOperation {
    /// A new operation from the draft `seed` and an optional params patch
    /// over it. The patch's tool diameter seeds a rest group that is turned
    /// on; a patch that names `entry` keeps it as stated (#3863).
    pub fn with_params_patch(
        world: &World,
        name: &str,
        tool: &str,
        src: SrcRef,
        seed: OpParams,
        patch: Option<&Value>,
    ) -> Result<Self, CommandError> {
        let Some(patch) = patch else {
            return Self::with_named_entry(world, name, tool, src, seed, false);
        };
        let params = read_patch(&seed, patch, tool_diameter(world, tool))?;
        Self::with_named_entry(world, name, tool, src, params, names_entry(patch))
    }
}

impl EditOperationParams {
    /// Edit the operation `key` by a params patch over its current
    /// parameters. Its own tool seeds a rest group that is turned on (#5857).
    pub fn with_params_patch(
        world: &World,
        key: &str,
        patch: &Value,
    ) -> Result<Self, CommandError> {
        let op = model::find_by_name(world, key)
            .and_then(|e| model::operation_of(world, &e))
            .ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
        let next = read_patch(&op.params, patch, tool_diameter(world, &op.tool))?;
        Self::with_named_entry(world, key, next, names_entry(patch))
    }
}
