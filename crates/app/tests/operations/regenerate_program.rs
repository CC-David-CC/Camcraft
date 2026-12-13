//! #6827: whole-program regeneration, using the project's own operation and history fixtures.

use super::*;
use camcraft_app::commands::{ProgramBatch, RecordGenerationFailure, RegenerateProgram};

fn add_face(world: &World, history: &mut History, name: &str, tool: &str) {
    let op = CreateOperation::new(world, name, tool, SrcRef::Stock, face_params());
    history.execute(world, op.expect("create face"));
}

#[test]
fn a_clean_path_and_its_ungenerated_follower_rebuild_in_one_undo_step() {
    let (world, mut history) = face_world();
    let first = model::find_by_name(&world, "Face1").expect("face");
    let good = cache(&world, "Face1").expect("generated path");
    // Simulate an outdated result that the input stamp cannot detect.
    // Its signature also changes the inputs read by the next operation.
    let mut short = good.path.clone();
    short.moves.truncate(1);
    let old = Toolpath::new(short, good.warnings.clone());
    assert_ne!(old.path_sig(), good.path_sig());
    first.entity_view(&world).set(old.clone());
    add_face(&world, &mut history, "Face2", "EM-0400-2FL");
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);
    assert_eq!(status(&world, "Face2"), OpStatus::Never);
    assert!(RegenerateAll::new(&world).is_empty(), "neither is stale");

    let before = history.done_len();
    let cmd = RegenerateProgram::new(&world);
    assert!(cmd.refusals().is_empty(), "{:?}", cmd.refusals());
    assert_eq!(cmd.regenerated(), 2);
    assert!(!cmd.is_empty());
    assert_eq!(cache(&world, "Face1").as_ref(), Some(&old));
    assert_eq!(cache(&world, "Face2"), None);

    history.execute(&world, cmd);
    assert_eq!(history.done_len(), before + 1);
    assert_eq!(cache(&world, "Face1").as_ref(), Some(&good));
    assert_eq!(status(&world, "Face2"), OpStatus::Ok, "reads the rebuilt first path");
    let second = cache(&world, "Face2").expect("new path");
    assert!(history.undo(&world));
    assert_eq!(cache(&world, "Face1"), Some(old));
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);
    assert_eq!(cache(&world, "Face2"), None);
    assert_eq!(status(&world, "Face2"), OpStatus::Never);
    assert!(history.redo(&world));
    assert_eq!(cache(&world, "Face1"), Some(good));
    assert_eq!(cache(&world, "Face2"), Some(second));
    assert_eq!(status(&world, "Face2"), OpStatus::Ok);
}

#[test]
fn every_refusal_is_named_and_a_later_operation_still_runs() {
    let (world, mut history) = face_world();
    add_face(&world, &mut history, "Face2", "EM-0400-2FL");
    add_tool(&world, &mut history, "EM-0600-4FL");
    add_face(&world, &mut history, "Face3", "EM-0600-4FL");
    history.execute(&world, DeleteEntity::new(&world, "EM-0400-2FL").expect("delete tool"));
    let old = cache(&world, "Face1");
    let cmd = RegenerateProgram::new(&world);
    assert_eq!(cmd.refusals().len(), 2, "{:?}", cmd.refusals());
    for name in ["Face1", "Face2"] {
        assert!(cmd.refusals().iter().any(|(op, why)| op == name && why.contains("EM-0400-2FL")),
            "{name}: {:?}", cmd.refusals());
    }
    assert_eq!(cmd.regenerated(), 1);
    history.execute(&world, cmd);
    assert_eq!(cache(&world, "Face1"), old);
    assert_ne!(status(&world, "Face1"), OpStatus::Ok);
    assert_eq!(cache(&world, "Face2"), None);
    assert_eq!(status(&world, "Face3"), OpStatus::Ok);
    assert!(history.undo(&world));
    assert_eq!(cache(&world, "Face3"), None);
}

