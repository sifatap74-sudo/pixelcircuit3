use pixelcircuit::core::breadboard::BreadboardId;
use pixelcircuit::core::catalog::{ComponentCatalog, ComponentDef};
use pixelcircuit::core::coord::{GridPos, GridRect};
use pixelcircuit::core::electrical::{
    clamp_size_scale, compute_component_stress_thermal_for_variant,
    effective_thermal_ratings_for_variant, ElectricalModelKind, PinDomain, StressLevel,
    TransducerKind,
};
use pixelcircuit::core::geometry::GridBoundsF;
use pixelcircuit::core::topology::{
    resolve_component_footprint_for, BreadboardHoleRef, ComponentId, ComponentInstance, Endpoint,
    TerminalRef, WireId,
};
use pixelcircuit::core::variants::{
    resolve_component_footprint, resolve_variant, resolve_variant_index,
};
use pixelcircuit::sim::optics::{component_forward_dir, component_world_center};
use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;

use crate::app::commands::Selectable;
use crate::app::state::{AppState, ProbePolarity, ToolMode};
use crate::render::iso::IsoCamera;
use crate::render::sprites::{component_sprite_variant, component_sprite_variant_live, SpriteCache};
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::theme::{
    self, ACCENT_AMBER, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BG_CANVAS,
    BORDER_SUBTLE, GRID_AXIS_X, GRID_AXIS_Y, GRID_MAJOR, GRID_MINOR, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};

const BREADBOARD_SURFACE_Z: f32 = 9.0;

