#![allow(unused)]
#![allow(clippy::approx_constant)]

wit_bindgen::generate!({
    path: "wit",
    world: "panel-dialog-plugin",
});

mod airfoil;
mod catalog;

use std::collections::HashMap;

use craft::plugin::commands;
use craft::plugin::forms;
use craft::plugin::types::{Datum, FieldFailure, PluginError, Value as Cell};
use craft::plugin::ui::{
    self, ButtonSpec, Column, Declarations, DockZone, Layout, Node, PanelSpec, SelectionMode,
    TableSpec, UiEvent, Widget,
};
use exports::craft::plugin::entry::Guest;
use serde_json::{json, Map, Value};

const DEFAULT_POINTS: i64 = 80;
const MIN_POINTS: i64 = 16;
const MAX_POINTS: i64 = 200;
const MAX_TE_POINTS: i64 = 64;

/// What happens at the trailing edge of the drawn profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TeMode {
    /// Leave the profile's own trailing edge as it comes from the source.
    Keep,
    /// Join the two surfaces, with a straight segment when they do not meet.
    Closed,
    /// Leave the two surfaces unjoined.
    Open,
}

impl TeMode {
    fn as_str(self) -> &'static str {
        match self {
            TeMode::Keep => "keep",
            TeMode::Closed => "closed",
            TeMode::Open => "open",
        }
    }

    /// Whether the mode uses `te_gap` at all.
    fn uses_gap(self) -> bool {
        !matches!(self, TeMode::Keep)
    }

    /// Whether the two surfaces are joined by a closing segment.
    fn joins(self) -> bool {
        !matches!(self, TeMode::Open)
    }
}

struct Plugin;

impl Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let params: Value = serde_json::from_str(&params).map_err(|e| invalid("params", e))?;
        let reply = match entry.as_str() {
            "create" => create(&params)?,
            "rebuild" => rebuild(&params)?,
            "panel" => airfoil_panel()?,
            "new" => open_create()?,
            "edit" => open_update(&params)?,
            other => return Err(invalid("entry", format!("no entry named `{other}`"))),
        };
        Ok(reply.to_string())
    }
}

impl exports::craft::plugin::dialog_provider::Guest for Plugin {
    fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
        let values: Value = serde_json::from_str(&values).map_err(|e| invalid("values", e))?;
        let reply = match entry.as_str() {
            "rebuild" => prefill(&values)?,
            "create" => create_hints(&values)?,
            _ => json!({}),
        };
        Ok(reply.to_string())
    }
}

impl exports::craft::plugin::ui_provider::Guest for Plugin {
    fn describe() -> Declarations {
        let column = |key: &str, label: &str| Column {
            key: key.into(),
            label: label.into(),
            unit: None,
        };
        let table = TableSpec {
            bind: "/airfoils".into(),
            row_id: "name".into(),
            columns: vec![
                column("name", "Sketch"),
                column("profile", "Profile"),
                column("points", "Points"),
                column("edit", "Edit"),
            ],
            select: SelectionMode::Single,
            on_select: Some("edit".into()),
            on_edit: None,
        };
        let nodes = vec![
            Node {
                widget: Widget::Group(vec![1, 2]),
            },
            Node {
                widget: Widget::Toolbar(vec![
                    ButtonSpec {
                        label: "Airfoil".into(),
                        icon: Some("plus".into()),
                        entry: "new".into(),
                    },
                    ButtonSpec {
                        label: "Refresh".into(),
                        icon: None,
                        entry: "panel".into(),
                    },
                ]),
            },
            Node {
                widget: Widget::Table(table),
            },
        ];
        let panel = PanelSpec {
            id: "airfoils".into(),
            title: "Airfoil Sketches".into(),
            zones: vec![DockZone::Right, DockZone::Bottom],
            layout: Layout { root: 0, nodes },
        };
        Declarations {
            ui_version: 1,
            panels: vec![panel],
            workspaces: vec![],
        }
    }

    fn on_event(_event: UiEvent) -> Result<(), PluginError> {
        Ok(())
    }

    fn on_enter(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }

    fn on_exit(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Create
// ---------------------------------------------------------------------------

fn create(params: &Value) -> Result<Value, PluginError> {
    let preview = is_preview()?;
    let existing = boolean(params, "existing", false);
    let mut named = string(params, "named_airfoil", "");
    let airfoil = string(params, "airfoil", "NACA 2412");
    let coordinates = string(params, "coordinates", "");
    let chord = number(params, "chord", 100.0);
    let tilt = number(params, "tilt", 0.0);
    let origin_x = number(params, "origin_x", 0.0);
    let origin_y = number(params, "origin_y", 0.0);
    let points = integer(params, "points", DEFAULT_POINTS);
    let te_mode = parse_te_mode(&string(params, "te_mode", "keep"))?;
    let te_gap = number(params, "te_gap", 0.0);
    let te_points = integer(params, "te_points", 0);
    let user_flip = boolean(params, "flip", false);

    if chord <= 0.0 || !chord.is_finite() {
        return Err(invalid("chord", "the chord must be greater than zero"));
    }
    validate_points(points)?;
    validate_trailing_edge(te_mode, te_gap, chord)?;
    validate_te_points(te_points)?;

    // "Add your own coordinates" is the `custom` profile choice. Callers that
    // still pass `airfoil: "custom"` keep the old behaviour through `build`.
    let adding_custom = named.eq_ignore_ascii_case("custom");
    if adding_custom {
        named.clear();
    }
    let profile_text = if adding_custom {
        "custom"
    } else {
        airfoil.as_str()
    };
    let mut profile =
        airfoil::build(&named, profile_text, &coordinates, points as usize).map_err(|e| {
            e.into_plugin(if adding_custom {
                "coordinates"
            } else {
                "airfoil"
            })
        })?;
    if te_mode.uses_gap() {
        profile
            .set_trailing_edge_gap(te_gap, chord)
            .map_err(|e| e.into_plugin("te_gap"))?;
    }

    let mut inspection: Option<Value> = None;
    let (name, prefix, plane, plane_label, flip, picked) = if existing {
        let reference = sketch_ref(params).ok_or_else(|| {
            invalid(
                "sketch",
                "click a curve or profile of the sketch to add the airfoil to",
            )
        })?;
        let found = inspect_sketch(&reference)?;
        let name = found
            .get("name")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| invalid("sketch", "the selected sketch has no name"))?;
        let prefix = param_prefix(&name);
        inspection = Some(found);
        (name, prefix, Value::Null, Value::Null, user_flip, false)
    } else {
        let name = required_string(params, "name")?;
        validate_name(&name)?;
        let mut plane_choice = string(params, "plane", "");
        if plane_choice.is_empty() {
            plane_choice = "XZ".to_string();
        }
        let plane_choice = plane_choice.to_ascii_uppercase();
        let plane_name = string(params, "plane_name", "");
        let plane = plane_value(params, &plane_choice, &plane_name)?;
        let picked = plane_choice == "PICKED";
        let flip = if picked {
            false
        } else if plane_choice == "XZ" {
            !user_flip
        } else {
            user_flip
        };
        let plane_label = if plane_choice == "PICKED" {
            Value::String("picked face".to_string())
        } else if plane_choice == "CONSTRUCTION" {
            Value::String(plane_name.clone())
        } else {
            Value::String(plane_choice.clone())
        };
        let prefix = name.clone();
        (name, prefix, plane, plane_label, flip, picked)
    };

    let existing_params = list_parameters()?;
    let key_prefix = format!("{prefix}_");
    if let Some((key, _)) = existing_params
        .iter()
        .find(|(key, _)| key.starts_with(&key_prefix))
    {
        let field = if existing { "sketch" } else { "name" };
        if key == &format!("{prefix}_airfoil") {
            return Err(invalid(
                field,
                format!(
                    "`{name}` is already an airfoil sketch. Use Update Airfoil to redraw it, or choose another sketch."
                ),
            ));
        }
        return Err(invalid(
            field,
            format!("the parameter `{key}` already exists; choose a different sketch name."),
        ));
    }

    let chord_name = format!("{prefix}_chord");
    let tilt_name = format!("{prefix}_tilt");
    let origin_x_name = format!("{prefix}_origin_x");
    let origin_y_name = format!("{prefix}_origin_y");
    let points_name = format!("{prefix}_points");
    let airfoil_name = format!("{prefix}_airfoil");

    add_parameter(
        &chord_name,
        json!(chord),
        "mm",
        &format!(
            "Chord of the `{name}` airfoil sketch, in mm. The sketch's points reference it, so changing it scales the profile."
        ),
    )?;
    add_parameter(
        &tilt_name,
        json!(tilt),
        "deg",
        &format!(
            "Nose-up tilt of the `{name}` airfoil in degrees, about its origin (the leading edge). The sketch's points reference it, so changing it rotates the profile."
        ),
    )?;
    add_parameter(
        &origin_x_name,
        json!(origin_x),
        "mm",
        &format!(
            "Sketch-plane X of the `{name}` airfoil's origin (leading edge), in mm. The sketch's points reference it."
        ),
    )?;
    add_parameter(
        &origin_y_name,
        json!(origin_y),
        "mm",
        &format!(
            "Sketch-plane Y of the `{name}` airfoil's origin (leading edge), in mm. The sketch's points reference it."
        ),
    )?;
    add_parameter(
        &points_name,
        json!(points),
        "",
        &format!(
            "Points around the `{name}` airfoil profile; the leading edge is shared, and so is a trailing edge with a zero gap. Edit it, then run Update Airfoil to redraw."
        ),
    )?;
    add_parameter(
        &airfoil_name,
        json!(profile.canonical_name),
        "text",
        &format!(
            "Profile of the `{name}` airfoil sketch: a NACA 4/5-digit code, a named profile (MH 60, RG 15, ...), or `custom`. Edit it, then run Update Airfoil to redraw."
        ),
    )?;

    let mut parameter_names = vec![
        chord_name,
        tilt_name,
        origin_x_name,
        origin_y_name,
        points_name,
        airfoil_name,
    ];
    let te_mode_name = format!("{prefix}_te_mode");
    add_parameter(
        &te_mode_name,
        json!(te_mode.as_str()),
        "text",
        &te_mode_comment(&name),
    )?;
    parameter_names.push(te_mode_name);
    if te_mode.uses_gap() {
        let te_gap_name = format!("{prefix}_te_gap");
        add_parameter(&te_gap_name, json!(te_gap), "mm", &te_gap_comment(&name))?;
        parameter_names.push(te_gap_name);
    }
    if te_points > 0 {
        let te_points_name = format!("{prefix}_te_points");
        add_parameter(
            &te_points_name,
            json!(te_points),
            "",
            &te_points_comment(&name),
        )?;
        parameter_names.push(te_points_name);
    }
    if profile.canonical_name.eq_ignore_ascii_case("custom") {
        let coordinates_name = format!("{prefix}_coordinates");
        add_parameter(
            &coordinates_name,
            json!(coordinates),
            "text",
            &format!(
                "Custom Selig or Lednicer coordinates for the `{name}` airfoil. Used while `{prefix}_airfoil` is `custom`; run Update Airfoil after editing."
            ),
        )?;
        parameter_names.push(coordinates_name);
    }

    if existing {
        if flip {
            let plane = inspection
                .as_ref()
                .and_then(|value| value.get("plane"))
                .cloned()
                .ok_or_else(|| invalid("sketch", "the selected sketch has no plane"))?;
            run(
                "sketch.redefine",
                json!({ "sketch": name, "plane": plane, "flip": true }),
            )?;
        }
        run("sketch.edit", json!({ "sketch": name }))?;
    } else {
        let mut args = json!({ "plane": plane, "name": name, "flip": flip });
        if picked {
            // A face in another component: make the sketch in that component, as the
            // native Sketch tool does, instead of in the active one.
            args["activate_part"] = json!(true);
        }
        run("sketch.create", args)?;
    }
    let drawn = draw(&prefix, &profile, te_mode.joins(), te_points as usize)?;
    run("sketch.finish", json!({}))?;
    if preview {
        preview_surface(&name, &drawn.curves)?;
    }
    fit_preview(preview)?;

    Ok(json!({
        "sketch": name,
        "prefix": prefix,
        "airfoil": profile.canonical_name,
        "plane": plane_label,
        "flip": flip,
        "points": profile.total_points(),
        "trailing_edge": if profile.trailing_edge_closed { "closed" } else { "open" },
        "te_mode": te_mode.as_str(),
        "te_gap": if te_mode.uses_gap() { json!(te_gap) } else { Value::Null },
        "te_points": te_points,
        "added_to_existing": existing,
        "parameters": parameter_names,
    }))
}

// ---------------------------------------------------------------------------
// Rebuild an existing managed sketch
// ---------------------------------------------------------------------------

fn rebuild(params: &Value) -> Result<Value, PluginError> {
    let preview = is_preview()?;
    let reference = sketch_ref(params).ok_or_else(|| {
        invalid(
            "sketch",
            "select an airfoil sketch (click one of its curves)",
        )
    })?;
    let inspection = inspect_sketch(&reference)?;
    let name = inspection
        .get("name")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| invalid("sketch", "the selected sketch has no name"))?;
    let prefix = param_prefix(&name);

    let existing = list_parameters()?;
    let airfoil_key = format!("{prefix}_airfoil");
    if !existing.contains_key(&airfoil_key) {
        return Err(invalid(
            "sketch",
            format!(
                "`{name}` is not a managed airfoil sketch (no `{airfoil_key}` parameter). Use Create Airfoil Sketch first."
            ),
        ));
    }
    for suffix in ["chord", "tilt", "origin_x", "origin_y", "points"] {
        let key = format!("{prefix}_{suffix}");
        if !existing.contains_key(&key) {
            return Err(invalid(
                "sketch",
                format!("the airfoil sketch `{name}` is missing its `{key}` parameter; create it again."),
            ));
        }
    }

    let mut changes = Map::new();
    let mut chord_now = param_number(&existing, &format!("{prefix}_chord")).unwrap_or(0.0);
    let mut tilt_now = param_number(&existing, &format!("{prefix}_tilt")).unwrap_or(0.0);
    let mut origin_x_now = param_number(&existing, &format!("{prefix}_origin_x")).unwrap_or(0.0);
    let mut origin_y_now = param_number(&existing, &format!("{prefix}_origin_y")).unwrap_or(0.0);

    if let Some(value) = optional_number(params, "chord") {
        if !value.is_finite() || value <= 0.0 {
            return Err(invalid("chord", "the chord must be greater than zero"));
        }
        chord_now = value;
        changes.insert(format!("{prefix}_chord"), json!(value));
    }
    if let Some(value) = optional_number(params, "tilt") {
        if !value.is_finite() {
            return Err(invalid("tilt", "the tilt must be a finite number"));
        }
        tilt_now = value;
        changes.insert(format!("{prefix}_tilt"), json!(value));
    }
    if let Some(value) = optional_number(params, "origin_x") {
        if !value.is_finite() {
            return Err(invalid("origin_x", "the origin X must be a finite number"));
        }
        origin_x_now = value;
        changes.insert(format!("{prefix}_origin_x"), json!(value));
    }
    if let Some(value) = optional_number(params, "origin_y") {
        if !value.is_finite() {
            return Err(invalid("origin_y", "the origin Y must be a finite number"));
        }
        origin_y_now = value;
        changes.insert(format!("{prefix}_origin_y"), json!(value));
    }

    let mut current_airfoil = parameter_text(&existing[&airfoil_key]);
    let mut current_coordinates = existing
        .get(&format!("{prefix}_coordinates"))
        .map(parameter_text)
        .unwrap_or_default();
    let te_mode_key = format!("{prefix}_te_mode");
    let te_gap_key = format!("{prefix}_te_gap");
    let current_te_mode = existing
        .get(&te_mode_key)
        .map(parameter_text)
        .and_then(|text| parse_te_mode(&text).ok())
        .unwrap_or(TeMode::Keep);
    let current_te_gap = existing
        .get(&te_gap_key)
        .and_then(|parameter| parameter.get("value"))
        .and_then(Value::as_f64);
    let current_te_points = existing
        .get(&format!("{prefix}_te_points"))
        .and_then(|parameter| parameter.get("value"))
        .and_then(Value::as_f64)
        .map(|value| value.round().clamp(0.0, MAX_TE_POINTS as f64) as i64)
        .unwrap_or(0);