#[test]
fn a_refused_clean_operation_loses_its_success_stamp_until_undo() {
    let (world, mut history) = face_world();
    let first = model::find_by_name(&world, "Face1").expect("face");
    let old = cache(&world, "Face1");
    // As in tool_after_state: an old job can carry a matching stamp
    // even though the operation now fails the tool-family check.
    history.execute(&world, DeleteEntity::new(&world, "EM-0400-2FL").expect("delete mill"));
    let blade = AddTool::new(&world, "EM-0400-2FL", catalog_tool("GT-0200"));
    history.execute(&world, blade.expect("replace tool"));
    let mut op = model::operation_of(&world, &first).expect("face");
    op.stamp = operation::op_stamp(&world, &op, "Face1");
    first.entity_view(&world).set(op.clone());
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);

    let cmd = RegenerateProgram::new(&world);
    assert_eq!(cmd.regenerated(), 0);
    assert!(matches!(cmd.refusals(), [(name, why)] if name == "Face1" && why.contains("grooving blade")));
    assert!(!cmd.is_empty(), "the failure record is undoable");
    assert_eq!(status(&world, "Face1"), OpStatus::Ok, "nothing written before apply");
    history.execute(&world, cmd);
    assert_eq!(cache(&world, "Face1"), old);
    assert_eq!(status(&world, "Face1"), OpStatus::Failed);
    assert_eq!(model::operation_of(&world, &first).expect("face").stamp, None);
    assert!(history.undo(&world));
    assert_eq!(model::operation_of(&world, &first), Some(op));
    assert_eq!(operation::failure_of(&world, &first), None);
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);
}

#[test]
fn undo_of_a_successful_retry_restores_the_failure_record() {
    let (world, mut history) = face_world();
    let first = model::find_by_name(&world, "Face1").expect("face");
    let err = CommandError::Machining("Face1: earlier failure".into());
    history.execute(&world, RecordGenerationFailure::new(&world, "Face1", &err).expect("record"));
    let record = operation::failure_of(&world, &first).expect("failure");
    assert_eq!(status(&world, "Face1"), OpStatus::Failed);
    let cmd = RegenerateProgram::new(&world);
    assert_eq!(operation::failure_of(&world, &first).as_ref(), Some(&record));
    history.execute(&world, cmd);
    assert_eq!(operation::failure_of(&world, &first), None);
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);
    assert!(history.undo(&world));
    assert_eq!(operation::failure_of(&world, &first), Some(record));
    assert_eq!(status(&world, "Face1"), OpStatus::Failed);
}

#[test]
fn a_stock_edit_invalidates_a_finished_program_round() {
    let (world, mut history) = face_world();
    let old = cache(&world, "Face1");
    let mut batch = ProgramBatch::new(&world);
    let result = batch.next_round(&world).expect("clean face stages").finish();
    assert!(batch.still_current(&world, &result));
    // The operation itself is unchanged. Check the inputs it read too.
    box_stock(&world, &mut history, 64.0, 60.0, 20.0);
    assert!(!batch.still_current(&world, &result));
    assert_eq!(cache(&world, "Face1"), old);
    assert_eq!(status(&world, "Face1"), OpStatus::Stale);
}

#[test]
fn cancelling_after_a_round_leaves_no_intermediate_writes() {
    let (world, mut history) = face_world();
    let err = CommandError::Machining("Face1: earlier failure".into());
    history.execute(&world, RecordGenerationFailure::new(&world, "Face1", &err).expect("record"));
    add_face(&world, &mut history, "Face2", "EM-0400-2FL");
    let before = history.top_id();
    let old = cache(&world, "Face1");
    let mut batch = ProgramBatch::new(&world);
    let first = batch.next_round(&world).expect("first round");
    assert_eq!(first.names().collect::<Vec<_>>(), ["Face1"]);
    batch.land(&world, first.finish());
    let second = batch.next_round(&world).expect("dependent round");
    assert_eq!(second.names().collect::<Vec<_>>(), ["Face2"]);
    let result = second.finish();
    assert!(batch.still_current(&world, &result));
    drop(batch);
    assert_eq!(history.top_id(), before);
    assert_eq!(cache(&world, "Face1"), old);
    assert_eq!(status(&world, "Face1"), OpStatus::Failed);
    assert_eq!(cache(&world, "Face2"), None);
    assert_eq!(status(&world, "Face2"), OpStatus::Never);
}

#[test]
fn an_empty_program_has_no_work_or_refusals() {
    let cmd = RegenerateProgram::new(&new_world());
    assert!(cmd.is_empty());
    assert_eq!(cmd.regenerated(), 0);
    assert!(cmd.refusals().is_empty());
}
