//! The conditional project file step of the per-operation spindle speed
//! override (#5172). Own design note: the conditional-step pattern of
//! `file.rs`.

use super::floor_stock_version::FLOOR_STOCK_PROJECT_VERSION;
use super::file::{
    COARSE_CAUSE_PROJECT_VERSION, CONTOUR_FINISH_PROJECT_VERSION, MODEL_GROUP_PROJECT_VERSION,
    PREDRILLED_ONLY_PROJECT_VERSION, PROJECT_VERSION, RETRACT_FEED_PROJECT_VERSION,
    TRUNNION_MOUNT_PROJECT_VERSION, WCS_FROM_PIVOT_PROJECT_VERSION,
};
use super::shared_geometry_dto::SHARED_GEOMETRY_PROJECT_VERSION;
use super::wcs_pick::DOC_WORK_OFFSET_PROJECT_VERSION;

/// v100 (#5172), conditional: an operation states a per-operation spindle
/// speed override (`spindle_rpm`). An older reader accepts v88 to v91 and
/// v93 to v99, and ignores the unknown key: it would drop the override and
/// post the tool's speed (a wrong S word). It must refuse the file by its
/// version instead. Files without an override keep the version they had.
/// A v100 file has the current PROJECT_VERSION shape plus the key, and may
/// also hold the v89, v90, v91 and v93 to v99 records (`apply.rs`). The
/// step stands above v99 so that each reader of an earlier step, the
/// coarse_cause, shared geometry, WCS-from-pivot, floor stock and document
/// work-offset readers included, refuses it. The step was v92, v95, v97,
/// v98 and v99 on the unmerged heads of its PR; v92 stays a number that
/// this build does not read, v95 is #4670's coarse_cause, v96 is #5985's
/// shared geometry, v97 is #5455's WCS-from-pivot step, v98 is #4718's
/// floor stock step and v99 is #6132's document work-offset step (merged
/// first, so it holds v99; `wcs_pick.rs`).
pub const OP_SPINDLE_RPM_PROJECT_VERSION: u32 = 100;
const _: () = assert!(
    OP_SPINDLE_RPM_PROJECT_VERSION > DOC_WORK_OFFSET_PROJECT_VERSION
        && OP_SPINDLE_RPM_PROJECT_VERSION > FLOOR_STOCK_PROJECT_VERSION
        && OP_SPINDLE_RPM_PROJECT_VERSION > WCS_FROM_PIVOT_PROJECT_VERSION
        && OP_SPINDLE_RPM_PROJECT_VERSION > SHARED_GEOMETRY_PROJECT_VERSION
        && OP_SPINDLE_RPM_PROJECT_VERSION > COARSE_CAUSE_PROJECT_VERSION
        && OP_SPINDLE_RPM_PROJECT_VERSION > PREDRILLED_ONLY_PROJECT_VERSION
        && OP_SPINDLE_RPM_PROJECT_VERSION > RETRACT_FEED_PROJECT_VERSION
        && OP_SPINDLE_RPM_PROJECT_VERSION > MODEL_GROUP_PROJECT_VERSION
        && OP_SPINDLE_RPM_PROJECT_VERSION > CONTOUR_FINISH_PROJECT_VERSION
        && OP_SPINDLE_RPM_PROJECT_VERSION > TRUNNION_MOUNT_PROJECT_VERSION,
    "the per-operation spindle speed step of #5172 must stand above every other conditional step"
);

/// The newer of `prev` and the v100 step: the last link of
/// `NEWEST_PROJECT_VERSION` (`file.rs`).
pub(super) const fn newest_with(prev: u32) -> u32 {
    if OP_SPINDLE_RPM_PROJECT_VERSION > prev { OP_SPINDLE_RPM_PROJECT_VERSION } else { prev }
}

/// The version a loaded file reads as (#5172): the v100 step adds
/// `spindle_rpm` to the current project shape, so it reads natively. Such
/// a file may also hold the v91 and v93 to v99 records, which the DTOs
/// read natively too. Each other version passes through.
pub(super) fn read_natively(version: u32) -> u32 {
    if version == OP_SPINDLE_RPM_PROJECT_VERSION && OP_SPINDLE_RPM_PROJECT_VERSION > PROJECT_VERSION {
        PROJECT_VERSION
    } else {
        version
    }
}

// v100 is not the next ladder number either. If PROJECT_VERSION moves, a v100
// file (the v88 shape plus the key) would read as the new version and skip
// its migrations. Stop the build so that a person maps v100 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v100 (#5172) reads as the v88 shape: map the per-operation spindle speed step again when PROJECT_VERSION moves"
);