#[allow(clippy::too_many_arguments)]
pub fn render_workspace(
    canvas: &mut WindowCanvas,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
    sprites: &mut SpriteCache<'_>,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    theme::fill_rect_color(canvas, viewport, BG_CANVAS)?;
    canvas.set_clip_rect(Some(viewport));

    if state.show_grid {
        draw_isometric_grid(canvas, viewport, camera)?;
    }

    // 1. Render all breadboards sorted back-to-front.
    let mut bb_order: Vec<usize> = (0..state.topology.breadboards().len()).collect();
    bb_order.sort_by_key(|&idx| {
        let b = &state.topology.breadboards()[idx];
        (b.origin.x + b.origin.y, b.id.0)
    });

    for idx in bb_order {
        let bb = &state.topology.breadboards()[idx];
        sprites.draw_breadboard(
            canvas,
            bb.kind,
            bb.origin,
            bb.rotation,
            viewport,
            camera,
            255,
        )?;

        let bounds = bb.world_bounds();
        if state.is_selected(Selectable::Breadboard(bb.id)) {
            draw_iso_bounds_outline(canvas, bounds, viewport, camera, 9.0, ACCENT_CYAN)?;
        }

        // Designator tag at top-left corner of breadboard (+ lock tag if locked)
        let (bx, by) = camera.world_to_screen(bb.origin.x as f32, bb.origin.y as f32, viewport);
        let bb_tag = if bb.locked {
            format!("{} [LOCK]", bb.designator)
        } else {
            bb.designator.clone()
        };
        let tag_x = bx - 18;
        let tag_y = by - (14.0 * camera.zoom).round() as i32;
        let (tw, th) = text_cache.measure(fonts, FontRole::MonoBold, 10, &bb_tag)?;
        let tag_r = Rect::new(tag_x - 5, tag_y - 2, tw + 10, th + 4);
        theme::fill_rect_color(canvas, tag_r, Color::RGBA(11, 16, 26, 210))?;
        theme::draw_rect_color(
            canvas,
            tag_r,
            if bb.locked { ACCENT_AMBER } else { BORDER_SUBTLE },
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            10,
            if bb.locked { ACCENT_AMBER } else { TEXT_SECONDARY },
            &bb_tag,
            tag_x,
            tag_y,
            frame,
        )?;
    }

    // 2. Highlight connected holes on hovered or inspected breadboard hole.
    draw_breadboard_hole_highlights(canvas, viewport, camera, state)?;

    // 3. Render wires and junctions on top of breadboards (thicker, cleaner strokes).
    let sol = state.transient.last_solution.as_ref();
    for wire in state.topology.wires() {
        let Some(pts) = state.topology.wire_polyline(wire.id, catalog) else {
            continue;
        };
        if pts.len() < 2 {
            continue;
        }
        let selected = state.is_selected(Selectable::Wire(wire.id));
        let hovered = state.hovered_wire == Some(wire.id);
        let (r, g, b) = wire.color.rgb();
        let line_color = if selected {
            ACCENT_CYAN
        } else if hovered {
            Color::RGB(r.saturating_add(45), g.saturating_add(45), b.saturating_add(45))
        } else {
            Color::RGB(r, g, b)
        };

        let mut screen_pts = Vec::with_capacity(pts.len());
        for (idx, gp) in pts.iter().enumerate() {
            let z_lift = if idx == 0 {
                endpoint_z_lift(wire.a, state, catalog)
            } else if idx + 1 == pts.len() {
                endpoint_z_lift(wire.b, state, catalog)
            } else {
                0.0
            };
            let (sx, sy) = camera.world_to_screen(gp.x as f32, gp.y as f32, viewport);
            screen_pts.push((sx, sy - (z_lift * camera.zoom).round() as i32));
        }

        draw_thick_polyline(canvas, &screen_pts, Color::RGBA(5, 8, 16, 235), selected || hovered, true)?;
        draw_thick_polyline(canvas, &screen_pts, line_color, selected || hovered, false)?;
        // Subtle top-left specular highlight along insulated jumper wires
        let spec_col = Color::RGBA(
            line_color.r.saturating_add(58),
            line_color.g.saturating_add(58),
            line_color.b.saturating_add(58),
            if selected { 155 } else { 90 },
        );
        canvas.set_draw_color(spec_col);
        for seg in screen_pts.windows(2) {
            canvas.draw_line(
                Point::new(seg[0].0, seg[0].1 - 1),
                Point::new(seg[1].0, seg[1].1 - 1),
            )?;
        }

        // Clean endpoint solder dots (keep terminal pins visible around them)
        for &(ex, ey) in &[screen_pts[0], screen_pts[screen_pts.len() - 1]] {
            theme::fill_rect_color(canvas, Rect::new(ex - 4, ey - 4, 8, 8), Color::RGBA(6, 10, 18, 225))?;
            theme::fill_rect_color(canvas, Rect::new(ex - 2, ey - 2, 4, 4), line_color)?;
        }
    }

    for junc in state.topology.junctions() {
        let (jx, jy) = camera.world_to_screen(junc.pos.x as f32, junc.pos.y as f32, viewport);
        theme::fill_rect_color(canvas, Rect::new(jx - 5, jy - 5, 10, 10), Color::RGBA(12, 15, 22, 245))?;
        theme::fill_rect_color(canvas, Rect::new(jx - 3, jy - 3, 6, 6), ACCENT_CYAN)?;
    }

    // 4. Render placed components sorted back-to-front by isometric depth.
    // NOTE: Floating component labels/badges are intentionally omitted here (preserved user patch).
    let mut comp_order: Vec<usize> = (0..state.topology.components().len()).collect();
    comp_order.sort_by_key(|&idx| {
        let c = &state.topology.components()[idx];
        (c.origin.x + c.origin.y, c.id.0)
    });

    for idx in comp_order {
        let comp = &state.topology.components()[idx];
        let Some(def) = catalog.by_id(comp.def_id) else {
            continue;
        };
        let reading = sol.and_then(|s| s.component_readings.get(&comp.id));
        let led_brightness = if comp.damaged {
            0.0
        } else {
            reading.map_or(0.0, |r| r.led_brightness)
        };
        let eff_th = def.datasheet.thermal.as_ref().map(|th| {
            effective_thermal_ratings_for_variant(
                def.electrical.model,
                comp.def_id,
                comp.variant_index,
                comp.size_scale,
                &comp.params,
                def.electrical.max_power_watts,
                th,
            )
        });
        let ambient_c = state.topology.ambient_temp_c();
        let stress_opt = reading.and_then(|r| {
            compute_component_stress_thermal_for_variant(
                def.electrical.model,
                comp.def_id,
                comp.variant_index,
                comp.size_scale,
                &comp.params,
                def.electrical.max_power_watts,
                r.voltage_drop,
                r.current_amps,
                r.power_watts,
                comp.damage,
                comp.damaged,
                comp.temp_c,
                ambient_c,
                eff_th.as_ref(),
            )
        });
        let fault_state = if comp.damaged {
            2
        } else if stress_opt
            .as_ref()
            .is_some_and(|st| matches!(st.level, StressLevel::Overloaded))
            || reading.is_some_and(|r| r.over_current_limit)
        {
            1
        } else {
            0
        };

        let variant = if comp.damaged {
            component_sprite_variant(def, &comp.params, 0.0)
        } else {
            component_sprite_variant_live(def, &comp.params, reading, led_brightness, frame)
        };
        let lift_z = component_z_lift(comp.id, state, catalog);
        let lift_px = (lift_z * camera.zoom).round() as i32;
        let comp_vp = Rect::new(
            viewport.x(),
            viewport.y() - lift_px,
            viewport.width(),
            viewport.height(),
        );

        let resolved = resolve_component_footprint(
            comp.def_id,
            def.footprint,
            comp.variant_index,
            comp.size_scale,
        );

        sprites.draw_component(
            canvas,
            def,
            comp.origin,
            comp.rotation,
            comp.variant_index,
            comp.size_scale,
            variant,
            fault_state,
            comp_vp,
            camera,
            255,
        )?;

        let body_bounds = resolved.world_body_bounds_f(comp.origin, comp.rotation);
        let total_bounds = resolved.world_total_bounds_f(comp.origin, comp.rotation);

        // Layered ambient light pool when an LED is energized by real simulated current
        if let ElectricalModelKind::Led(led_color) = def.electrical.model {
            if led_brightness > 0.02 {
                let (cx, cy) = body_bounds.center();
                let (lx, ly) = camera.world_to_screen(cx, cy, viewport);
                let (lr, lg, lb) = led_color.rgba();
                let base_y = ly - lift_px - (9.0 * camera.zoom) as i32;
                let outer_r = ((18.0 + led_brightness.min(1.3) * 16.0) * camera.zoom.clamp(0.7, 1.5)) as i32;
                let inner_r = ((10.0 + led_brightness.min(1.3) * 8.0) * camera.zoom.clamp(0.7, 1.5)) as i32;
                let outer_a = (led_brightness.min(1.2) * 20.0) as u8;
                let inner_a = (led_brightness.min(1.2) * 38.0) as u8;
                theme::fill_rect_color(
                    canvas,
                    Rect::new(lx - outer_r, base_y - outer_r / 2, (outer_r * 2) as u32, outer_r as u32),
                    Color::RGBA(lr, lg, lb, outer_a),
                )?;
                theme::fill_rect_color(
                    canvas,
                    Rect::new(lx - inner_r, base_y - inner_r / 2, (inner_r * 2) as u32, inner_r as u32),
                    Color::RGBA(lr, lg, lb, inner_a),
                )?;
            }
        }

        // Terminal pads / floating warnings / hover highlights
        let picking_probe = state.floating_dmm.picking_probe.is_some();
        for pin in resolved.world_pins(comp.origin, comp.rotation) {
            let term = TerminalRef::new(comp.id, pin.id);
            let (px, py_base) = camera.world_to_screen(pin.pos.x as f32, pin.pos.y as f32, viewport);
            let py = py_base - lift_px;

            let is_hovered = state.hovered_terminal == Some(term);
            let is_floating = state.topology.components().len() > 1
                && state.netlist.floating_terminals.contains(&term);

            if is_hovered {
                theme::draw_rect_color(canvas, Rect::new(px - 6, py - 6, 13, 13), ACCENT_CYAN)?;
                theme::draw_rect_color(canvas, Rect::new(px - 5, py - 5, 11, 11), TEXT_PRIMARY)?;
            } else if state.active_tool == ToolMode::Wire || picking_probe {
                let dom_col = def
                    .electrical
                    .pins
                    .iter()
                    .find(|ep| ep.pin_id == pin.id)
                    .map_or(ACCENT_BLUE, |ep| match ep.domain {
                        PinDomain::Power => ACCENT_RED,
                        PinDomain::Ground => ACCENT_GREEN,
                        PinDomain::Analog => ACCENT_AMBER,
                        PinDomain::Digital(_) => ACCENT_CYAN,
                        PinDomain::MechanicalProxy => ACCENT_BLUE,
                    });
                theme::draw_rect_color(canvas, Rect::new(px - 4, py - 4, 9, 9), dom_col)?;
            } else if is_floating {
                theme::draw_rect_color(canvas, Rect::new(px - 4, py - 4, 9, 9), ACCENT_AMBER)?;
            }
        }

        let drag_invalid = state.move_drag.is_some()
            && state.is_selected(Selectable::Component(comp.id))
            && {
                let drag_ids: Vec<ComponentId> = state
                    .selection
                    .iter()
                    .filter_map(|s| match s {
                        Selectable::Component(cid) => Some(*cid),
                        _ => None,
                    })
                    .collect();
                state
                    .topology
                    .validate_component_placement_ignoring(
                        comp.def_id,
                        comp.origin,
                        comp.rotation,
                        comp.variant_index,
                        comp.size_scale,
                        &drag_ids,
                        catalog,
                    )
                    .is_err()
            };

        if fault_state == 2 || drag_invalid {
            draw_iso_bounds_outline_f(canvas, total_bounds, viewport, camera, lift_z, ACCENT_RED)?;
        } else if fault_state == 1 {
            draw_iso_bounds_outline_f(
                canvas,
                total_bounds,
                viewport,
                camera,
                lift_z,
                Color::RGB(249, 115, 22),
            )?;
        }
        if state.is_selected(Selectable::Component(comp.id)) {
            if !drag_invalid {
                draw_iso_bounds_outline_f(
                    canvas,
                    total_bounds,
                    viewport,
                    camera,
                    lift_z,
                    ACCENT_CYAN,
                )?;
            }
            draw_selected_optical_or_motion_cone(
                canvas,
                viewport,
                camera,
                comp,
                def,
                catalog,
                state,
                lift_px,
            )?;
        }
        if comp.locked {
            let (lx, ly) =
                camera.world_to_screen(total_bounds.min_x, total_bounds.min_y, viewport);
            draw_padlock_glyph(canvas, lx - 12, ly - lift_px - 18, ACCENT_AMBER)?;
        }

        // Dedicated Component Stress View overlay (only active when stress_view is toggled ON).
        if state.stress_view {
            if let Some(st) = stress_opt.or_else(|| {
                if comp.damaged {
                    compute_component_stress_thermal_for_variant(
                        def.electrical.model,
                        comp.def_id,
                        comp.variant_index,
                        comp.size_scale,
                        &comp.params,
                        def.electrical.max_power_watts,
                        0.0,
                        0.0,
                        0.0,
                        comp.damage,
                        true,
                        comp.temp_c,
                        ambient_c,
                        eff_th.as_ref(),
                    )
                } else {
                    None
                }
            }) {
                let (cx, cy) = total_bounds.center();
                let (scx, scy) = camera.world_to_screen(cx, cy, viewport);
                let top_h = if resolved.body_height_px > 24 {
                    resolved.body_height_px as f32 + 6.0
                } else {
                    28.0
                };
                let pill_y = scy - lift_px - (top_h * camera.zoom.clamp(0.75, 1.4)).round() as i32;
                let (border_col, text_col) = match st.level {
                    StressLevel::Safe => (ACCENT_GREEN, ACCENT_GREEN),
                    StressLevel::HighStress => (ACCENT_AMBER, ACCENT_AMBER),
                    StressLevel::Overloaded => (Color::RGB(249, 115, 22), Color::RGB(253, 186, 116)),
                    StressLevel::Damaged => (ACCENT_RED, ACCENT_RED),
                };
                let has_thermal = def.datasheet.thermal.is_some();
                let label = if st.level == StressLevel::Damaged {
                    if has_thermal {
                        format!("{} DAMAGED ({:.0}C)", comp.designator, comp.temp_c)
                    } else {
                        format!("{} DAMAGED", comp.designator)
                    }
                } else if has_thermal {
                    format!("{} ({}) {:.0}C", st.summary_label, st.percent_label, comp.temp_c)
                } else {
                    format!("{} ({})", st.summary_label, st.percent_label)
                };
                let (tw, th) = text_cache.measure(fonts, FontRole::MonoBold, 10, &label)?;
                let box_w = tw + 10;
                let box_h = th + 6;
                let box_r = Rect::new(scx - (box_w as i32) / 2, pill_y - box_h as i32, box_w, box_h);
                theme::draw_soft_shadow(canvas, box_r, 1, 2, 120)?;
                theme::fill_rect_color(canvas, box_r, Color::RGBA(11, 16, 26, 238))?;
                theme::draw_rect_color(canvas, box_r, border_col)?;
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoBold,
                    10,
                    text_col,
                    &label,
                    box_r.x() + 5,
                    box_r.y() + 3,
                    frame,
                )?;
            }
        }
    }

    // 4b. Render attached Red (+) / Black (-) multimeter probe tips on workspace endpoints.
    if state.floating_dmm.open {
        draw_dmm_probe_marker(
            canvas,
            viewport,
            camera,
            state,
            catalog,
            state.floating_dmm.red_probe,
            ProbePolarity::Red,
        )?;
        draw_dmm_probe_marker(
            canvas,
            viewport,
            camera,
            state,
            catalog,
            state.floating_dmm.black_probe,
            ProbePolarity::Black,
        )?;
    }

    // 5. Render active wire draft polyline.
    if let Some(draft) = &state.wire_draft {
        if let Some(start_gp) = state.topology.endpoint_world_pos(draft.start, catalog) {
            let mut screen_pts = Vec::with_capacity(draft.waypoints.len() + 2);
            let (sx0, sy0) = camera.world_to_screen(start_gp.x as f32, start_gp.y as f32, viewport);
            let z0 = (endpoint_z_lift(draft.start, state, catalog) * camera.zoom).round() as i32;
            screen_pts.push((sx0, sy0 - z0));

            for wp in &draft.waypoints {
                let (wx, wy) = camera.world_to_screen(wp.x as f32, wp.y as f32, viewport);
                screen_pts.push((wx, wy));
            }

            let (end_gp, end_z) = if let Some(term) = state.hovered_terminal {
                let pos = state
                    .topology
                    .terminal_world_pos(term, catalog)
                    .unwrap_or(state.cursor_grid);
                (pos, endpoint_z_lift(Endpoint::Terminal(term), state, catalog))
            } else if let Some(href) = state.hovered_hole {
                let pos = state
                    .topology
                    .endpoint_world_pos(Endpoint::BreadboardHole(href), catalog)
                    .unwrap_or(state.cursor_grid);
                (pos, BREADBOARD_SURFACE_Z)
            } else {
                (state.cursor_grid, 0.0)
            };

            let (ex, ey) = camera.world_to_screen(end_gp.x as f32, end_gp.y as f32, viewport);
            screen_pts.push((ex, ey - (end_z * camera.zoom).round() as i32));

            let (r, g, b) = draft.color.rgb();
            draw_thick_polyline(canvas, &screen_pts, Color::RGBA(r, g, b, 230), true, false)?;
            theme::draw_rect_color(
                canvas,
                Rect::new(ex - 5, ey - (end_z * camera.zoom).round() as i32 - 5, 11, 11),
                ACCENT_CYAN,
            )?;
        }
    }

    // 5b. Render crisp terminal pin tooltip badge when hovering a pin in Wire / Probe / wire-draft mode.
    if state.active_tool == ToolMode::Wire
        || state.active_tool == ToolMode::Probe
        || state.wire_draft.is_some()
        || state.floating_dmm.picking_probe.is_some()
    {
        if let Some(term) = state.hovered_terminal {
            if let (Some(comp), Some(gp)) = (
                state.topology.component(term.component),
                state.topology.terminal_world_pos(term, catalog),
            ) {
                if let Some(def) = catalog.by_id(comp.def_id) {
                    let lift_px =
                        (component_z_lift(comp.id, state, catalog) * camera.zoom).round() as i32;
                    let (px, py_raw) = camera.world_to_screen(gp.x as f32, gp.y as f32, viewport);
                    let py = py_raw - lift_px;
                    let pin_name = def
                        .footprint
                        .pins
                        .iter()
                        .find(|p| p.id == term.pin)
                        .map_or("Pin", |p| p.name);
                    let role = def
                        .electrical
                        .pins
                        .iter()
                        .find(|ep| ep.pin_id == term.pin)
                        .map_or("", |ep| ep.role);
                    let badge_txt = if role.is_empty() {
                        format!("{}:{pin_name}", comp.designator)
                    } else {
                        format!("{}:{pin_name} ({role})", comp.designator)
                    };
                    let (tw, th) = text_cache.measure(fonts, FontRole::MonoBold, 10, &badge_txt)?;
                    let bw = tw + 10;
                    let bh = th + 6;
                    let bx = (px + 10).clamp(viewport.x() + 4, viewport.x() + viewport.width() as i32 - bw as i32 - 4);
                    let by = (py - bh as i32 - 6).max(viewport.y() + 4);
                    let br = Rect::new(bx, by, bw, bh);
                    theme::draw_soft_shadow(canvas, br, 1, 2, 120)?;
                    theme::fill_rect_color(canvas, br, Color::RGBA(11, 16, 26, 244))?;
                    theme::draw_rect_color(canvas, br, ACCENT_CYAN)?;
                    text_cache.draw(
                        canvas,
                        fonts,
                        FontRole::MonoBold,
                        10,
                        TEXT_PRIMARY,
                        &badge_txt,
                        bx + 5,
                        by + 3,
                        frame,
                    )?;
                }
            }
        }
    }

    // 6. Render ghost placement preview when placing or dragging a component from drawer.
    let active_place_id = state.placement_def_id.or(state.catalog_drag);
    let mut active_place_issue: Option<String> = None;
    if let Some(def_id) = active_place_id {
        if viewport.contains_point(state.cursor_pos) {
            if let Some(def) = catalog.by_id(def_id) {
                if let Some(kind) = breadboard_kind_for_def(def_id) {
                    sprites.draw_breadboard(
                        canvas,
                        kind,
                        state.cursor_grid,
                        state.placement_rotation,
                        viewport,
                        camera,
                        145,
                    )?;
                } else {
                    let ghost_vi = resolve_variant_index(
                        def_id,
                        state.placement_variant_idx,
                        state.placement_size_scale,
                    );
                    let raw_ghost_scale =
                        resolve_variant(def_id, ghost_vi, state.placement_size_scale)
                            .map_or(state.placement_size_scale, |v| v.size_scale);
                    let ghost_scale = clamp_size_scale(
                        def.electrical.model,
                        def.footprint.pins.len(),
                        raw_ghost_scale,
                    );
                    let snapped_origin = state.topology.snap_placement_origin(
                        def_id,
                        state.cursor_grid,
                        state.placement_rotation,
                        ghost_vi,
                        ghost_scale,
                        catalog,
                    );
                    let placement_res = state.topology.validate_component_placement(
                        def_id,
                        snapped_origin,
                        state.placement_rotation,
                        ghost_vi,
                        ghost_scale,
                        None,
                        catalog,
                    );
                    let is_valid = placement_res.is_ok();
                    if let Err(issue) = placement_res {
                        active_place_issue = Some(issue.message());
                    }

                    let resolved_ghost = resolve_component_footprint(
                        def_id,
                        def.footprint,
                        ghost_vi,
                        ghost_scale,
                    );
                    let ghost_pins =
                        resolved_ghost.world_pins(snapped_origin, state.placement_rotation);
                    let on_bb = ghost_pins
                        .iter()
                        .any(|p| state.topology.find_breadboard_hole_at(p.pos).is_some());
                    let lift_z = if on_bb { BREADBOARD_SURFACE_Z } else { 0.0 };
                    let lift = (lift_z * camera.zoom).round() as i32;
                    let ghost_vp =
                        Rect::new(viewport.x(), viewport.y() - lift, viewport.width(), viewport.height());
                    let default_params: Vec<(&'static str, f64)> = def
                        .electrical
                        .params
                        .iter()
                        .map(|p| (p.key, p.default_value))
                        .collect();
                    let variant = component_sprite_variant(def, &default_params, 0.0);
                    sprites.draw_component(
                        canvas,
                        def,
                        snapped_origin,
                        state.placement_rotation,
                        ghost_vi,
                        ghost_scale,
                        variant,
                        0,
                        ghost_vp,
                        camera,
                        if is_valid { 165 } else { 110 },
                    )?;

                    if !is_valid {
                        let gb = resolved_ghost
                            .world_total_bounds_f(snapped_origin, state.placement_rotation);
                        draw_iso_bounds_outline_f(
                            canvas,
                            gb,
                            viewport,
                            camera,
                            lift_z,
                            ACCENT_RED,
                        )?;
                    }

                    for pin in ghost_pins {
                        let (px, py) =
                            camera.world_to_screen(pin.pos.x as f32, pin.pos.y as f32, viewport);
                        let snapped = state.topology.find_breadboard_hole_at(pin.pos).is_some();
                        let col = if !is_valid {
                            ACCENT_RED
                        } else if snapped {
                            ACCENT_GREEN
                        } else {
                            ACCENT_CYAN
                        };
                        theme::draw_rect_color(canvas, Rect::new(px - 4, py - lift - 4, 9, 9), col)?;
                    }
                }
            }
        }
    }

    // 7. Box marquee selection rectangle.
    if let Some((a, b)) = state.marquee_drag {
        let rx = a.0.min(b.0);
        let ry = a.1.min(b.1);
        let rw = (a.0 - b.0).abs().max(1) as u32;
        let rh = (a.1 - b.1).abs().max(1) as u32;
        let r = Rect::new(rx, ry, rw, rh);
        theme::fill_rect_color(canvas, r, Color::RGBA(59, 130, 246, 40))?;
        theme::draw_rect_color(canvas, r, ACCENT_BLUE)?;
    }

    // 8. Top-left workspace HUD strip.
    let hud_text = if let Some(pol) = state.floating_dmm.picking_probe {
        match pol {
            ProbePolarity::Red => "Multimeter: Click a pin or breadboard hole for RED (+) probe  |  Esc to cancel".to_string(),
            ProbePolarity::Black => "Multimeter: Click a pin or breadboard hole for BLACK (COM) probe  |  Esc to cancel".to_string(),
        }
    } else if let Some(def_id) = active_place_id {
        let name = catalog.by_id(def_id).map_or(def_id, |d| d.name);
        if let Some(msg) = active_place_issue {
            format!(
                "Place: {} ({} deg)  |  BLOCKED: {}",
                name,
                state.placement_rotation.degrees(),
                msg
            )
        } else {
            format!(
                "Place: {} ({} deg)  |  Click/Drop to place, X/R to rotate, Esc to cancel",
                name,
                state.placement_rotation.degrees()
            )
        }
    } else if state.wire_draft.is_some() {
        format!(
            "Routing {} wire  |  Click grid to bend, click terminal/hole/wire to finish, Esc to cancel",
            state.active_wire_color.label()
        )
    } else if state.movement_locked {
        format!(
            "MOVEMENT LOCKED  |  Circuit: {} comps, {} boards, {} wires  |  Zoom {}%",
            state.topology.components().len(),
            state.topology.breadboards().len(),
            state.topology.wires().len(),
            camera.zoom_percent()
        )
    } else {
        format!(
            "Circuit: {} comps, {} boards, {} wires  |  Zoom {}%",
            state.topology.components().len(),
            state.topology.breadboards().len(),
            state.topology.wires().len(),
            camera.zoom_percent()
        )
    };
    let (hud_tw, _) = text_cache.measure(fonts, FontRole::MonoRegular, 11, &hud_text)?;
    let hud_w = (hud_tw + 20).min(viewport.width().saturating_sub(24));
    let hud_rect = Rect::new(viewport.x() + 12, viewport.y() + 10, hud_w, 26);
    theme::draw_soft_shadow(canvas, hud_rect, 2, 2, 110)?;
    theme::fill_rect_color(canvas, hud_rect, Color::RGBA(13, 20, 34, 232))?;
    theme::draw_rect_color(
        canvas,
        hud_rect,
        if state.movement_locked {
            ACCENT_AMBER
        } else {
            BORDER_SUBTLE
        },
    )?;
    theme::fill_rect_color(
        canvas,
        Rect::new(hud_rect.x() + 1, hud_rect.y() + 1, 2, hud_rect.height().saturating_sub(2)),
        if state.movement_locked {
            ACCENT_AMBER
        } else {
            ACCENT_CYAN
        },
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        11,
        if state.movement_locked {
            ACCENT_AMBER
        } else {
            TEXT_SECONDARY
        },
        &hud_text,
        hud_rect.x() + 10,
        hud_rect.y() + 6,
        frame,
    )?;

    // Bottom-right navigation hint pill.
    let hint = "Click: Select/Place  |  W: Wire  |  X/R: Rotate  |  Del: Delete  |  Right-drag: Pan  |  Scroll: Zoom";
    let (hw, hh) = text_cache.measure(fonts, FontRole::UiRegular, 10, hint)?;
    let hint_w = hw + 14;
    let hint_x = viewport.x() + viewport.width() as i32 - hint_w as i32 - 12;
    let hint_y = viewport.y() + viewport.height() as i32 - hh as i32 - 14;
    if hint_x > viewport.x() + 10 {
        let hint_r = Rect::new(hint_x, hint_y, hint_w, hh + 6);
        theme::fill_rect_color(canvas, hint_r, Color::RGBA(11, 16, 26, 200))?;
        theme::draw_rect_color(canvas, hint_r, BORDER_SUBTLE)?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            10,
            TEXT_MUTED,
            hint,
            hint_x + 7,
            hint_y + 3,
            frame,
        )?;
    }

    canvas.set_clip_rect(None);
    Ok(())
}

