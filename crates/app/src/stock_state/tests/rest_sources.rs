//! Provenance: #6386, the rest source names read from the generator's own chain.

use super::{TOOL_RADIUS, add_op, blank, op_name, pass, set_path};
use crate::rest::{prior_digest, rest_sources};
use crate::tools::ToolKind;

#[test]
fn the_sources_are_the_cutting_operations_ahead_in_program_order() {
    let world = blank();
    add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
    let uncut = add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![]);
    add_op(&world, 2, ToolKind::Probe, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
    add_op(&world, 3, ToolKind::EndMill, TOOL_RADIUS, vec![pass(1.0, 1.0)]);
    add_op(&world, 4, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.5, 1.0)]);
    let name = op_name(4);

    let got = rest_sources(&world, &name, None).expect("a plain chain reads");
    assert_eq!(got, [op_name(0), op_name(3)], "an op that cut nothing and a probe are no source");

    // The names and the digest of the stamp move together: the op that
    // starts to cut joins the list in the same step the digest moves.
    let before = prior_digest(&world, &name, None);
    set_path(&world, uncut, vec![pass(0.0, 1.0)]);
    assert_ne!(prior_digest(&world, &name, None), before);
    let got = rest_sources(&world, &name, None).expect("reads");
    assert_eq!(got, [op_name(0), op_name(1), op_name(3)]);
    // An operation behind the consumer is never a source.
    assert!(!rest_sources(&world, &op_name(0), None).expect("reads").contains(&op_name(3)));
}

#[test]
fn no_cutting_operation_ahead_gives_no_source_and_no_digest() {
    let world = blank();
    add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![]);
    add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
    let name = op_name(1);
    assert_eq!(rest_sources(&world, &name, None), Ok(Vec::new()));
    assert_eq!(prior_digest(&world, &name, None), None, "the generator reads no mask either");
}