    let named = string(params, "named_airfoil", "");
    let adding_custom = named.eq_ignore_ascii_case("custom");
    let airfoil_text = string(params, "airfoil", "");
    let coordinates = string(params, "coordinates", "");
    let points_field = optional_integer(params, "points").unwrap_or(0);
    let flip = boolean(params, "flip", false);
    let te_mode_field = string(params, "te_mode", "");
    let te_mode_change = if te_mode_field.is_empty() {
        None
    } else {
        Some(parse_te_mode(&te_mode_field)?)
    };
    let te_gap_field = optional_number(params, "te_gap");
    let te_points_field = optional_integer(params, "te_points");
    let te_mode = te_mode_change.unwrap_or(current_te_mode);
    let te_gap = te_gap_field.or(current_te_gap).unwrap_or(0.0);
    let te_points = te_points_field.unwrap_or(current_te_points);

    // `custom` is the "Add your own coordinates" profile choice; a caller that
    // still passes `airfoil: "custom"` keeps the old behaviour.
    let custom_requested =
        adding_custom || (named.is_empty() && airfoil_text.eq_ignore_ascii_case("custom"));

    if !custom_requested && !named.is_empty() && !coordinates.is_empty() {
        return Err(invalid(
            "coordinates",
            "give either a named airfoil or custom coordinates, not both",
        ));
    }
    if !custom_requested
        && !airfoil_text.is_empty()
        && !airfoil_text.eq_ignore_ascii_case("custom")
        && !coordinates.is_empty()
    {
        return Err(invalid(
            "coordinates",
            "give either an airfoil name or custom coordinates, not both",
        ));
    }

    let coordinates_key = format!("{prefix}_coordinates");
    let coordinates_is_new = !existing.contains_key(&coordinates_key);
    let mut coordinates_to_add: Option<String> = None;

    if !custom_requested && !named.is_empty() {
        let (display, _) = catalog::lookup(&named)
            .ok_or_else(|| invalid("named_airfoil", format!("unknown named airfoil `{named}`")))?;
        current_airfoil = display.to_string();
        changes.insert(airfoil_key.clone(), json!(display));
    } else if !custom_requested
        && !airfoil_text.is_empty()
        && !airfoil_text.eq_ignore_ascii_case("custom")
    {
        let canonical =
            airfoil::canonical_name(&airfoil_text).map_err(|e| e.into_plugin("airfoil"))?;
        current_airfoil = canonical.clone();
        changes.insert(airfoil_key.clone(), json!(canonical));
    }

    if !coordinates.is_empty() {
        current_airfoil = "custom".to_string();
        current_coordinates = coordinates.clone();
        changes.insert(airfoil_key.clone(), json!("custom"));
        if coordinates_is_new {
            coordinates_to_add = Some(coordinates.clone());
        } else {
            changes.insert(coordinates_key.clone(), json!(coordinates));
        }
    }

    if custom_requested && coordinates.is_empty() {
        if current_coordinates.trim().is_empty() {
            return Err(invalid(
                "coordinates",
                format!(
                    "`{name}` has no custom coordinates yet; paste them in the Coordinates field."
                ),
            ));
        }
        current_airfoil = "custom".to_string();
        changes.insert(airfoil_key.clone(), json!("custom"));
    }

    let points = if points_field > 0 {
        validate_points(points_field)?;
        changes.insert(format!("{prefix}_points"), json!(points_field));
        points_field as usize
    } else {
        current_points(&existing, &prefix)
    };
    validate_trailing_edge(te_mode, te_gap, chord_now)?;
    validate_te_points(te_points)?;

    // Store the new trailing-edge choice, adding parameters to sketches made
    // before 0.5.0 instead of making them required.
    let te_mode_exists = existing.contains_key(&te_mode_key);
    let te_gap_exists = existing.contains_key(&te_gap_key);
    let te_points_key = format!("{prefix}_te_points");
    let te_points_exists = existing.contains_key(&te_points_key);
    let mut te_mode_to_add: Option<TeMode> = None;
    let mut te_gap_to_add: Option<f64> = None;
    let mut te_points_to_add: Option<i64> = None;
    match te_mode_change {
        Some(mode) if te_mode_exists => {
            changes.insert(te_mode_key.clone(), json!(mode.as_str()));
        }
        Some(mode) => te_mode_to_add = Some(mode),
        None if !te_mode_exists => te_mode_to_add = Some(current_te_mode),
        None => {}
    }
    if te_mode.uses_gap() {
        match te_gap_field {
            Some(gap) if te_gap_exists => {
                changes.insert(te_gap_key.clone(), json!(gap));
            }
            Some(gap) => te_gap_to_add = Some(gap),
            None if !te_gap_exists => te_gap_to_add = Some(te_gap),
            None => {}
        }
    }
    if let Some(points) = te_points_field {
        if te_points_exists {
            changes.insert(te_points_key.clone(), json!(points));
        } else if points > 0 {
            te_points_to_add = Some(points);
        }
    }

    let plane_choice = string(params, "plane", "").to_ascii_uppercase();
    let plane_name = string(params, "plane_name", "");
    let chosen_plane = if plane_choice.is_empty() {
        None
    } else {
        Some(plane_value(params, &plane_choice, &plane_name)?)
    };
    let picked = plane_choice == "PICKED";
    if picked && flip {
        return Err(invalid(
            "flip",
            "a picked face has its own up direction; uncheck Flip profile or keep the current plane",
        ));
    }
    let plane_label = if plane_choice.is_empty() {
        None
    } else if picked {
        Some("picked face".to_string())
    } else if plane_choice == "CONSTRUCTION" {
        Some(plane_name.clone())
    } else {
        Some(plane_choice.clone())
    };
    let redefine = if let Some(plane) = chosen_plane {
        Some(plane)
    } else if flip {
        inspection.get("plane").cloned()
    } else {
        None
    };

    // Build before changing anything.
    let mut profile = if current_airfoil.eq_ignore_ascii_case("custom") {
        airfoil::from_custom(&current_coordinates, points)
            .map_err(|e| e.into_plugin("coordinates"))?
    } else {
        airfoil::from_name(&current_airfoil, points).map_err(|e| e.into_plugin("airfoil"))?
    };
    if te_mode.uses_gap() {
        profile
            .set_trailing_edge_gap(te_gap, chord_now)
            .map_err(|e| e.into_plugin("te_gap"))?;
    }

    let curves = managed_curves(&inspection, &prefix);

    if !changes.is_empty() {
        run("parameters.change", json!({ "changes": changes }))?;
    }
    if let Some(mode) = te_mode_to_add {
        add_parameter(
            &te_mode_key,
            json!(mode.as_str()),
            "text",
            &te_mode_comment(&name),
        )?;
    }
    if let Some(gap) = te_gap_to_add {
        add_parameter(&te_gap_key, json!(gap), "mm", &te_gap_comment(&name))?;
    }
    if let Some(points) = te_points_to_add {
        add_parameter(&te_points_key, json!(points), "", &te_points_comment(&name))?;
    }
    if let Some(text) = coordinates_to_add {
        add_parameter(
            &coordinates_key,
            json!(text),
            "text",
            &format!(
                "Custom Selig or Lednicer coordinates for the `{name}` airfoil. Used while `{prefix}_airfoil` is `custom`; run Update Airfoil after editing."
            ),
        )?;
    }

    if let Some(plane) = redefine {
        let mut args = json!({ "sketch": name, "plane": plane });
        if flip {
            args["flip"] = json!(true);
        }
        run("sketch.redefine", args)?;
    }

    run("sketch.edit", json!({"sketch": name}))?;
    if !curves.is_empty() {
        run("sketch.delete", json!({"entities": curves}))?;
    }
    let drawn = draw(&prefix, &profile, te_mode.joins(), te_points as usize)?;
    run("sketch.finish", json!({}))?;
    if preview {
        preview_surface(&name, &drawn.curves)?;
    }
    fit_preview(preview)?;

    Ok(json!({
        "sketch": name,
        "prefix": prefix,
        "airfoil": profile.canonical_name,
        "chord": chord_now,
        "tilt": tilt_now,
        "origin_x": origin_x_now,
        "origin_y": origin_y_now,
        "points": profile.total_points(),
        "plane": plane_label,
        "flip": flip,
        "trailing_edge": if profile.trailing_edge_closed { "closed" } else { "open" },
        "te_mode": te_mode.as_str(),
        "te_gap": if te_mode.uses_gap() { json!(te_gap) } else { Value::Null },
        "te_points": te_points,
        "redrawn": true,
    }))
}

// ---------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------

struct Drawn {
    curves: Vec<String>,
}