fn draw_dmm_probe_marker(
    canvas: &mut WindowCanvas,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
    endpoint: Option<Endpoint>,
    polarity: ProbePolarity,
) -> Result<(), String> {
    let Some(ep) = endpoint else {
        return Ok(());
    };
    let Some(gp) = state.topology.endpoint_world_pos(ep, catalog) else {
        return Ok(());
    };
    let z_lift = endpoint_z_lift(ep, state, catalog);
    let (sx, sy0) = camera.world_to_screen(gp.x as f32, gp.y as f32, viewport);
    let sy = sy0 - (z_lift * camera.zoom).round() as i32;

    let (body_col, ring_col, x_off) = match polarity {
        ProbePolarity::Red => (ACCENT_RED, Color::RGB(254, 202, 202), -6),
        ProbePolarity::Black => (Color::RGB(28, 32, 40), Color::RGB(226, 232, 240), 6),
    };

    // Diagonal test lead needle pointing cleanly at pin/hole
    canvas.set_draw_color(ring_col);
    canvas.draw_line(Point::new(sx, sy), Point::new(sx + x_off, sy - 14))?;
    canvas.draw_line(Point::new(sx + 1, sy), Point::new(sx + x_off + 1, sy - 14))?;
    let cap = Rect::new(sx + x_off - 4, sy - 22, 9, 10);
    theme::fill_rect_color(canvas, cap, body_col)?;
    theme::draw_rect_color(canvas, cap, ring_col)?;
    Ok(())
}

