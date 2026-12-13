//! #6822: 2D Contour `links` stay-down ramp and omitted `links` defaults over MCP:
//! create, merge-patch update, `null` reset, and unknown-key refusals.
//! Provenance: our own operation and its MCP patch contract (RFC 7396).
//!
//! Gate map: covers app::mcp::edit (patched, add_operation, edit_operation),
//! app::project::links (links_full_dto, contour_links_dto),
//! app::project::approach (approach_full_dto).

use super::Client;
use serde_json::{Value, json};

fn setup_client() -> Client {
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 50.0, "dz": 10.0 }, "origin": [40.0, 25.0, -10.0] }));
    c.ok("add_tool", json!({ "catalog": "EM-0200-2FL", "name": "E" }));
    c
}

fn op_params(c: &mut Client, name: &str) -> Value {
    c.ok("get_job", json!({}))["operations"]
        .as_array()
        .and_then(|ops| ops.iter().find(|o| o["name"] == name))
        .expect("named operation")["params"]
        .clone()
}

#[test]
fn contour_add_operation_accepts_listed_links_for_stay_down_ramp() {
    let mut c = setup_client();
    // Exact repro from #6822: listed `links` encoding vs equivalent `level_link`.
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_links",
            "params": { "links": { "transition": "ramp", "level": "keep_down", "ramp_angle": 2.5 } }
        }),
    );
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_legacy",
            "params": { "level_link": "stay_down_ramp", "ramp_angle": 2.5 }
        }),
    );
    assert_eq!(op_params(&mut c, "C_links"), op_params(&mut c, "C_legacy"));

    // Omitting `ramp_angle` inside `links` (keeping default 3.0) also stays valid.
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_default_angle",
            "params": { "links": { "transition": "ramp", "level": "keep_down" } }
        }),
    );
    let p = &op_params(&mut c, "C_default_angle")["contour"];
    assert_eq!(p["level_link"], json!("stay_down_ramp"), "{p}");
    assert!(p.get("ramp_angle").is_none(), "default 3.0 stays omitted in project JSON: {p}");
}

#[test]
fn contour_edit_operation_updates_and_resets_stay_down_ramp_links() {
    let mut c = setup_client();
    c.ok(
        "add_operation",
        json!({
            "kind": "2D Contour",
            "tool": "E",
            "name": "C1",
            "params": { "links": { "transition": "ramp", "level": "keep_down", "ramp_angle": 2.5 } }
        }),
    );

    // Partial `links` update keeps the rest of the stay-down ramp state.
    c.ok("edit_operation", json!({ "name": "C1", "params": { "links": { "ramp_angle": 4.0 } } }));
    let p = &op_params(&mut c, "C1")["contour"];
    assert_eq!(p["level_link"], json!("stay_down_ramp"), "{p}");
    assert_eq!(p["ramp_angle"], json!(4.0), "{p}");

    // Clearing `links.transition` keeps `links.level: keep_down`.
    c.ok("edit_operation", json!({ "name": "C1", "params": { "links": { "transition": null } } }));
    let p = &op_params(&mut c, "C1")["contour"];
    assert_eq!(p["links"]["level"], json!("keep_down"), "{p}");
    assert_eq!(p["links"]["ramp_angle"], json!(4.0), "{p}");
    assert!(p["links"].get("transition").is_none(), "{p}");

    // Resetting `links` to null restores default Planar links, even from stay_down_ramp.
    c.ok("edit_operation", json!({ "name": "C1", "params": { "links": { "transition": "ramp", "level": "keep_down", "ramp_angle": 2.5 } } }));
    assert_eq!(op_params(&mut c, "C1")["contour"]["level_link"], json!("stay_down_ramp"));
    c.ok("edit_operation", json!({ "name": "C1", "params": { "links": null } }));
    let p = &op_params(&mut c, "C1")["contour"];
    assert!(p.get("links").is_none() && p.get("level_link").is_none(), "reset to defaults: {p}");
}

#[test]
fn explicit_default_links_and_unknown_link_keys_follow_contract() {
    let mut c = setup_client();
    // Explicit default values on `links`, `links.approach`, and legacy `level_link`/`ramp_angle` are accepted.
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_defaults",
            "params": {
                "level_link": "retract_reenter",
                "ramp_angle": 3.0,
                "links": {
                    "level": "clearance",
                    "pass": "retract",
                    "ramp_angle": 3.0,
                    "approach": { "ramp_to_depth": false, "control_comp": false }
                }
            }
        }),
    );
    c.ok(
        "add_operation",
        json!({
            "kind": "pocket",
            "tool": "E",
            "name": "P_defaults",
            "params": {
                "links": {
                    "level": "clearance",
                    "pass": "retract",
                    "approach": { "ramp_to_depth": false, "wear_comp": false }
                }
            }
        }),
    );

    // Unknown keys inside `links` or `links.approach`, and `links` on an unlinked op, stay refused.
    let before = c.ok("get_job", json!({}));
    for (tool_call, args, expected_path) in [
        (
            "add_operation",
            json!({ "kind": "contour", "tool": "E", "name": "Bad1", "params": { "links": { "transition": "ramp", "bogus": 1 } } }),
            "links.bogus",
        ),
        (
            "edit_operation",
            json!({ "name": "C_defaults", "params": { "links": { "approach": { "bogus": 1 } } } }),
            "links.approach.bogus",
        ),
        (
            "add_operation",
            json!({ "kind": "face", "tool": "E", "name": "BadFace", "params": { "links": { "level": "keep_down" } } }),
            "links",
        ),
    ] {
        let msg = c.refused(tool_call, args);
        assert!(msg.contains(expected_path), "expected {expected_path} in: {msg}");
    }
    assert_eq!(c.ok("get_job", json!({})), before, "refused patches change nothing");
}