fn draw(
    prefix: &str,
    profile: &airfoil::Profile,
    join_trailing_edge: bool,
    te_points: usize,
) -> Result<Drawn, PluginError> {
    let upper_points: Vec<Value> = profile
        .upper
        .iter()
        .map(|&point| point_expr(prefix, point))
        .collect();
    let upper = run("sketch.spline.fit_point", json!({ "points": upper_points }))?;
    let upper_ids = created_points(&upper)?;
    if upper_ids.len() != profile.upper.len() {
        return Err(invalid(
            "sketch",
            format!(
                "the upper surface drew {} points instead of {}; check the coordinates for duplicates",
                upper_ids.len(),
                profile.upper.len()
            ),
        ));
    }
    let trailing_edge = upper_ids[0].clone();
    let leading_edge = upper_ids[upper_ids.len() - 1].clone();
    let mut curves = created_curves(&upper);

    let mut lower_points: Vec<Value> = Vec::with_capacity(profile.lower.len());
    lower_points.push(json!({ "ref": leading_edge }));
    for point in &profile.lower[1..profile.lower.len() - 1] {
        lower_points.push(point_expr(prefix, *point));
    }
    if profile.trailing_edge_closed {
        lower_points.push(json!({ "ref": trailing_edge }));
    } else {
        lower_points.push(point_expr(prefix, *profile.lower.last().unwrap()));
    }

    let lower = run("sketch.spline.fit_point", json!({ "points": lower_points }))?;
    curves.extend(created_curves(&lower));

    if !profile.trailing_edge_closed && join_trailing_edge {
        let ids = created_points(&lower)?;
        let lower_trailing_edge = ids.last().cloned().ok_or_else(|| {
            invalid(
                "sketch",
                "the lower surface returned no trailing-edge point",
            )
        })?;
        let mut line_points = vec![json!({ "ref": lower_trailing_edge })];
        for point in profile.trailing_edge_interior(te_points.min(MAX_TE_POINTS as usize)) {
            line_points.push(point_expr(prefix, point));
        }
        line_points.push(json!({ "ref": trailing_edge }));
        let line = run("sketch.line", json!({ "points": line_points }))?;
        curves.extend(created_curves(&line));
    }
    Ok(Drawn { curves })
}

fn point_expr(prefix: &str, point: airfoil::Point) -> Value {
    let x = number_literal(point.x);
    let y = number_literal(point.y);
    json!([
        format!(
            "{prefix}_origin_x + {prefix}_chord * ({x} * cos({prefix}_tilt) + ({y}) * sin({prefix}_tilt))"
        ),
        format!(
            "{prefix}_origin_y + {prefix}_chord * (-({x}) * sin({prefix}_tilt) + ({y}) * cos({prefix}_tilt))"
        ),
    ])
}

fn number_literal(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let mut text = format!("{value:.12}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if text.is_empty() || text == "-0" {
        "0".to_string()
    } else {
        text
    }
}

fn created_points(reply: &Value) -> Result<Vec<String>, PluginError> {
    let list = reply
        .get("created")
        .and_then(|created| created.get("points"))
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("sketch", "the sketch command returned no created points"))?;
    Ok(list
        .iter()
        .filter_map(|point| point.as_str().map(str::to_string))
        .collect())
}

fn created_curves(reply: &Value) -> Vec<String> {
    reply
        .get("created")
        .and_then(|created| created.get("curves"))
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The curves of `inspection` that belong to this airfoil: every point of the
/// curve is fixed by one of the airfoil's expressions. Other geometry in the
/// same sketch is left alone when the airfoil is redrawn.
fn managed_curves(inspection: &Value, prefix: &str) -> Vec<String> {
    let points: HashMap<&str, &Value> = inspection
        .get("points")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|point| {
                    point
                        .get("id")
                        .and_then(Value::as_str)
                        .map(|id| (id, point))
                })
                .collect()
        })
        .unwrap_or_default();
    let keys = [
        format!("{prefix}_chord"),
        format!("{prefix}_tilt"),
        format!("{prefix}_origin_x"),
        format!("{prefix}_origin_y"),
    ];
    let mut out = Vec::new();
    if let Some(curves) = inspection.get("curves").and_then(Value::as_array) {
        for curve in curves {
            let Some(ids) = curve.get("points").and_then(Value::as_array) else {
                continue;
            };
            if ids.is_empty() {
                continue;
            }
            let ours = ids.iter().all(|id| {
                let Some(id) = id.as_str() else { return false };
                let Some(point) = points.get(id) else {
                    return false;
                };
                let Some(fixed) = point.get("fixed_by") else {
                    return false;
                };
                let x = fixed.get("x").and_then(Value::as_str).unwrap_or("");
                let y = fixed.get("y").and_then(Value::as_str).unwrap_or("");
                keys.iter().any(|key| x.contains(key) || y.contains(key))
            });
            if ours {
                if let Some(id) = curve.get("id").and_then(Value::as_str) {
                    out.push(id.to_string());
                }
            }
        }
    }
    out
}

/// The `panel` entry: fill the Airfoil Sketches panel from the managed
/// `{prefix}_airfoil` parameters and open it. The prefix is the sketch's name
/// when that name is an identifier; existing sketches with spaces show their
/// sanitized prefix.
fn airfoil_panel() -> Result<Value, PluginError> {
    let parameters = list_parameters()?;
    let rows = panel_rows(&parameters);

    let mut updates = Vec::new();
    for (row, (prefix, profile, points)) in rows.iter().enumerate() {
        updates.push(Datum {
            path: format!("/airfoils/{row}/name"),
            value: Cell::Text(prefix.clone()),
        });
        updates.push(Datum {
            path: format!("/airfoils/{row}/profile"),
            value: Cell::Text(profile.clone()),
        });
        updates.push(Datum {
            path: format!("/airfoils/{row}/edit"),
            value: Cell::Text("✎".into()),
        });
        if let Some(points) = points {
            updates.push(Datum {
                path: format!("/airfoils/{row}/points"),
                value: Cell::Integer(*points),
            });
        }
    }

    ui::clear_data("airfoils")?;
    if !updates.is_empty() {
        ui::set_data("airfoils", &updates)?;
    }
    ui::show_panel("airfoils", true)?;
    Ok(json!({ "sketches": rows.len() }))
}

/// The managed sketches the panel lists: parameter prefix, profile and point
/// count, sorted by prefix. A stale `{prefix}_airfoil` parameter still appears;
/// removing the sketch does not remove its parameters.
fn panel_rows(parameters: &HashMap<String, Value>) -> Vec<(String, String, Option<i64>)> {
    let mut names: Vec<&String> = parameters
        .keys()
        .filter(|name| name.ends_with("_airfoil"))
        .collect();
    names.sort();
    names
        .into_iter()
        .filter_map(|name| {
            let prefix = name.strip_suffix("_airfoil")?;
            if prefix.is_empty() {
                return None;
            }
            let profile = parameter_text(parameters.get(name)?);
            let points = param_number(parameters, &format!("{prefix}_points"))
                .map(|value| value.round() as i64);
            Some((prefix.to_string(), profile, points))
        })
        .collect()
}

/// The panel's `new` entry: open the Create dialog with its defaults.
fn open_create() -> Result<Value, PluginError> {
    forms::open("create", "{}")?;
    Ok(json!({ "create": true }))
}

/// The panel's per-row `edit` entry: open the Update dialog for the row's
/// sketch. A row is a parameter prefix; the sketch is inspected by that name
/// so the form receives a real sketch-curve pick. A sanitized prefix (a sketch
/// saved with spaces) does not resolve; the form then opens without a pick.
fn open_update(params: &Value) -> Result<Value, PluginError> {
    let row = params
        .get("row")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|row| !row.is_empty());
    let selection = row
        .and_then(|row| {
            let inspection = inspect_sketch(&SketchRef::Name(row.to_string())).ok()?;
            Some(update_selection(row, &inspection))
        })
        .unwrap_or_else(|| json!({}));
    forms::open("rebuild", &selection.to_string())?;
    Ok(json!({ "edit": row }))
}