pub fn breadboard_kind_for_def(def_id: &str) -> Option<pixelcircuit::core::breadboard::BreadboardKind> {
    pixelcircuit::core::breadboard::BreadboardKind::from_def_id(def_id)
}

pub fn component_z_lift(comp_id: ComponentId, state: &AppState, catalog: &ComponentCatalog) -> f32 {
    if let Some(comp) = state.topology.component(comp_id) {
        if let Some(resolved) = resolve_component_footprint_for(comp, catalog) {
            for pin in resolved.world_pins(comp.origin, comp.rotation) {
                if state
                    .netlist
                    .inserted_into
                    .contains_key(&TerminalRef::new(comp_id, pin.id))
                {
                    return BREADBOARD_SURFACE_Z;
                }
                if state.topology.find_breadboard_hole_at(pin.pos).is_some() {
                    return BREADBOARD_SURFACE_Z;
                }
            }
        }
    }
    0.0
}

fn endpoint_z_lift(ep: Endpoint, state: &AppState, catalog: &ComponentCatalog) -> f32 {
    match ep {
        Endpoint::BreadboardHole(_) => BREADBOARD_SURFACE_Z,
        Endpoint::Terminal(t) => component_z_lift(t.component, state, catalog),
        Endpoint::Junction(_) => 0.0,
    }
}

fn draw_breadboard_hole_highlights(
    canvas: &mut WindowCanvas,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
) -> Result<(), String> {
    let target = state.hovered_hole.or(state.inspected_hole);
    let Some(href) = target else {
        return Ok(());
    };
    let Some(bb) = state.topology.breadboard(href.board) else {
        return Ok(());
    };
    let lift_px = (BREADBOARD_SURFACE_Z * camera.zoom).round() as i32;

    for cid in bb.connected_holes(href.hole) {
        if let Some(pos) = bb.hole_world_pos(cid) {
            let (hx, hy) = camera.world_to_screen(pos.x as f32, pos.y as f32, viewport);
            let sy = hy - lift_px;
            let color = if cid == href.hole {
                ACCENT_GREEN
            } else {
                ACCENT_CYAN
            };
            theme::draw_rect_color(canvas, Rect::new(hx - 4, sy - 4, 9, 9), color)?;
        }
    }
    Ok(())
}

fn draw_isometric_grid(
    canvas: &mut WindowCanvas,
    viewport: Rect,
    camera: &IsoCamera,
) -> Result<(), String> {
    let extent = 48;
    for i in -extent..=extent {
        let is_origin = i == 0;
        let is_major = i % 4 == 0;

        let color_x = if is_origin {
            GRID_AXIS_Y
        } else if is_major {
            GRID_MAJOR
        } else {
            GRID_MINOR
        };
        canvas.set_draw_color(color_x);
        let (x1, y1) = camera.world_to_screen(i as f32, -extent as f32, viewport);
        let (x2, y2) = camera.world_to_screen(i as f32, extent as f32, viewport);
        canvas.draw_line(Point::new(x1, y1), Point::new(x2, y2))?;

        let color_y = if is_origin {
            GRID_AXIS_X
        } else if is_major {
            GRID_MAJOR
        } else {
            GRID_MINOR
        };
        canvas.set_draw_color(color_y);
        let (x3, y3) = camera.world_to_screen(-extent as f32, i as f32, viewport);
        let (x4, y4) = camera.world_to_screen(extent as f32, i as f32, viewport);
        canvas.draw_line(Point::new(x3, y3), Point::new(x4, y4))?;
    }
    Ok(())
}