/// The Update form's initial `sketch` pick: one curve of the inspected sketch,
/// preferring a curve managed by the airfoil. Empty when it has no curves.
fn update_selection(prefix: &str, inspection: &Value) -> Value {
    let managed = managed_curves(inspection, prefix);
    let curve = managed.first().cloned().or_else(|| {
        inspection
            .get("curves")
            .and_then(Value::as_array)
            .and_then(|curves| curves.first())
            .and_then(|curve| curve.get("id"))
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    let Some(curve) = curve else {
        return json!({});
    };
    let mut pick = Map::new();
    pick.insert("type".into(), json!("sketch_curve"));
    pick.insert("id".into(), json!(curve));
    if let Some(id) = inspection.get("id").and_then(Value::as_u64) {
        pick.insert("sketch".into(), json!(id));
    }
    json!({ "sketch": [Value::Object(pick)] })
}

/// Whether this run is a dialog's live preview (`plugin.preview` answers true there).
fn is_preview() -> Result<bool, PluginError> {
    let reply = run("plugin.preview", json!({}))?;
    Ok(reply
        .get("preview")
        .and_then(Value::as_bool)
        .unwrap_or(false))
}

/// A live dialog preview frames the new sketch once. A normal run leaves the
/// camera where it is.
fn fit_preview(preview: bool) -> Result<(), PluginError> {
    if preview {
        run("view.fit", json!({}))?;
    }
    Ok(())
}

/// SolidCraft 0.57 paints a preview's changed sketch curves only for its own
/// sketch tools, not for a plugin dialog. A previewed plugin sketch is therefore
/// shown as a zero-thickness surface built from its profile: the same outline on
/// the same plane, drawn by the preview's body pass. It lives only in the
/// throwaway preview session; Run makes the real sketch and no surface.
fn preview_surface(name: &str, curves: &[String]) -> Result<(), PluginError> {
    if curves.is_empty() {
        return Ok(());
    }
    let Ok(inspection) = run("sketch.inspect", json!({ "sketch": name })) else {
        return Ok(());
    };
    let Some(profiles) = inspection.get("profiles").and_then(Value::as_array) else {
        return Ok(());
    };
    let ours: std::collections::HashSet<&str> = curves.iter().map(String::as_str).collect();
    let profile = profiles.iter().enumerate().find(|(_, profile)| {
        profile
            .get("curves")
            .and_then(Value::as_array)
            .is_some_and(|list| {
                ours.iter()
                    .all(|curve| list.iter().any(|value| value.as_str() == Some(*curve)))
            })
    });
    let Some((position, profile)) = profile else {
        return Ok(());
    };
    let index = profile
        .get("index")
        .and_then(Value::as_u64)
        .unwrap_or(position as u64);
    // Best effort: a profile the kernel will not patch leaves the preview as it
    // was (framed by its sketch bounds) instead of failing the whole run.
    let _ = run(
        "surface.patch",
        json!({ "sketch": name, "profiles": [index] }),
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Commands and parameters
// ---------------------------------------------------------------------------

fn run(command: &str, args: Value) -> Result<Value, PluginError> {
    let text = commands::run(command, &args.to_string())?;
    serde_json::from_str(&text).map_err(|e| {
        invalid(
            "reply",
            format!("`{command}` returned JSON that could not be read: {e}"),
        )
    })
}

fn list_parameters() -> Result<HashMap<String, Value>, PluginError> {
    let reply = run("parameters.list", json!({ "filter": "user" }))?;
    let mut map = HashMap::new();
    if let Some(list) = reply.get("parameters").and_then(Value::as_array) {
        for parameter in list {
            if let Some(name) = parameter.get("name").and_then(Value::as_str) {
                map.insert(name.to_string(), parameter.clone());
            }
        }
    }
    Ok(map)
}

fn add_parameter(
    name: &str,
    expression: Value,
    unit: &str,
    comment: &str,
) -> Result<(), PluginError> {
    run(
        "parameters.add",
        json!({
            "name": name,
            "expression": expression,
            "unit": unit,
            "comment": comment,
        }),
    )?;
    Ok(())
}

fn parameter_text(parameter: &Value) -> String {
    parameter
        .get("text")
        .and_then(Value::as_str)
        .or_else(|| parameter.get("expression").and_then(Value::as_str))
        .unwrap_or("")
        .to_string()
}

fn current_points(existing: &HashMap<String, Value>, prefix: &str) -> usize {
    let value = existing
        .get(&format!("{prefix}_points"))
        .and_then(|parameter| parameter.get("value"))
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_POINTS as f64);
    let mut points = (value.round() as i64).clamp(MIN_POINTS, MAX_POINTS);
    if points % 2 != 0 {
        points = (points + 1).min(MAX_POINTS);
    }
    points as usize
}

fn param_number(params: &HashMap<String, Value>, name: &str) -> Option<f64> {
    params
        .get(name)
        .and_then(|parameter| parameter.get("value"))
        .and_then(Value::as_f64)
}

enum SketchRef {
    Name(String),
    Id(u64),
}

fn sketch_ref(params: &Value) -> Option<SketchRef> {
    let value = params.get("sketch")?;
    if let Some(items) = value.as_array() {
        items.first().and_then(parse_sketch_item)
    } else {
        parse_sketch_item(value)
    }
}

fn parse_sketch_item(item: &Value) -> Option<SketchRef> {
    if let Some(name) = item.as_str() {
        let name = name.trim();
        return (!name.is_empty()).then(|| SketchRef::Name(name.to_string()));
    }
    let object = item.as_object()?;
    if let Some(name) = object.get("sketch_name").and_then(Value::as_str) {
        let name = name.trim();
        if !name.is_empty() {
            return Some(SketchRef::Name(name.to_string()));
        }
    }
    if let Some(id) = object.get("sketch").and_then(id_value) {
        return Some(SketchRef::Id(id));
    }
    if let Some(feature) = object.get("feature") {
        if let Some(name) = feature.get("name").and_then(Value::as_str) {
            let name = name.trim();
            if !name.is_empty() {
                return Some(SketchRef::Name(name.to_string()));
            }
        }
        if let Some(id) = feature.get("id").and_then(id_value) {
            return Some(SketchRef::Id(id));
        }
    }
    None
}

fn id_value(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
}

fn inspect_sketch(reference: &SketchRef) -> Result<Value, PluginError> {
    let key = match reference {
        SketchRef::Name(name) => json!(name),
        SketchRef::Id(id) => json!(id),
    };
    run("sketch.inspect", json!({ "sketch": key }))
}

fn plane_value(params: &Value, choice: &str, name: &str) -> Result<Value, PluginError> {
    let choice = choice.to_ascii_uppercase();
    match choice.as_str() {
        "XY" | "XZ" | "YZ" => Ok(json!(choice)),
        "PICKED" => picked_plane(params).ok_or_else(|| {
            invalid(
                "plane_face",
                "click a planar face in the viewport or the browser to use as the sketch plane",
            )
        }),
        "CONSTRUCTION" => {
            let name = name.trim();
            if name.is_empty() {
                return Err(invalid(
                    "plane_name",
                    "enter the construction plane's name or feature id",
                ));
            }
            if let Ok(id) = name.parse::<u64>() {
                Ok(json!(id))
            } else {
                Ok(json!(name))
            }
        }
        _ => Err(invalid(
            "plane",
            "choose XZ, XY, YZ, a planar face, or a construction plane",
        )),
    }
}

/// A face picked in a plugin selection field, as `sketch.create` and `sketch.redefine`
/// take a face plane `{face, body, index, path}`. The field sends the app's selection
/// reference `{type, body, index, point, path}`.
fn picked_plane(params: &Value) -> Option<Value> {
    let value = params.get("plane_face")?;
    let item = match value {
        Value::Array(items) => items.first()?,
        other => other,
    };
    let object = item.as_object()?;
    let point = object.get("point").or_else(|| object.get("face"))?;
    if !point.is_array() {
        return None;
    }
    let mut pick = Map::new();
    pick.insert("face".into(), point.clone());
    for key in ["body", "index", "path"] {
        if let Some(value) = object.get(key) {
            pick.insert(key.into(), value.clone());
        }
    }
    Some(Value::Object(pick))
}

/// The Create dialog's hook: warn about a name whose parameters already exist,
/// and offer a free default name (Airfoil, Airfoil_2, ...) when the schema's
/// default `Airfoil` is taken. A hint changes nothing; the value is applied only
/// while the field is untouched, so a typed name is never overwritten.
fn create_hints(values: &Value) -> Result<Value, PluginError> {
    if boolean(values, "existing", false) {
        return Ok(json!({}));
    }
    let current = string(values, "name", "");
    if current.is_empty() {
        return Ok(json!({}));
    }
    let params = list_parameters()?;
    Ok(create_hints_from(&current, &params))
}

fn create_hints_from(current: &str, params: &HashMap<String, Value>) -> Value {
    let prefix = param_prefix(current);
    let key_prefix = format!("{prefix}_");
    let collision = params
        .keys()
        .find(|key| key.starts_with(&key_prefix))
        .cloned();
    let Some(key) = collision else {
        return json!({});
    };
    let airfoil_key = format!("{prefix}_airfoil");
    let hint = if params.contains_key(&airfoil_key) {
        format!(
            "`{current}` is already an airfoil sketch. Update Airfoil redraws it; choose another name to create a second one."
        )
    } else {
        format!("The parameter `{key}` already exists; choose a different sketch name.")
    };
    // Only the schema default is replaced: a name the person typed stays theirs.
    if current.eq_ignore_ascii_case("Airfoil") {
        let mut number = 2;
        loop {
            let candidate = format!("Airfoil_{number}");
            let prefix = param_prefix(&candidate);
            if !params
                .keys()
                .any(|key| key.starts_with(&format!("{prefix}_")))
            {
                return json!({
                    "name": {
                        "value": candidate,
                        "hint": format!("`Airfoil` is taken; using `Airfoil_{number}`."),
                    }
                });
            }
            number += 1;
        }
    }
    json!({ "name": { "hint": hint } })
}

fn prefill(values: &Value) -> Result<Value, PluginError> {
    let Some(reference) = sketch_ref(values) else {
        return Ok(json!({}));
    };
    let name = match &reference {
        SketchRef::Name(name) => name.clone(),
        SketchRef::Id(_) => {
            let inspection = inspect_sketch(&reference)?;
            match inspection.get("name").and_then(Value::as_str) {
                Some(name) => name.to_string(),
                None => return Ok(json!({})),
            }
        }
    };

    let params = list_parameters()?;
    Ok(prefill_from(&name, &params))
}

fn prefill_from(name: &str, params: &HashMap<String, Value>) -> Value {
    let prefix = param_prefix(name);
    let airfoil_key = format!("{prefix}_airfoil");
    if !params.contains_key(&airfoil_key) {
        return json!({
            "sketch": {
                "hint": "This sketch has no airfoil parameters. Pick a sketch made by Airfoil Sketch."
            }
        });
    }

    let mut patches = Map::new();
    if let Some(value) = param_number(params, &format!("{prefix}_chord")) {
        if value.is_finite() && value > 0.0 {
            patches.insert("chord".into(), json!({ "value": value }));
        }
    }
    if let Some(value) = param_number(params, &format!("{prefix}_tilt")) {
        if value.is_finite() {
            patches.insert("tilt".into(), json!({ "value": value.clamp(-90.0, 90.0) }));
        }
    }
    if let Some(value) = param_number(params, &format!("{prefix}_origin_x")) {
        if value.is_finite() {
            patches.insert("origin_x".into(), json!({ "value": value }));
        }
    }
    if let Some(value) = param_number(params, &format!("{prefix}_origin_y")) {
        if value.is_finite() {
            patches.insert("origin_y".into(), json!({ "value": value }));
        }
    }
    if let Some(value) = param_number(params, &format!("{prefix}_points")) {
        let mut points = (value.round() as i64).clamp(MIN_POINTS, MAX_POINTS);
        if points % 2 != 0 {
            points = (points + 1).min(MAX_POINTS);
        }
        patches.insert("points".into(), json!({ "value": points }));
    }
    // A 0.4.x sketch has no trailing-edge parameters; it opens as Keep with 0.
    let te_mode = params
        .get(&format!("{prefix}_te_mode"))
        .map(parameter_text)
        .and_then(|text| parse_te_mode(&text).ok())
        .unwrap_or(TeMode::Keep);
    let te_gap = params
        .get(&format!("{prefix}_te_gap"))
        .and_then(|parameter| parameter.get("value"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    patches.insert("te_mode".into(), json!({ "value": te_mode.as_str() }));
    patches.insert(
        "te_gap".into(),
        json!({ "value": if te_gap.is_finite() { te_gap.max(0.0) } else { 0.0 } }),
    );
    let te_points = params
        .get(&format!("{prefix}_te_points"))
        .and_then(|parameter| parameter.get("value"))
        .and_then(Value::as_f64)
        .map(|value| (value.round() as i64).clamp(0, MAX_TE_POINTS))
        .unwrap_or(0);
    patches.insert("te_points".into(), json!({ "value": te_points }));

    let current = params
        .get(&airfoil_key)
        .map(parameter_text)
        .unwrap_or_default();
    if current.eq_ignore_ascii_case("custom") {
        patches.insert("named_airfoil".into(), json!({ "value": "custom" }));
        patches.insert("airfoil".into(), json!({ "value": "" }));
        let coordinates = params
            .get(&format!("{prefix}_coordinates"))
            .map(parameter_text)
            .unwrap_or_default();
        if !coordinates.is_empty() && coordinates.len() <= 32_000 {
            patches.insert("coordinates".into(), json!({ "value": coordinates }));
        }
    } else if let Some((display, _)) = catalog::lookup(&current) {
        patches.insert("named_airfoil".into(), json!({ "value": display }));
        patches.insert("airfoil".into(), json!({ "value": "" }));
    } else {
        let canonical = airfoil::canonical_name(&current).unwrap_or(current);
        patches.insert("named_airfoil".into(), json!({ "value": "" }));
        patches.insert("airfoil".into(), json!({ "value": canonical }));
    }

    Value::Object(patches)
}

// ---------------------------------------------------------------------------
// Input checks
// ---------------------------------------------------------------------------

fn validate_name(name: &str) -> Result<(), PluginError> {
    if name.len() > 48 {
        return Err(invalid(
            "name",
            "use at most 48 characters (it is the prefix of the parameters)",
        ));
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap_or('\0');
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(invalid(
            "name",
            "start with a letter or underscore; the name is the prefix of its parameters",
        ));
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(invalid(
            "name",
            "use letters, digits and underscores only; the name is the prefix of its parameters",
        ));
    }
    Ok(())
}

/// The parameter prefix for a sketch: its name with anything that is not a
/// letter, digit or underscore replaced by `_`, made to start with a letter or
/// `_`, and cut to 48 characters. Names that are already identifiers are kept.
pub(crate) fn param_prefix(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        out.push('_');
    }
    let first = out.chars().next().unwrap();
    if !(first.is_ascii_alphabetic() || first == '_') {
        out.insert(0, '_');
    }
    out.truncate(48);
    out
}

fn validate_points(points: i64) -> Result<(), PluginError> {
    if (MIN_POINTS..=MAX_POINTS).contains(&points) && points % 2 == 0 {
        Ok(())
    } else {
        Err(invalid(
            "points",
            format!(
                "the point count must be an even number between {} and {}",
                MIN_POINTS, MAX_POINTS
            ),
        ))
    }
}

fn parse_te_mode(text: &str) -> Result<TeMode, PluginError> {
    match text.trim().to_ascii_lowercase().as_str() {
        "" | "keep" => Ok(TeMode::Keep),
        "closed" => Ok(TeMode::Closed),
        "open" => Ok(TeMode::Open),
        other => Err(invalid(
            "te_mode",
            format!("choose Keep, Closed or Open for the trailing edge, not `{other}`"),
        )),
    }
}

fn validate_trailing_edge(mode: TeMode, gap: f64, chord: f64) -> Result<(), PluginError> {
    if !gap.is_finite() || gap < 0.0 {
        return Err(invalid(
            "te_gap",
            "the trailing edge gap must be zero or greater, in mm",
        ));
    }
    if !mode.uses_gap() {
        return Ok(());
    }
    if !chord.is_finite() || chord <= 0.0 {
        return Err(invalid("chord", "the chord must be greater than zero"));
    }
    if gap >= chord {
        return Err(invalid(
            "te_gap",
            format!(
                "the trailing edge gap must be smaller than the chord ({} mm)",
                number_literal(chord)
            ),
        ));
    }
    if mode == TeMode::Open && gap <= 0.0 {
        return Err(invalid(
            "te_gap",
            "an open trailing edge needs a gap greater than zero; set the gap or choose Closed",
        ));
    }
    Ok(())
}

fn te_mode_comment(name: &str) -> String {
    format!(
        "Trailing edge of the `{name}` airfoil: `keep` leaves the profile's own edge, `closed` joins it with a straight segment, and `open` leaves it open. Applied by Update Airfoil."
    )
}

fn te_gap_comment(name: &str) -> String {
    format!(
        "Trailing edge gap of the `{name}` airfoil in mm, exact at the chord it was applied with. Applied by Update Airfoil; changing the chord scales it until then."
    )
}

fn validate_te_points(points: i64) -> Result<(), PluginError> {
    if (0..=MAX_TE_POINTS).contains(&points) {
        Ok(())
    } else {
        Err(invalid(
            "te_points",
            format!("the trailing edge point count must be between 0 and {MAX_TE_POINTS}"),
        ))
    }
}

fn te_points_comment(name: &str) -> String {
    format!(
        "Points on the straight trailing-edge line of the `{name}` airfoil, evenly spaced between its two ends. 0 draws only the two ends. Applied by Update Airfoil."
    )
}

fn required_string(params: &Value, field: &str) -> Result<String, PluginError> {
    match params.get(field).and_then(Value::as_str) {
        Some(value) if !value.trim().is_empty() => Ok(value.trim().to_string()),
        _ => Err(invalid(field, format!("`{field}` is required"))),
    }
}

fn string(params: &Value, field: &str, default: &str) -> String {
    params
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or(default)
        .trim()
        .to_string()
}

fn number(params: &Value, field: &str, default: f64) -> f64 {
    params.get(field).and_then(Value::as_f64).unwrap_or(default)
}

fn integer(params: &Value, field: &str, default: i64) -> i64 {
    params
        .get(field)
        .and_then(Value::as_f64)
        .map(|value| value.round() as i64)
        .unwrap_or(default)
}

fn boolean(params: &Value, field: &str, default: bool) -> bool {
    params
        .get(field)
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

fn optional_number(params: &Value, field: &str) -> Option<f64> {
    match params.get(field)? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn optional_integer(params: &Value, field: &str) -> Option<i64> {
    optional_number(params, field).map(|value| value.round() as i64)
}

pub(crate) fn invalid(field: &str, reason: impl ToString) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.to_string(),
        reason: reason.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(airfoil: &str) -> HashMap<String, Value> {
        let mut params = HashMap::new();
        params.insert("AF_chord".into(), json!({ "value": 100.0 }));
        params.insert("AF_tilt".into(), json!({ "value": 4.0 }));
        params.insert("AF_origin_x".into(), json!({ "value": 5.0 }));
        params.insert("AF_origin_y".into(), json!({ "value": -6.0 }));
        params.insert("AF_points".into(), json!({ "value": 80.0 }));
        params.insert(
            "AF_airfoil".into(),
            json!({ "text": airfoil, "expression": airfoil }),
        );
        params
    }

    #[test]
    fn naca_prefill() {
        let patch = prefill_from("AF", &params("NACA 2412"));
        assert_eq!(patch["chord"]["value"], json!(100.0));
        assert_eq!(patch["tilt"]["value"], json!(4.0));
        assert_eq!(patch["origin_x"]["value"], json!(5.0));
        assert_eq!(patch["origin_y"]["value"], json!(-6.0));
        assert_eq!(patch["points"]["value"], json!(80));
        assert_eq!(patch["named_airfoil"]["value"], json!(""));
        assert_eq!(patch["airfoil"]["value"], json!("NACA 2412"));
    }

    #[test]
    fn named_prefill() {
        let patch = prefill_from("AF", &params("MH 60"));
        assert_eq!(patch["named_airfoil"]["value"], json!("MH 60"));
        assert_eq!(patch["airfoil"]["value"], json!(""));
    }

    #[test]
    fn bundled_mh_profiles_parse() {
        for name in ["MH 30", "MH 33", "MH 43"] {
            let profile = airfoil::from_name(name, 80).unwrap();
            assert_eq!(profile.canonical_name, name);
            assert_eq!(profile.upper.len(), 41);
            assert_eq!(profile.lower.len(), 41);
            assert!(profile.trailing_edge_closed);
        }
    }

    #[test]
    fn custom_prefill() {
        let mut params = params("custom");
        let text = "1 0\n0.5 0.1\n0 0\n0.5 -0.1\n1 0";
        params.insert(
            "AF_coordinates".into(),
            json!({ "text": text, "expression": text }),
        );
        let patch = prefill_from("AF", &params);
        assert_eq!(patch["named_airfoil"]["value"], json!("custom"));
        assert_eq!(patch["airfoil"]["value"], json!(""));
        assert_eq!(patch["coordinates"]["value"], json!(text));
    }

    #[test]
    fn custom_coordinates_parse_after_newlines_collapse() {
        // SolidCraft 0.57 draws a string field as one line, so a pasted .dat file
        // can reach the parser with its line breaks replaced by spaces.
        let multiline = "FAD24\n1.0 0.001\n0.5 0.1\n0.0 0.0\n0.5 -0.05\n1.0 -0.001";
        let collapsed = "FAD24 1.0 0.001 0.5 0.1 0.0 0.0 0.5 -0.05 1.0 -0.001";
        let a = airfoil::from_custom(multiline, 80).unwrap();
        let b = airfoil::from_custom(collapsed, 80).unwrap();
        assert_eq!(a.canonical_name, "custom");
        assert_eq!(b.canonical_name, "custom");
        assert_eq!(a.upper.len(), 41);
        assert_eq!(b.upper.len(), 41);
        assert_eq!(a.lower.len(), 41);
        assert_eq!(b.lower.len(), 41);
    }

    #[test]
    fn points_are_clamped_to_200_and_even() {
        let mut params = params("NACA 0012");
        params.insert("AF_points".into(), json!({ "value": 250.0 }));
        assert_eq!(prefill_from("AF", &params)["points"]["value"], json!(200));
        params.insert("AF_points".into(), json!({ "value": 81.0 }));
        assert_eq!(prefill_from("AF", &params)["points"]["value"], json!(82));
    }

    #[test]
    fn tilt_is_clamped_and_invalid_chord_is_omitted() {
        let mut params = params("NACA 0012");
        params.insert("AF_tilt".into(), json!({ "value": 120.0 }));
        assert_eq!(prefill_from("AF", &params)["tilt"]["value"], json!(90.0));
        params.insert("AF_chord".into(), json!({ "value": 0.0 }));
        assert!(prefill_from("AF", &params).get("chord").is_none());
    }

    #[test]
    fn unmanaged_sketch_gets_a_hint() {
        let patch = prefill_from("AF", &HashMap::new());
        assert!(patch["sketch"]["hint"].as_str().is_some());
    }

    #[test]
    fn panel_lists_managed_sketches_in_order() {
        let mut parameters = params("NACA 2412");
        parameters.insert("Wing_airfoil".into(), json!({ "text": "RG 15" }));
        parameters.insert("Wing_points".into(), json!({ "value": 60.0 }));
        parameters.insert("Tail_airfoil".into(), json!({ "text": "custom" }));
        parameters.insert("notes".into(), json!({ "text": "not an airfoil" }));
        assert_eq!(
            panel_rows(&parameters),
            vec![
                ("AF".to_string(), "NACA 2412".to_string(), Some(80)),
                ("Tail".to_string(), "custom".to_string(), None),
                ("Wing".to_string(), "RG 15".to_string(), Some(60)),
            ]
        );
    }

    #[test]
    fn update_selection_picks_a_sketch_curve() {
        let inspection = json!({
            "id": 7,
            "curves": [{ "id": "s1", "points": [] }]
        });
        assert_eq!(
            update_selection("AF", &inspection),
            json!({ "sketch": [{ "type": "sketch_curve", "id": "s1", "sketch": 7 }] })
        );
        assert_eq!(update_selection("AF", &json!({})), json!({}));
    }

    #[test]
    fn create_hints_offer_a_free_default_name() {
        let mut params = params("NACA 2412");
        params.insert("Airfoil_airfoil".into(), json!({ "text": "NACA 2412" }));
        let patch = create_hints_from("Airfoil", &params);
        assert_eq!(patch["name"]["value"], json!("Airfoil_2"));
        assert!(patch["name"]["hint"]
            .as_str()
            .is_some_and(|h| h.contains("taken")));
    }

    #[test]
    fn create_hints_warn_about_a_typed_collision_without_renaming() {
        let params = params("NACA 2412");
        let patch = create_hints_from("AF", &params);
        assert!(
            patch["name"].get("value").is_none(),
            "a typed name is never replaced"
        );
        assert!(patch["name"]["hint"]
            .as_str()
            .is_some_and(|h| h.contains("already an airfoil")));
    }

    #[test]
    fn create_hints_leave_a_free_name_alone() {
        let patch = create_hints_from("Wing", &params("NACA 2412"));
        assert_eq!(patch, json!({}));
    }

    #[test]
    fn a_face_pick_becomes_a_sketch_plane() {
        let params = json!({
            "plane_face": [{
                "type": "face",
                "body": "Body1",
                "index": 3,
                "point": [10.0, 20.0, 30.0],
                "path": [7]
            }]
        });
        assert_eq!(
            picked_plane(&params).unwrap(),
            json!({ "face": [10.0, 20.0, 30.0], "body": "Body1", "index": 3, "path": [7] })
        );
        assert!(picked_plane(&json!({})).is_none());
    }

    #[test]
    fn managed_curves_finds_a_trailing_edge_line() {
        let inspection = json!({
            "points": [
                { "id": "p1", "fixed_by": { "x": "AF_origin_x + AF_chord * cos(AF_tilt)", "y": "AF_origin_y" } },
                { "id": "p2", "fixed_by": { "x": "AF_origin_x", "y": "AF_origin_y" } },
                { "id": "q1", "fixed_by": { "x": "10", "y": "20" } }
            ],
            "curves": [
                { "id": "line", "points": ["p1", "p2"] },
                { "id": "other", "points": ["q1"] }
            ]
        });
        assert_eq!(managed_curves(&inspection, "AF"), vec!["line".to_string()]);
    }

    fn te_distance(profile: &airfoil::Profile) -> f64 {
        let upper = profile.upper[0];
        let lower = profile.lower[profile.lower.len() - 1];
        ((upper.x - lower.x).powi(2) + (upper.y - lower.y).powi(2)).sqrt()
    }

    #[test]
    fn trailing_edge_gap_is_exact_after_scaling_and_rotation() {
        let mut profile = airfoil::from_name("NACA 2412", 80).unwrap();
        let leading_edge = profile.upper[profile.upper.len() - 1];
        profile.set_trailing_edge_gap(0.8, 140.0).unwrap();
        assert!(!profile.trailing_edge_closed);
        assert!((te_distance(&profile) * 140.0 - 0.8).abs() < 1e-12);
        assert_eq!(profile.upper[profile.upper.len() - 1], leading_edge);

        // The sketch expressions scale and rotate the trailing-edge vector; a
        // rotation preserves its length.
        let upper = profile.upper[0];
        let lower = profile.lower[profile.lower.len() - 1];
        let tilt: f64 = 17.0_f64.to_radians();
        let dx = upper.x - lower.x;
        let dy = upper.y - lower.y;
        let x = 140.0 * (dx * tilt.cos() + dy * tilt.sin());
        let y = 140.0 * (-dx * tilt.sin() + dy * tilt.cos());
        assert!((x.hypot(y) - 0.8).abs() < 1e-9);
    }

    #[test]
    fn trailing_edge_gap_reaches_the_target_from_a_baseline_gap() {
        let text = "1.0 0.01\n0.5 0.05\n0.0 0.0\n0.5 -0.05\n1.0 -0.01";
        let mut profile = airfoil::from_custom(text, 80).unwrap();
        assert!(!profile.trailing_edge_closed);
        profile.set_trailing_edge_gap(0.5, 100.0).unwrap();
        assert!((te_distance(&profile) * 100.0 - 0.5).abs() < 1e-12);
    }

    #[test]
    fn zero_trailing_edge_gap_closes_an_open_profile() {
        let text = "1.0 0.01\n0.5 0.05\n0.0 0.0\n0.5 -0.05\n1.0 -0.01";
        let mut profile = airfoil::from_custom(text, 80).unwrap();
        profile.set_trailing_edge_gap(0.0, 100.0).unwrap();
        assert!(profile.trailing_edge_closed);
        let lower_last = profile.lower.len() - 1;
        assert_eq!(profile.upper[0], profile.lower[lower_last]);
        assert_eq!(profile.trailing_edge_gap, 0.0);
    }

    #[test]
    fn trailing_edge_gap_snaps_unequal_x_coordinates() {
        let text = "1.0 0.01\n0.5 0.05\n0.0 0.0\n0.5 -0.05\n0.999 -0.01";
        let mut profile = airfoil::from_custom(text, 80).unwrap();
        profile.set_trailing_edge_gap(0.4, 100.0).unwrap();
        let upper = profile.upper[0];
        let lower = profile.lower[profile.lower.len() - 1];
        assert!((upper.x - lower.x).abs() < 1e-12);
        assert!((te_distance(&profile) * 100.0 - 0.4).abs() < 1e-12);
    }

    #[test]
    fn trailing_edge_gap_rejects_negative_or_zero_chord() {
        let mut profile = airfoil::from_name("NACA 2412", 80).unwrap();
        assert!(profile.set_trailing_edge_gap(-0.1, 100.0).is_err());
        assert!(profile.set_trailing_edge_gap(0.1, 0.0).is_err());
    }

    #[test]
    fn trailing_edge_prefill_maps_stored_values() {
        let mut params = params("NACA 2412");
        params.insert(
            "AF_te_mode".into(),
            json!({ "text": "open", "expression": "open" }),
        );
        params.insert("AF_te_gap".into(), json!({ "value": 0.6 }));
        let patch = prefill_from("AF", &params);
        assert_eq!(patch["te_mode"]["value"], json!("open"));
        assert_eq!(patch["te_gap"]["value"], json!(0.6));
    }

    #[test]
    fn trailing_edge_prefill_defaults_for_an_old_sketch() {
        let patch = prefill_from("AF", &params("NACA 2412"));
        assert_eq!(patch["te_mode"]["value"], json!("keep"));
        assert_eq!(patch["te_gap"]["value"], json!(0.0));
    }

    #[test]
    fn trailing_edge_validation_checks_the_mode_and_gap() {
        assert_eq!(parse_te_mode(" Keep ").unwrap(), TeMode::Keep);
        assert!(parse_te_mode("sideways").is_err());
        assert!(validate_trailing_edge(TeMode::Open, 0.0, 100.0).is_err());
        assert!(validate_trailing_edge(TeMode::Open, 0.5, 100.0).is_ok());
        assert!(validate_trailing_edge(TeMode::Closed, 0.0, 100.0).is_ok());
        assert!(validate_trailing_edge(TeMode::Closed, 100.0, 100.0).is_err());
        assert!(validate_trailing_edge(TeMode::Keep, 0.0, 0.0).is_ok());
        assert!(validate_te_points(-1).is_err());
        assert!(validate_te_points(0).is_ok());
        assert!(validate_te_points(MAX_TE_POINTS).is_ok());
        assert!(validate_te_points(MAX_TE_POINTS + 1).is_err());
    }

    #[test]
    fn trailing_edge_interior_points_are_evenly_spaced() {
        let mut profile = airfoil::from_name("NACA 2412", 80).unwrap();
        profile.set_trailing_edge_gap(1.0, 100.0).unwrap();
        let upper = profile.upper[0];
        let lower = profile.lower[profile.lower.len() - 1];

        assert!(profile.trailing_edge_interior(0).is_empty());
        let middle = profile.trailing_edge_interior(1);
        assert_eq!(middle.len(), 1);
        assert!((middle[0].x - (upper.x + lower.x) / 2.0).abs() < 1e-12);
        assert!((middle[0].y - (upper.y + lower.y) / 2.0).abs() < 1e-12);

        let points = profile.trailing_edge_interior(3);
        assert_eq!(points.len(), 3);
        for (index, point) in points.iter().enumerate() {
            let t = (index + 1) as f64 / 4.0;
            assert!((point.x - (lower.x + (upper.x - lower.x) * t)).abs() < 1e-12);
            assert!((point.y - (lower.y + (upper.y - lower.y) * t)).abs() < 1e-12);
            let cross = (upper.x - lower.x) * (point.y - lower.y)
                - (upper.y - lower.y) * (point.x - lower.x);
            assert!(
                cross.abs() < 1e-12,
                "the point must lie on the straight line"
            );
        }
    }

    #[test]
    fn trailing_edge_points_prefill_clamps() {
        let mut params = params("NACA 2412");
        params.insert("AF_te_points".into(), json!({ "value": 3.0 }));
        assert_eq!(prefill_from("AF", &params)["te_points"]["value"], json!(3));
        params.insert("AF_te_points".into(), json!({ "value": 999.0 }));
        assert_eq!(
            prefill_from("AF", &params)["te_points"]["value"],
            json!(MAX_TE_POINTS)
        );
        params.insert("AF_te_points".into(), json!({ "value": -2.0 }));
        assert_eq!(prefill_from("AF", &params)["te_points"]["value"], json!(0));
    }
}

export!(Plugin);