fn draw_iso_bounds_outline(
    canvas: &mut WindowCanvas,
    bounds: GridRect,
    viewport: Rect,
    camera: &IsoCamera,
    z_lift: f32,
    color: Color,
) -> Result<(), String> {
    draw_iso_bounds_outline_f(
        canvas,
        GridBoundsF::from_grid_rect(bounds, 0.55),
        viewport,
        camera,
        z_lift,
        color,
    )
}

fn draw_iso_bounds_outline_f(
    canvas: &mut WindowCanvas,
    bounds: GridBoundsF,
    viewport: Rect,
    camera: &IsoCamera,
    z_lift: f32,
    color: Color,
) -> Result<(), String> {
    let lift_px = (z_lift * camera.zoom).round() as i32;
    let x0 = bounds.min_x - 0.15;
    let y0 = bounds.min_y - 0.15;
    let x1 = bounds.max_x + 0.15;
    let y1 = bounds.max_y + 0.15;
    let p0 = camera.world_to_screen(x0, y0, viewport);
    let p1 = camera.world_to_screen(x1, y0, viewport);
    let p2 = camera.world_to_screen(x1, y1, viewport);
    let p3 = camera.world_to_screen(x0, y1, viewport);
    let q0 = Point::new(p0.0, p0.1 - lift_px);
    let q1 = Point::new(p1.0, p1.1 - lift_px);
    let q2 = Point::new(p2.0, p2.1 - lift_px);
    let q3 = Point::new(p3.0, p3.1 - lift_px);
    // Soft outer halo for crisp high-contrast selection visibility over bright breadboards.
    canvas.set_draw_color(Color::RGBA(color.r, color.g, color.b, 85));
    for (ox, oy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        canvas.draw_line(Point::new(q0.x + ox, q0.y + oy), Point::new(q1.x + ox, q1.y + oy))?;
        canvas.draw_line(Point::new(q1.x + ox, q1.y + oy), Point::new(q2.x + ox, q2.y + oy))?;
        canvas.draw_line(Point::new(q2.x + ox, q2.y + oy), Point::new(q3.x + ox, q3.y + oy))?;
        canvas.draw_line(Point::new(q3.x + ox, q3.y + oy), Point::new(q0.x + ox, q0.y + oy))?;
    }
    canvas.set_draw_color(color);
    canvas.draw_line(q0, q1)?;
    canvas.draw_line(q1, q2)?;
    canvas.draw_line(q2, q3)?;
    canvas.draw_line(q3, q0)?;
    Ok(())
}

fn draw_thick_polyline(
    canvas: &mut WindowCanvas,
    pts: &[(i32, i32)],
    color: Color,
    thick: bool,
    outer_shadow: bool,
) -> Result<(), String> {
    canvas.set_draw_color(color);
    for seg in pts.windows(2) {
        let (x0, y0) = seg[0];
        let (x1, y1) = seg[1];
        // Clean uniform 3px base wire width, 4-5px outer shadow or active highlight
        canvas.draw_line(Point::new(x0, y0), Point::new(x1, y1))?;
        canvas.draw_line(Point::new(x0 + 1, y0), Point::new(x1 + 1, y1))?;
        canvas.draw_line(Point::new(x0, y0 + 1), Point::new(x1, y1 + 1))?;
        canvas.draw_line(Point::new(x0 - 1, y0), Point::new(x1 - 1, y1))?;
        canvas.draw_line(Point::new(x0, y0 - 1), Point::new(x1, y1 - 1))?;
        if thick || outer_shadow {
            canvas.draw_line(Point::new(x0 + 1, y0 + 1), Point::new(x1 + 1, y1 + 1))?;
            canvas.draw_line(Point::new(x0 - 1, y0 - 1), Point::new(x1 - 1, y1 - 1))?;
            if outer_shadow {
                canvas.draw_line(Point::new(x0 + 2, y0), Point::new(x1 + 2, y1))?;
                canvas.draw_line(Point::new(x0, y0 + 2), Point::new(x1, y1 + 2))?;
                canvas.draw_line(Point::new(x0 - 2, y0), Point::new(x1 - 2, y1))?;
                canvas.draw_line(Point::new(x0, y0 - 2), Point::new(x1, y1 - 2))?;
            }
        }
    }
    Ok(())
}

// =========================================================================
// Workspace Screen-Space Hit Testing
// =========================================================================

pub fn hit_test_terminal(
    sx: i32,
    sy: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
) -> Option<TerminalRef> {
    let base_radius = if state.active_tool == ToolMode::Wire
        || state.wire_draft.is_some()
        || state.floating_dmm.picking_probe.is_some()
    {
        16.0
    } else {
        13.0
    };
    let max_r2 = (base_radius * camera.zoom.clamp(0.8, 1.8)).powi(2) as i32;
    let mut best: Option<(i32, TerminalRef)> = None;
    for comp in state.topology.components().iter().rev() {
        let Some(resolved) = resolve_component_footprint_for(comp, catalog) else {
            continue;
        };
        let lift_px = (component_z_lift(comp.id, state, catalog) * camera.zoom).round() as i32;
        for pin in resolved.world_pins(comp.origin, comp.rotation) {
            let (px, py) = camera.world_to_screen(pin.pos.x as f32, pin.pos.y as f32, viewport);
            let dx = sx - px;
            let dy = sy - (py - lift_px);
            let d2 = dx * dx + dy * dy;
            if d2 <= max_r2 && best.map_or(true, |(bd, _)| d2 < bd) {
                best = Some((d2, TerminalRef::new(comp.id, pin.id)));
            }
        }
    }
    best.map(|(_, t)| t)
}

pub fn hit_test_breadboard_hole(
    sx: i32,
    sy: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
) -> Option<BreadboardHoleRef> {
    let lift_px = (BREADBOARD_SURFACE_Z * camera.zoom).round() as i32;
    let (wx, wy) = camera.screen_to_world_f(sx, sy + lift_px, viewport);
    let cand = GridPos::new(wx.round() as i32, wy.round() as i32);
    let max_r2 = (10.5 * camera.zoom.clamp(0.75, 1.8)).powi(2) as i32;

    for bb in state.topology.breadboards().iter().rev() {
        for dx in -1..=1 {
            for dy in -1..=1 {
                let p = cand.offset(dx, dy);
                if let Some(hole) = bb.hole_at_world_pos(p) {
                    let (hx, hy) = camera.world_to_screen(p.x as f32, p.y as f32, viewport);
                    let dist2 = (sx - hx).pow(2) + (sy - (hy - lift_px)).pow(2);
                    if dist2 <= max_r2 {
                        return Some(BreadboardHoleRef::new(bb.id, hole.id));
                    }
                }
            }
        }
    }
    None
}

pub fn hit_test_wire(
    sx: i32,
    sy: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
) -> Option<(WireId, GridPos)> {
    let threshold2 = 64.0_f32; // 8 px matches slightly thicker wire stroke
    for wire in state.topology.wires().iter().rev() {
        let Some(pts) = state.topology.wire_polyline(wire.id, catalog) else {
            continue;
        };
        let mut spts = Vec::with_capacity(pts.len());
        for (idx, gp) in pts.iter().enumerate() {
            let z = if idx == 0 {
                endpoint_z_lift(wire.a, state, catalog)
            } else if idx + 1 == pts.len() {
                endpoint_z_lift(wire.b, state, catalog)
            } else {
                0.0
            };
            let (px, py) = camera.world_to_screen(gp.x as f32, gp.y as f32, viewport);
            spts.push((px as f32, (py - (z * camera.zoom).round() as i32) as f32));
        }
        for seg in spts.windows(2) {
            let d2 = dist_sq_to_segment(sx as f32, sy as f32, seg[0], seg[1]);
            if d2 <= threshold2 {
                let grid_pos = camera.screen_to_grid(sx, sy, viewport);
                return Some((wire.id, grid_pos));
            }
        }
    }
    None
}

pub fn hit_test_components_all(
    sx: i32,
    sy: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
) -> Vec<ComponentId> {
    let mut comp_order: Vec<usize> = (0..state.topology.components().len()).collect();
    comp_order.sort_by_key(|&idx| {
        let c = &state.topology.components()[idx];
        (c.origin.x + c.origin.y, c.id.0)
    });

    let mut hits = Vec::new();
    for idx in comp_order.into_iter().rev() {
        let comp = &state.topology.components()[idx];
        let Some(def) = catalog.by_id(comp.def_id) else {
            continue;
        };
        let resolved = resolve_component_footprint(
            comp.def_id,
            def.footprint,
            comp.variant_index,
            comp.size_scale,
        );
        let lift_px = (component_z_lift(comp.id, state, catalog) * camera.zoom).round() as i32;
        let (gx, gy) =
            camera.screen_to_world_f(sx, sy + lift_px + (8.0 * camera.zoom) as i32, viewport);
        let bounds = resolved.world_total_bounds_f(comp.origin, comp.rotation);
        let in_footprint = gx >= bounds.min_x - 0.25
            && gx <= bounds.max_x + 0.25
            && gy >= bounds.min_y - 0.25
            && gy <= bounds.max_y + 0.25;

        if in_footprint {
            hits.push(comp.id);
            continue;
        }
        if resolved.body_height_px > 20 {
            let h_f = resolved.body_height_px as f32;
            let (cx, cy) = bounds.center();
            let half_x = (bounds.width() * 0.5).max(0.5);
            let half_y = (bounds.height() * 0.5).max(0.5);
            for frac in [0.4_f32, 0.7_f32, 0.95_f32] {
                let z_off = (h_f * frac * camera.zoom).round() as i32;
                let (ugx, ugy) = camera.screen_to_world_f(sx, sy + lift_px + z_off, viewport);
                if (ugx - cx).abs() <= half_x && (ugy - cy).abs() <= half_y {
                    hits.push(comp.id);
                    break;
                }
            }
        }
    }
    hits
}

pub fn hit_test_component(
    sx: i32,
    sy: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
) -> Option<ComponentId> {
    hit_test_components_all(sx, sy, viewport, camera, state, catalog)
        .into_iter()
        .next()
}

pub fn hit_test_breadboard(
    sx: i32,
    sy: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
) -> Option<BreadboardId> {
    let lift_px = (BREADBOARD_SURFACE_Z * camera.zoom).round() as i32;
    let (gx, gy) = camera.screen_to_world_f(sx, sy + lift_px, viewport);
    for bb in state.topology.breadboards().iter().rev() {
        let b = bb.world_bounds();
        if gx >= b.min_x as f32 - 0.5
            && gx <= b.max_x as f32 + 0.5
            && gy >= b.min_y as f32 - 0.5
            && gy <= b.max_y as f32 + 0.5
        {
            return Some(bb.id);
        }
    }
    None
}

pub fn collect_marquee_selection(
    rect: Rect,
    viewport: Rect,
    camera: &IsoCamera,
    state: &AppState,
    catalog: &ComponentCatalog,
) -> Vec<Selectable> {
    let mut out = Vec::new();
    for comp in state.topology.components() {
        if let Some(resolved) = resolve_component_footprint_for(comp, catalog) {
            let b = resolved.world_total_bounds_f(comp.origin, comp.rotation);
            let (cx, cy) = b.center();
            let lift_px = (component_z_lift(comp.id, state, catalog) * camera.zoom).round() as i32;
            let (sx, sy) = camera.world_to_screen(cx, cy, viewport);
            if rect.contains_point((sx, sy - lift_px)) {
                out.push(Selectable::Component(comp.id));
            }
        }
    }
    for bb in state.topology.breadboards() {
        let b = bb.world_bounds();
        let cx = (b.min_x + b.max_x) as f32 * 0.5;
        let cy = (b.min_y + b.max_y) as f32 * 0.5;
        let (sx, sy) = camera.world_to_screen(cx, cy, viewport);
        if rect.contains_point((sx, sy)) {
            out.push(Selectable::Breadboard(bb.id));
        }
    }
    out
}

fn draw_padlock_glyph(
    canvas: &mut WindowCanvas,
    x: i32,
    y: i32,
    color: Color,
) -> Result<(), String> {
    theme::fill_rect_color(canvas, Rect::new(x - 1, y + 3, 9, 7), Color::RGBA(12, 16, 24, 225))?;
    theme::draw_rect_color(canvas, Rect::new(x, y + 4, 7, 5), color)?;
    canvas.set_draw_color(color);
    canvas.draw_rect(Rect::new(x + 1, y, 5, 5))?;
    Ok(())
}

fn dist_sq_to_segment(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len2 = dx * dx + dy * dy;
    if len2 <= 1e-4 {
        return (px - a.0).powi(2) + (py - a.1).powi(2);
    }
    let t = (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0);
    let qx = a.0 + t * dx;
    let qy = a.1 + t * dy;
    (px - qx).powi(2) + (py - qy).powi(2)
}

#[allow(clippy::too_many_arguments)]
fn draw_selected_optical_or_motion_cone(
    canvas: &mut WindowCanvas,
    viewport: Rect,
    camera: &IsoCamera,
    comp: &ComponentInstance,
    def: &ComponentDef,
    catalog: &ComponentCatalog,
    state: &AppState,
    lift_px: i32,
) -> Result<(), String> {
    let (half_angle_deg, range_grid, col_outline, col_ray) = match def.electrical.model {
        ElectricalModelKind::SensorActuator(TransducerKind::OpticalMotion) => {
            let range = comp.param("range_grid").unwrap_or(14.0).clamp(3.0, 40.0) as f32;
            let active = state
                .transient
                .optical_field
                .motion_detected
                .get(&comp.id)
                .copied()
                .unwrap_or(false);
            let c1 = if active {
                Color::RGBA(74, 222, 128, 190)
            } else {
                Color::RGBA(56, 189, 248, 160)
            };
            let c2 = if active {
                Color::RGBA(74, 222, 128, 70)
            } else {
                Color::RGBA(56, 189, 248, 55)
            };
            (20.0_f32, range, c1, c2)
        }
        ElectricalModelKind::SensorActuator(TransducerKind::PirMotion) => {
            let range = comp.param("range_grid").unwrap_or(20.0).clamp(4.0, 60.0) as f32;
            let active = state
                .transient
                .optical_field
                .motion_detected
                .get(&comp.id)
                .copied()
                .unwrap_or(false);
            let c1 = if active {
                Color::RGBA(251, 146, 60, 210)
            } else {
                Color::RGBA(245, 158, 11, 150)
            };
            let c2 = if active {
                Color::RGBA(251, 146, 60, 75)
            } else {
                Color::RGBA(245, 158, 11, 48)
            };
            (55.0_f32, range, c1, c2)
        }
        ElectricalModelKind::Led(_) => {
            let v = resolve_variant(comp.def_id, comp.variant_index, comp.size_scale);
            let half_a = v.and_then(|s| s.viewing_angle_deg).unwrap_or(60.0) * 0.5;
            let bright = state
                .transient
                .last_solution
                .as_ref()
                .and_then(|s| s.component_readings.get(&comp.id))
                .map_or(0.0_f32, |r| r.led_brightness);
            if bright <= 0.02 {
                return Ok(());
            }
            let alpha_o = (80.0_f32 + bright * 110.0).clamp(80.0, 210.0) as u8;
            let alpha_i = (30.0_f32 + bright * 50.0).clamp(30.0, 95.0) as u8;
            (
                half_a,
                10.0,
                Color::RGBA(250, 204, 21, alpha_o),
                Color::RGBA(253, 224, 71, alpha_i),
            )
        }
        _ => return Ok(()),
    };

    let (cx, cy) = component_world_center(comp, catalog);
    let (fx, fy) = component_forward_dir(comp.def_id, comp.rotation);
    let base_angle = fy.atan2(fx) as f32;
    let half_rad = half_angle_deg.to_radians();
    let (sx0, sy0_raw) = camera.world_to_screen(cx as f32, cy as f32, viewport);
    let sy0 = sy0_raw - lift_px;

    let steps = 12usize;
    let mut arc_pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = base_angle - half_rad + t * (2.0 * half_rad);
        let wx = cx as f32 + a.cos() * range_grid;
        let wy = cy as f32 + a.sin() * range_grid;
        let (px, py_raw) = camera.world_to_screen(wx, wy, viewport);
        arc_pts.push(Point::new(px, py_raw - lift_px));
    }

    canvas.set_draw_color(col_ray);
    for pt in &arc_pts {
        canvas.draw_line(Point::new(sx0, sy0), *pt)?;
    }
    canvas.set_draw_color(col_outline);
    if let (Some(&first), Some(&last)) = (arc_pts.first(), arc_pts.last()) {
        canvas.draw_line(Point::new(sx0, sy0), first)?;
        canvas.draw_line(Point::new(sx0, sy0), last)?;
    }
    for win in arc_pts.windows(2) {
        canvas.draw_line(win[0], win[1])?;
    }
    Ok(())
}
