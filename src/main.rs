mod app;
mod render;
mod ui;

use std::path::Path;
use std::sync::mpsc;
use std::time::Instant;

use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::GridPos;
use pixelcircuit::core::electrical::{
    clamp_size_scale, format_engineering, parse_engineering, size_scale_bounds,
    validate_param_value, ComponentCategory, ElectricalModelKind, ParamUnit,
};
use pixelcircuit::core::persistence::{load_project_from_file, save_project_to_file};
use pixelcircuit::core::topology::{
    ComponentId, Endpoint, PersistedMcuProgram, TopologyStore, WireColor,
};
use pixelcircuit::core::variants::{
    default_variant_index, resolve_variant, resolve_variant_index, variants_for_def,
};
use pixelcircuit::sim::avr::{examples::ARDUINO_EXAMPLES, UnoR3Runtime, UnoRunMode};
use pixelcircuit::sim::dc::measure_equivalent_resistance;
use pixelcircuit::sim::linear::SimError;
use pixelcircuit::sim::mcu_toolchain::{compile_uno_sketch, load_firmware_file};
use pixelcircuit::sim::transient::advance_component_damage;
use sdl2::event::{Event, WindowEvent};
use sdl2::keyboard::Keycode;
use sdl2::mouse::{Cursor, MouseButton, SystemCursor};
use sdl2::rect::Rect;
use sdl2::render::BlendMode;

use crate::app::commands::Selectable;
use crate::app::sketch_editor;
use crate::app::state::{
    AppState, BottomTab, LibraryScrollDragState, LogLevel, MoveDragState, MultimeterMode,
    OverlapSelectionMenu, ParamTextEdit, ProbePolarity, SimStatus, SizeSliderDragState,
    SplitterKind, ToolMode, TopMenu, UnoTextField, ValueSliderDragState, WidgetId, WireDraft,
};
use crate::render::iso::IsoCamera;
use crate::render::sprites::SpriteCache;
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::render::workspace_view::{
    breadboard_kind_for_def, collect_marquee_selection, hit_test_breadboard,
    hit_test_breadboard_hole, hit_test_component, hit_test_components_all, hit_test_terminal,
    hit_test_wire, render_workspace,
};
use crate::ui::bench_psu_dock::{
    render_bench_psu_dock, PSU_MAX_AMPS, PSU_MAX_VOLTS, PSU_MIN_AMPS,
};
use crate::ui::bottom_panel::{render_bottom_panel, uno_editor_layout};
use crate::ui::controls::{
    param_slider_scale, slider_frac_to_value, smart_step_value, SliderScale, ValueSliderTarget,
};
use crate::ui::explanation_window::{explanation_modal_rect, render_explanation_window};
use crate::ui::hit_map::{HitMap, WidgetAction};
use crate::ui::inspector_panel::render_inspector_panel;
use crate::ui::layout::WorkspaceLayout;
use crate::ui::library_panel::{
    library_content_height, library_list_rect, library_max_scroll, library_scrollbar_geometry,
    render_library_panel,
};
use crate::ui::multimeter_window::render_floating_multimeter;
use crate::ui::status_bar::render_status_bar;
use crate::ui::theme::{self, BORDER_STRONG, SPLITTER_HOVER};
use crate::ui::toolbar::{render_active_dropdown, render_title_bar, render_toolbar};

struct CursorBank {
    arrow: Cursor,
    size_we: Cursor,
    size_ns: Cursor,
    hand: Cursor,
    ibeam: Cursor,
    size_all: Cursor,
}

impl CursorBank {
    fn load() -> Result<Self, String> {
        Ok(Self {
            arrow: Cursor::from_system(SystemCursor::Arrow)?,
            size_we: Cursor::from_system(SystemCursor::SizeWE)?,
            size_ns: Cursor::from_system(SystemCursor::SizeNS)?,
            hand: Cursor::from_system(SystemCursor::Hand)?,
            ibeam: Cursor::from_system(SystemCursor::IBeam)?,
            size_all: Cursor::from_system(SystemCursor::SizeAll)?,
        })
    }

    fn set(&self, kind: ActiveCursor) {
        match kind {
            ActiveCursor::Arrow => self.arrow.set(),
            ActiveCursor::SizeWE => self.size_we.set(),
            ActiveCursor::SizeNS => self.size_ns.set(),
            ActiveCursor::Hand => self.hand.set(),
            ActiveCursor::IBeam => self.ibeam.set(),
            ActiveCursor::SizeAll => self.size_all.set(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveCursor {
    Arrow,
    SizeWE,
    SizeNS,
    Hand,
    IBeam,
    SizeAll,
}

#[derive(Default, Clone, Copy)]
struct ModState {
    ctrl: bool,
    shift: bool,
}

fn main() -> Result<(), String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let ttf = sdl2::ttf::init().map_err(|e| e.to_string())?;

    let mut window = video
        .window("PixelCircuit — Native Electronics Laboratory", 1360, 840)
        .position_centered()
        .resizable()
        .allow_highdpi()
        .build()
        .map_err(|e| e.to_string())?;

    window
        .set_minimum_size(760, 520)
        .map_err(|e| e.to_string())?;

    video.text_input().start();

    let mut canvas = window
        .into_canvas()
        .present_vsync()
        .build()
        .map_err(|e| e.to_string())?;
    canvas.set_blend_mode(BlendMode::Blend);

    let texture_creator = canvas.texture_creator();
    let mut fonts = FontBank::load(&ttf)?;
    let mut text_cache = TextCache::new(&texture_creator, 1024);
    let mut sprites = SpriteCache::new(&texture_creator);

    let cursors = CursorBank::load()?;
    let mut current_cursor = ActiveCursor::Arrow;
    cursors.set(current_cursor);

    let catalog = ComponentCatalog::new();
    let mut state = AppState::new(&catalog);
    state.uno_editor_char_w = fonts
        .font(FontRole::MonoRegular, 10)
        .and_then(|f| f.size_of("M").map_err(|e| e.to_string()))
        .map(|(w, _)| (w as f32).max(4.0))
        .unwrap_or(6.0);
    let mut camera = IsoCamera::default();
    let mut hit_map = HitMap::new();
    let mut event_pump = sdl.event_pump()?;
    let mut mods = ModState::default();

    let mut frame: u64 = 0;
    let mut last_sim_tick = Instant::now();
    let mut last_solved_version: u64 = u64::MAX;

    'running: loop {
        frame = frame.wrapping_add(1);

        let (win_w, win_h) = canvas.window().size();
        let (out_w, out_h) = canvas.output_size().unwrap_or((win_w, win_h));
        let scale_x = out_w as f32 / win_w.max(1) as f32;
        let scale_y = out_h as f32 / win_h.max(1) as f32;
        canvas.set_scale(scale_x, scale_y)?;

        state.floating_dmm.clamp_to_bounds(win_w as i32, win_h as i32);

        let layout = WorkspaceLayout::compute(
            win_w,
            win_h,
            state.left_width,
            state.right_width,
            state.bottom_height,
            state.drawer_open,
        );

        if let Some(first_event) = event_pump.wait_event_timeout(16) {
            handle_event(
                first_event,
                &mut state,
                &mut camera,
                &catalog,
                &layout,
                &hit_map,
                &mut mods,
                &mut canvas,
            );
            let queued: Vec<Event> = event_pump.poll_iter().collect();
            for ev in queued {
                handle_event(
                    ev,
                    &mut state,
                    &mut camera,
                    &catalog,
                    &layout,
                    &hit_map,
                    &mut mods,
                    &mut canvas,
                );
            }
        }

        if state.should_quit {
            break 'running;
        }

        state.sync_netlist(&catalog);
        poll_uno_compile(&mut state);

        // Live simulation execution when Running.
        if state.sim_status == SimStatus::Running {
            let topo_changed = last_solved_version != state.topology.topology_version();
            let elapsed = last_sim_tick.elapsed();
            if topo_changed || elapsed.as_millis() >= 33 {
                let damage_dt = if topo_changed {
                    0.0
                } else {
                    elapsed.as_secs_f64().clamp(0.01, 0.25)
                };
                let has_uno = state
                    .topology
                    .components()
                    .iter()
                    .any(|c| c.def_id == "arduino_uno_r3");
                if has_uno && !topo_changed {
                    for _ in 0..4 {
                        run_sim_step(&mut state, &catalog, 0.005, damage_dt * 0.25, false);
                    }
                } else {
                    run_sim_step(&mut state, &catalog, 0.001, damage_dt, false);
                }
                last_solved_version = state.topology.topology_version();
                last_sim_tick = Instant::now();
            }
        }

        // Refresh floating multimeter ohmmeter measurement when active.
        if state.floating_dmm.open
            && state.floating_dmm.mode == MultimeterMode::Resistance
            && state.floating_dmm.last_ohm_result.is_none()
        {
            refresh_floating_dmm_ohm(&mut state, &catalog);
        }

        let (mx, my) = state.cursor_pos;
        state.hovered_widget = hit_map.hit_test(mx, my).map(|t| t.id);

        let desired_cursor = if state.panning_canvas || state.floating_dmm.drag_offset.is_some() {
            ActiveCursor::SizeAll
        } else if state.dragging_size_slider.is_some()
            || state.dragging_value_slider.is_some()
            || state.dragging_library_scroll.is_some()
        {
            ActiveCursor::Hand
        } else if let Some(sp) = state.dragging_splitter {
            match sp {
                SplitterKind::Left | SplitterKind::Right => ActiveCursor::SizeWE,
                SplitterKind::Bottom => ActiveCursor::SizeNS,
            }
        } else {
            match state.hovered_widget {
                Some(WidgetId::Splitter(SplitterKind::Left | SplitterKind::Right)) => {
                    ActiveCursor::SizeWE
                }
                Some(WidgetId::Splitter(SplitterKind::Bottom)) => ActiveCursor::SizeNS,
                Some(WidgetId::MultimeterDragBar) => ActiveCursor::SizeAll,
                Some(
                    WidgetId::SearchBox | WidgetId::ParamEditBox(_) | WidgetId::UnoTextInput(_),
                ) => ActiveCursor::IBeam,
                Some(_) => ActiveCursor::Hand,
                None => {
                    if layout.center_workspace.contains_point((mx, my))
                        && state.active_tool == ToolMode::Pan
                    {
                        ActiveCursor::SizeAll
                    } else if layout.center_workspace.contains_point((mx, my))
                        && (state.active_tool == ToolMode::Wire
                            || state.floating_dmm.picking_probe.is_some()
                            || state.hovered_terminal.is_some()
                            || state.hovered_hole.is_some())
                    {
                        ActiveCursor::Hand
                    } else {
                        ActiveCursor::Arrow
                    }
                }
            }
        };

        if desired_cursor != current_cursor {
            current_cursor = desired_cursor;
            cursors.set(current_cursor);
        }

        let (win_w, win_h) = canvas.window().size();
        let layout = WorkspaceLayout::compute(
            win_w,
            win_h,
            state.left_width,
            state.right_width,
            state.bottom_height,
            state.drawer_open,
        );
        let max_lib_scroll = library_max_scroll(
            layout.left_panel,
            &catalog,
            &state.search_query,
            &state.collapsed_categories,
        );
        state.library_scroll = state.library_scroll.clamp(0, max_lib_scroll);

        hit_map.clear();
        canvas.set_draw_color(theme::BG_CANVAS);
        canvas.clear();

        render_workspace(
            &mut canvas,
            layout.center_workspace,
            &camera,
            &state,
            &catalog,
            &mut sprites,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_bench_psu_dock(
            &mut canvas,
            layout.center_workspace,
            &state,
            &mut hit_map,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_library_panel(
            &mut canvas,
            layout.left_panel,
            &catalog,
            &state,
            &mut hit_map,
            &mut sprites,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_inspector_panel(
            &mut canvas,
            layout.right_panel,
            &catalog,
            &state,
            &mut hit_map,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_bottom_panel(
            &mut canvas,
            layout.bottom_panel,
            &catalog,
            &state,
            &mut hit_map,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_splitters(&mut canvas, &layout, &state, &mut hit_map)?;

        render_toolbar(
            &mut canvas,
            layout.toolbar,
            &state,
            &camera,
            &mut hit_map,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_title_bar(
            &mut canvas,
            layout.title_bar,
            &state,
            &mut hit_map,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_status_bar(
            &mut canvas,
            layout.status_bar,
            &catalog,
            &state,
            &camera,
            &mut hit_map,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_floating_multimeter(
            &mut canvas,
            &state,
            &catalog,
            &mut hit_map,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_overlap_menu(
            &mut canvas,
            win_w,
            win_h,
            &state,
            &catalog,
            &mut hit_map,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_overlap_menu(
            &mut canvas,
            win_w,
            win_h,
            &state,
            &catalog,
            &mut hit_map,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_explanation_window(
            &mut canvas,
            win_w,
            win_h,
            &state,
            &catalog,
            &mut hit_map,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        render_active_dropdown(
            &mut canvas,
            layout.title_bar,
            &state,
            &mut hit_map,
            &mut fonts,
            &mut text_cache,
            frame,
        )?;

        canvas.present();
    }

    Ok(())
}

fn refresh_workspace_hover(
    x: i32,
    y: i32,
    viewport: Rect,
    camera: &IsoCamera,
    state: &mut AppState,
    catalog: &ComponentCatalog,
) {
    if !viewport.contains_point((x, y)) {
        state.hovered_terminal = None;
        state.hovered_hole = None;
        state.hovered_wire = None;
        return;
    }
    state.cursor_grid = camera.screen_to_grid(x, y, viewport);
    state.hovered_terminal = hit_test_terminal(x, y, viewport, camera, state, catalog);
    state.hovered_hole = if state.hovered_terminal.is_none() {
        hit_test_breadboard_hole(x, y, viewport, camera, state)
    } else {
        None
    };
    state.hovered_wire = if state.hovered_terminal.is_none() && state.hovered_hole.is_none() {
        hit_test_wire(x, y, viewport, camera, state, catalog).map(|(w, _)| w)
    } else {
        None
    };
}

#[allow(clippy::too_many_arguments)]
fn render_overlap_menu(
    canvas: &mut sdl2::render::WindowCanvas,
    win_w: u32,
    win_h: u32,
    state: &AppState,
    catalog: &ComponentCatalog,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    let Some(ref menu) = state.overlap_menu else {
        return Ok(());
    };
    let entries: Vec<(ComponentId, String)> = menu
        .candidates
        .iter()
        .filter_map(|&cid| {
            let comp = state.topology.component(cid)?;
            let name = catalog
                .by_id(comp.def_id)
                .map_or(comp.def_id, |d| d.name);
            Some((cid, format!("{} - {}", comp.designator, name)))
        })
        .collect();
    if entries.is_empty() {
        return Ok(());
    }

    let row_h = 24;
    let header_h = 22;
    let menu_w = 246i32;
    let menu_h = header_h + (entries.len() as i32) * row_h + 6;
    let max_x = (win_w as i32 - menu_w - 8).max(8);
    let max_y = (win_h as i32 - menu_h - 8).max(8);
    let x = menu.screen_pos.0.clamp(8, max_x);
    let y = menu.screen_pos.1.clamp(8, max_y);
    let popup_rect = Rect::new(x, y, menu_w as u32, menu_h as u32);

    theme::draw_panel_frame(canvas, popup_rect, theme::BG_DROPDOWN, theme::BORDER_STRONG)?;
    theme::fill_rect_color(
        canvas,
        Rect::new(x + 1, y + 1, (menu_w - 2) as u32, header_h as u32),
        theme::BG_PANEL_HEADER,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        11,
        theme::TEXT_SECONDARY,
        "Select Overlapping Component",
        x + 8,
        y + 4,
        frame,
    )?;

    let mut ry = y + header_h + 3;
    for (idx, (cid, label)) in entries.into_iter().enumerate() {
        let wid = WidgetId::OverlapMenuItem(idx);
        let row_r = Rect::new(x + 4, ry, (menu_w - 8) as u32, (row_h - 2) as u32);
        let hovered = state.hovered_widget == Some(wid);
        let selected = state.is_selected(Selectable::Component(cid));
        if hovered || selected {
            theme::fill_rect_color(
                canvas,
                row_r,
                if hovered {
                    theme::BG_SELECTED_HOVER
                } else {
                    theme::BG_SELECTED
                },
            )?;
            theme::draw_rect_color(
                canvas,
                row_r,
                if selected {
                    theme::ACCENT_CYAN
                } else {
                    theme::BORDER_FOCUS
                },
            )?;
        }
        text_cache.draw(
            canvas,
            fonts,
            if selected {
                FontRole::UiBold
            } else {
                FontRole::UiRegular
            },
            11,
            if selected || hovered {
                theme::TEXT_PRIMARY
            } else {
                theme::TEXT_SECONDARY
            },
            &label,
            row_r.x() + 7,
            row_r.y() + 4,
            frame,
        )?;
        hit_map.push(row_r, wid, WidgetAction::SelectOverlapComponent(cid));
        ry += row_h;
    }

    Ok(())
}

fn refresh_floating_dmm_ohm(state: &mut AppState, catalog: &ComponentCatalog) {
    let (Some(red_ep), Some(black_ep)) =
        (state.floating_dmm.red_probe, state.floating_dmm.black_probe)
    else {
        state.floating_dmm.last_ohm_result = None;
        return;
    };
    let (Some(na), Some(nb)) = (
        state.netlist.net_of_endpoint(red_ep),
        state.netlist.net_of_endpoint(black_ep),
    ) else {
        state.floating_dmm.last_ohm_result = None;
        return;
    };
    let res = measure_equivalent_resistance(
        &state.topology,
        &state.netlist,
        catalog,
        &mut state.solver_ws,
        na,
        nb,
        state.transient.last_solution.as_ref(),
    );
    state.floating_dmm.last_ohm_result = Some(res);
}

fn run_sim_step(
    state: &mut AppState,
    catalog: &ComponentCatalog,
    dt: f64,
    damage_dt: f64,
    log_success: bool,
) {
    state.sync_netlist(catalog);
    let watched = state.primary_selected_component();

    let shunt_pair = if state.floating_dmm.open
        && state.floating_dmm.mode == MultimeterMode::Current
    {
        match (
            state
                .floating_dmm
                .red_probe
                .and_then(|e| state.netlist.net_of_endpoint(e)),
            state
                .floating_dmm
                .black_probe
                .and_then(|e| state.netlist.net_of_endpoint(e)),
        ) {
            (Some(na), Some(nb)) if na != nb => Some((na, nb)),
            _ => None,
        }
    } else {
        None
    };

    let probe_nets = match (
        state
            .floating_dmm
            .red_probe
            .and_then(|e| state.netlist.net_of_endpoint(e)),
        state
            .floating_dmm
            .black_probe
            .and_then(|e| state.netlist.net_of_endpoint(e)),
    ) {
        (Some(na), Some(nb)) => Some((na, nb)),
        _ => None,
    };

    let had_error = state.last_sim_error.is_some();
    let step_outcome = match state.transient.step_with_shunt(
        dt,
        &state.topology,
        &state.netlist,
        catalog,
        &mut state.solver_ws,
        watched,
        shunt_pair,
    ) {
        Ok(sol) => {
            let dmm_dv = probe_nets.map(|(na, nb)| sol.net_voltage(na) - sol.net_voltage(nb));
            let log_payload = if log_success || had_error {
                let msg = format!(
                    "Solved {} net(s), {} iter(s), P_total = {:.3} W.",
                    sol.node_voltages.len(),
                    sol.iterations,
                    sol.total_power_watts
                );
                let unsupported = if sol.unsupported_components.is_empty() {
                    None
                } else {
                    Some(format!(
                        "Unsupported parts (not simulated): {}",
                        sol.unsupported_components.join(", ")
                    ))
                };
                Some((msg, unsupported))
            } else {
                None
            };
            Ok((dmm_dv, log_payload))
        }
        Err(err) => Err(err),
    };

    match step_outcome {
        Ok((dmm_dv, log_payload)) => {
            if let Some(dv) = dmm_dv {
                let t = state.transient.time_sec;
                state.transient.push_dmm_ac_sample(t, dv);
            }
            state.last_sim_error = None;
            if let Some((msg, unsupported)) = log_payload {
                state.push_log(LogLevel::Success, "SOLVER", msg);
                if let Some(u_msg) = unsupported {
                    state.push_log(LogLevel::Warn, "MODEL", u_msg);
                }
            }
            if damage_dt > 0.0 {
                let newly_damaged = if let Some(ref sol) = state.transient.last_solution {
                    advance_component_damage(&mut state.topology, sol, catalog, damage_dt)
                } else {
                    Vec::new()
                };
                if !newly_damaged.is_empty() {
                    state.dirty_project = true;
                    for (_cid, designator) in newly_damaged {
                        state.push_log(
                            LogLevel::Warn,
                            "DAMAGE",
                            format!("{designator} FAILED (Open Circuit) due to electrical overload/over-temperature."),
                        );
                    }
                    // Immediately re-solve so failed component drops current to open-circuit.
                    let _ = state.transient.step_with_shunt(
                        0.0,
                        &state.topology,
                        &state.netlist,
                        catalog,
                        &mut state.solver_ws,
                        watched,
                        shunt_pair,
                    );
                }
            }
        }
        Err(SimError::EmptyCircuit) => {
            state.last_sim_error = None;
            state.transient.last_solution = None;
        }
        Err(err) => {
            let err_str = err.to_string();
            if state.last_sim_error.as_deref() != Some(&err_str) {
                state.push_log(LogLevel::Warn, "SOLVER", err_str.clone());
                state.last_sim_error = Some(err_str);
            }
        }
    }
    if state.floating_dmm.open && state.floating_dmm.mode == MultimeterMode::Resistance {
        refresh_floating_dmm_ohm(state, catalog);
    }
}

fn render_splitters(
    canvas: &mut sdl2::render::WindowCanvas,
    layout: &WorkspaceLayout,
    state: &AppState,
    hit_map: &mut HitMap,
) -> Result<(), String> {
    let mut splitters = vec![
        (SplitterKind::Right, layout.right_splitter),
        (SplitterKind::Bottom, layout.bottom_splitter),
    ];
    if state.drawer_open && layout.left_splitter.width() > 0 {
        splitters.push((SplitterKind::Left, layout.left_splitter));
    }

    for (kind, rect) in splitters {
        let id = WidgetId::Splitter(kind);
        let active = state.dragging_splitter == Some(kind) || state.hovered_widget == Some(id);
        theme::fill_rect_color(canvas, rect, theme::BG_CANVAS)?;

        let bar = match kind {
            SplitterKind::Left | SplitterKind::Right => {
                Rect::new(rect.x() + 2, rect.y(), 1, rect.height())
            }
            SplitterKind::Bottom => Rect::new(rect.x(), rect.y() + 2, rect.width(), 1),
        };
        theme::fill_rect_color(
            canvas,
            bar,
            if active { SPLITTER_HOVER } else { BORDER_STRONG },
        )?;
        hit_map.push(rect, id, WidgetAction::StartSplitter(kind));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn handle_event(
    event: Event,
    state: &mut AppState,
    camera: &mut IsoCamera,
    catalog: &ComponentCatalog,
    layout: &WorkspaceLayout,
    hit_map: &HitMap,
    mods: &mut ModState,
    canvas: &mut sdl2::render::WindowCanvas,
) {
    match event {
        Event::Quit { .. }
        | Event::Window {
            win_event: WindowEvent::Close,
            ..
        } => {
            state.should_quit = true;
        }
        Event::Window {
            win_event: WindowEvent::Maximized,
            ..
        } => {
            state.window_maximized = true;
        }
        Event::Window {
            win_event: WindowEvent::Restored,
            ..
        } => {
            state.window_maximized = false;
        }
        Event::Window {
            win_event: WindowEvent::FocusLost,
            ..
        } => {
            if let Some(btn_id) = state.pressed_momentary_button.take() {
                state.topology.set_component_param(btn_id, "closed", 0.0);
                if state.sim_status == SimStatus::Running || state.transient.last_solution.is_some()
                {
                    run_sim_step(state, catalog, 0.001, 0.0, false);
                }
            }
        }
        Event::MouseMotion { x, y, .. } => {
            state.cursor_pos = (x, y);

            if let Some(ref sb) = state.dragging_library_scroll {
                let travel = (sb.track_h - sb.thumb_h).max(1) as f32;
                let thumb_top = (y - sb.grab_offset_y) - sb.track_y;
                let frac = (thumb_top as f32 / travel).clamp(0.0, 1.0);
                state.library_scroll = (frac * sb.max_scroll as f32).round() as i32;
                return;
            }

            if let Some(mut vs) = state.dragging_value_slider.take() {
                if apply_value_slider_x(
                    vs.target,
                    vs.component_id,
                    vs.track_x,
                    vs.track_w,
                    x,
                    state,
                    catalog,
                ) {
                    vs.changed = true;
                }
                state.dragging_value_slider = Some(vs);
                return;
            }

            if let Some((dx, dy)) = state.floating_dmm.drag_offset {
                state.floating_dmm.x = x - dx;
                state.floating_dmm.y = y - dy;
                state
                    .floating_dmm
                    .clamp_to_bounds(layout.window_w, layout.window_h);
                return;
            }

            if let Some(mut slider) = state.dragging_size_slider.take() {
                if apply_size_slider_x(
                    slider.is_selected,
                    slider.track_x,
                    slider.track_w,
                    x,
                    state,
                    catalog,
                ) {
                    slider.changed = true;
                }
                state.dragging_size_slider = Some(slider);
                return;
            }

            if state.active_widget == Some(WidgetId::UnoTextInput(UnoTextField::SketchSource)) {
                place_uno_cursor_from_mouse(x, y, layout.bottom_panel, state, true);
                return;
            }

            if let Some(sp) = state.dragging_splitter {
                match sp {
                    SplitterKind::Left => {
                        state.left_width = x.clamp(190, 420);
                    }
                    SplitterKind::Right => {
                        state.right_width = (layout.window_w - x).clamp(220, 460);
                    }
                    SplitterKind::Bottom => {
                        state.bottom_height =
                            (layout.window_h - theme::STATUS_BAR_HEIGHT - y).clamp(120, 380);
                    }
                }
            } else if state.panning_canvas {
                let dx = x - state.last_pan_cursor.0;
                let dy = y - state.last_pan_cursor.1;
                camera.pan_x += dx as f32;
                camera.pan_y += dy as f32;
                state.last_pan_cursor = (x, y);
            } else if layout.center_workspace.contains_point((x, y)) {
                refresh_workspace_hover(x, y, layout.center_workspace, camera, state, catalog);

                if !state.movement_locked {
                    if let Some(ref mut drag) = state.move_drag {
                        let dx = state.cursor_grid.x - drag.last_grid.x;
                        let dy = state.cursor_grid.y - drag.last_grid.y;
                        if dx != 0 || dy != 0 {
                            let mut any_moved = false;
                            for &item in &state.selection {
                                match item {
                                    Selectable::Component(cid) => {
                                        if let Some(cur) =
                                            state.topology.component(cid).map(|c| c.origin)
                                        {
                                            any_moved |=
                                                state.topology.move_component(cid, cur.offset(dx, dy));
                                        }
                                    }
                                    Selectable::Breadboard(bb_id) => {
                                        if let Some(cur) =
                                            state.topology.breadboard(bb_id).map(|b| b.origin)
                                        {
                                            any_moved |= state
                                                .topology
                                                .move_breadboard(bb_id, cur.offset(dx, dy));
                                        }
                                    }
                                    Selectable::Wire(_) => {}
                                }
                            }
                            drag.last_grid = state.cursor_grid;
                            if any_moved {
                                drag.moved = true;
                                state.sync_netlist(catalog);
                            }
                        }
                    } else if let Some((start, _)) = state.marquee_drag {
                        state.marquee_drag = Some((start, (x, y)));
                    }
                } else if let Some((start, _)) = state.marquee_drag {
                    state.marquee_drag = Some((start, (x, y)));
                }
            } else {
                state.hovered_terminal = None;
                state.hovered_hole = None;
                state.hovered_wire = None;
            }
        }
        Event::MouseButtonDown {
            mouse_btn,
            x,
            y,
            clicks,
            ..
        } => {
            state.cursor_pos = (x, y);

            if mouse_btn == MouseButton::Right && layout.center_workspace.contains_point((x, y)) {
                state.overlap_menu = None;
                state.pending_overlap_pick = None;
                if state.floating_dmm.picking_probe.take().is_some() {
                    state.push_log(LogLevel::Info, "DMM", "Cancelled probe selection.");
                    return;
                }
                if state.wire_draft.is_some() {
                    state.wire_draft = None;
                    state.push_log(LogLevel::Info, "WIRE", "Wire routing cancelled.");
                    return;
                }
                if state.placement_def_id.is_some() || state.catalog_drag.is_some() {
                    state.placement_def_id = None;
                    state.catalog_drag = None;
                    state.push_log(LogLevel::Info, "PLACE", "Exited placement mode.");
                    return;
                }
            }

            if mouse_btn == MouseButton::Middle
                || (mouse_btn == MouseButton::Right
                    && layout.center_workspace.contains_point((x, y)))
                || (mouse_btn == MouseButton::Left
                    && state.active_tool == ToolMode::Pan
                    && layout.center_workspace.contains_point((x, y))
                    && state.active_menu.is_none()
                    && state.placement_def_id.is_none()
                    && hit_map.hit_test(x, y).is_none())
            {
                state.panning_canvas = true;
                state.last_pan_cursor = (x, y);
                state.search_focused = false;
                state.uno_focused_field = None;
                commit_param_edit(state, catalog);
                state.active_menu = None;
                return;
            }

            if mouse_btn == MouseButton::Left {
                if let Some(target) = hit_map.hit_test(x, y) {
                    if !matches!(target.action, WidgetAction::SelectOverlapComponent(_)) {
                        state.overlap_menu = None;
                        state.pending_overlap_pick = None;
                    }
                    state.active_widget = Some(target.id);
                    match target.action {
                        WidgetAction::StartSplitter(sp) => {
                            state.dragging_splitter = Some(sp);
                            state.search_focused = false;
                            commit_param_edit(state, catalog);
                            state.active_menu = None;
                        }
                        WidgetAction::StartLibraryScrollDrag => {
                            let list_rect = library_list_rect(layout.left_panel);
                            let content_h = library_content_height(
                                catalog,
                                &state.search_query,
                                &state.collapsed_categories,
                            );
                            let max_scroll = library_max_scroll(
                                layout.left_panel,
                                catalog,
                                &state.search_query,
                                &state.collapsed_categories,
                            );
                            if let Some((track_rect, thumb_rect)) = library_scrollbar_geometry(
                                list_rect,
                                content_h,
                                state.library_scroll.clamp(0, max_scroll),
                            ) {
                                let track_y = track_rect.y();
                                let track_h = track_rect.height() as i32;
                                let thumb_h = thumb_rect.height() as i32;
                                let grab_offset_y = if y >= thumb_rect.y()
                                    && y <= thumb_rect.y() + thumb_h
                                {
                                    y - thumb_rect.y()
                                } else {
                                    let travel = (track_h - thumb_h).max(1) as f32;
                                    let frac = ((y - track_y - thumb_h / 2) as f32 / travel)
                                        .clamp(0.0, 1.0);
                                    state.library_scroll =
                                        (frac * max_scroll as f32).round() as i32;
                                    thumb_h / 2
                                };
                                state.dragging_library_scroll = Some(LibraryScrollDragState {
                                    track_y,
                                    track_h,
                                    thumb_h,
                                    grab_offset_y,
                                    max_scroll,
                                });
                            }
                            state.search_focused = false;
                            state.active_menu = None;
                        }
                        WidgetAction::StartValueSliderDrag(slider_target) => {
                            let cid_opt = match slider_target {
                                ValueSliderTarget::PsuVoltage | ValueSliderTarget::PsuCurrent => {
                                    state.topology.bench_supply_id()
                                }
                                ValueSliderTarget::CompParam(_) => {
                                    state.primary_selected_component()
                                }
                            };
                            if let Some(cid) = cid_opt {
                                let track_x = target.rect.x();
                                let track_w = target.rect.width() as i32;
                                let snapshot_before = state.topology.clone();
                                let changed = apply_value_slider_x(
                                    slider_target,
                                    cid,
                                    track_x,
                                    track_w,
                                    x,
                                    state,
                                    catalog,
                                );
                                state.dragging_value_slider = Some(ValueSliderDragState {
                                    target: slider_target,
                                    component_id: cid,
                                    track_x,
                                    track_w,
                                    snapshot_before,
                                    changed,
                                });
                            }
                            state.search_focused = false;
                            state.active_menu = None;
                        }
                        WidgetAction::StartDmmDrag => {
                            state.floating_dmm.drag_offset =
                                Some((x - state.floating_dmm.x, y - state.floating_dmm.y));
                            state.active_menu = None;
                        }
                        WidgetAction::StartCatalogDrag(idx) => {
                            if let Some(def) = catalog.all().get(idx) {
                                state.selected_catalog_id = def.id;
                                state.placement_variant_idx = default_variant_index(def.id);
                                state.placement_size_scale =
                                    resolve_variant(def.id, state.placement_variant_idx, 1.0)
                                        .map_or(1.0, |v| v.size_scale);
                                state.catalog_drag = Some(def.id);
                                state.catalog_drag_origin = (x, y);
                                state.search_focused = false;
                                state.active_menu = None;
                            }
                        }
                        WidgetAction::StartSizeSliderDrag(is_selected) => {
                            let track_x = target.rect.x();
                            let track_w = target.rect.width() as i32;
                            let snapshot_before = if is_selected {
                                Some(state.topology.clone())
                            } else {
                                None
                            };
                            let changed = apply_size_slider_x(
                                is_selected,
                                track_x,
                                track_w,
                                x,
                                state,
                                catalog,
                            );
                            state.dragging_size_slider = Some(SizeSliderDragState {
                                is_selected,
                                track_x,
                                track_w,
                                snapshot_before,
                                changed,
                            });
                            state.search_focused = false;
                            state.active_menu = None;
                        }
                        WidgetAction::UnoFocusField(field) => {
                            state.uno_focused_field = Some(field);
                            state.search_focused = false;
                            commit_param_edit(state, catalog);
                            state.active_menu = None;
                            if field == UnoTextField::SketchSource {
                                place_uno_cursor_from_mouse(
                                    x,
                                    y,
                                    layout.bottom_panel,
                                    state,
                                    mods.shift,
                                );
                            }
                        }
                        _ => {}
                    }
                    return;
                }

                state.search_focused = false;
                state.uno_focused_field = None;
                commit_param_edit(state, catalog);
                state.active_menu = None;
                state.overlap_menu = None;
                state.pending_overlap_pick = None;

                if layout.center_workspace.contains_point((x, y)) {
                    refresh_workspace_hover(x, y, layout.center_workspace, camera, state, catalog);
                    handle_workspace_left_down(
                        x,
                        y,
                        clicks,
                        layout.center_workspace,
                        state,
                        camera,
                        catalog,
                        *mods,
                    );
                }
            }
        }
        Event::MouseButtonUp {
            mouse_btn, x, y, ..
        } => {
            if mouse_btn == MouseButton::Middle || mouse_btn == MouseButton::Right {
                state.panning_canvas = false;
            }
            if mouse_btn == MouseButton::Left {
                state.panning_canvas = false;
                state.dragging_splitter = None;
                state.floating_dmm.drag_offset = None;

                if let Some(btn_id) = state.pressed_momentary_button.take() {
                    state.topology.set_component_param(btn_id, "closed", 0.0);
                    if state.sim_status == SimStatus::Running
                        || state.transient.last_solution.is_some()
                    {
                        run_sim_step(state, catalog, 0.001, 0.0, false);
                    }
                }

                if state.dragging_library_scroll.take().is_some() {
                    state.pending_overlap_pick = None;
                    state.active_widget = None;
                    return;
                }

                if let Some(vs) = state.dragging_value_slider.take() {
                    if vs.changed {
                        let after = state.topology.clone();
                        state
                            .history
                            .record_transition("Adjust parameter slider", vs.snapshot_before, after);
                    }
                    state.pending_overlap_pick = None;
                    state.active_widget = None;
                    return;
                }

                if let Some(slider) = state.dragging_size_slider.take() {
                    if slider.is_selected && slider.changed {
                        if let Some(before) = slider.snapshot_before {
                            let after = state.topology.clone();
                            state
                                .history
                                .record_transition("Resize component", before, after);
                        }
                    }
                    state.pending_overlap_pick = None;
                    state.active_widget = None;
                    return;
                }

                if let Some(def_id) = state.catalog_drag.take() {
                    if layout.center_workspace.contains_point((x, y)) {
                        state.cursor_grid = camera.screen_to_grid(x, y, layout.center_workspace);
                        place_library_item_at(
                            def_id,
                            state.cursor_grid,
                            state.placement_rotation,
                            state,
                            catalog,
                        );
                        state.pending_overlap_pick = None;
                        state.active_widget = None;
                        return;
                    } else if (x - state.catalog_drag_origin.0).abs() < 6
                        && (y - state.catalog_drag_origin.1).abs() < 6
                    {
                        state.placement_def_id = Some(def_id);
                        state.wire_draft = None;
                        if state.active_tool == ToolMode::Wire || state.active_tool == ToolMode::Pan
                        {
                            state.active_tool = ToolMode::Select;
                        }
                        if let Some(def) = catalog.by_id(def_id) {
                            state.push_log(
                                LogLevel::Info,
                                "PLACE",
                                format!(
                                    "Click workspace to place {} (X/R to rotate, Esc to cancel).",
                                    def.name
                                ),
                            );
                        }
                        state.pending_overlap_pick = None;
                        state.active_widget = None;
                        return;
                    }
                }

                let mut moved_any = false;
                if let Some(drag) = state.move_drag.take() {
                    moved_any = drag.moved;
                    if drag.moved {
                        let moved_cids: Vec<ComponentId> = state
                            .selection
                            .iter()
                            .filter_map(|s| match s {
                                Selectable::Component(cid) => {
                                    let old_orig =
                                        drag.snapshot_before.component(*cid).map(|c| c.origin);
                                    let new_orig = state.topology.component(*cid).map(|c| c.origin);
                                    if old_orig != new_orig {
                                        Some(*cid)
                                    } else {
                                        None
                                    }
                                }
                                _ => None,
                            })
                            .collect();
                        let mut block_issue = None;
                        for &cid in &moved_cids {
                            if let Some(comp) = state.topology.component(cid) {
                                if let Err(issue) = state.topology.validate_component_placement_ignoring(
                                    comp.def_id,
                                    comp.origin,
                                    comp.rotation,
                                    comp.variant_index,
                                    comp.size_scale,
                                    &moved_cids,
                                    catalog,
                                ) {
                                    block_issue = Some(issue);
                                    break;
                                }
                            }
                        }
                        if let Some(issue) = block_issue {
                            state.topology = drag.snapshot_before;
                            state.sync_netlist(catalog);
                            state.push_log(LogLevel::Warn, "MOVE", issue.message());
                        } else {
                            let after = state.topology.clone();
                            state
                                .history
                                .record_transition("Move selection", drag.snapshot_before, after);
                        }
                    }
                }
                if let Some((down_pos, candidates)) = state.pending_overlap_pick.take() {
                    if !moved_any
                        && candidates.len() >= 2
                        && (x - down_pos.0).abs() <= 5
                        && (y - down_pos.1).abs() <= 5
                    {
                        state.overlap_menu = Some(OverlapSelectionMenu {
                            screen_pos: (down_pos.0 + 8, down_pos.1 + 8),
                            candidates,
                        });
                    }
                }
                if let Some((a, b)) = state.marquee_drag.take() {
                    let rx = a.0.min(b.0);
                    let ry = a.1.min(b.1);
                    let rw = (a.0 - b.0).abs() as u32;
                    let rh = (a.1 - b.1).abs() as u32;
                    if rw > 6 || rh > 6 {
                        let rect = Rect::new(rx, ry, rw.max(1), rh.max(1));
                        state.selection = collect_marquee_selection(
                            rect,
                            layout.center_workspace,
                            camera,
                            state,
                            catalog,
                        );
                    }
                }

                let pressed_id = state.active_widget.take();
                if let Some(target) = hit_map.hit_test(x, y) {
                    if pressed_id == Some(target.id) {
                        apply_action(target.action, state, camera, catalog, canvas);
                    }
                }
            }
        }
        Event::MouseWheel { y, .. } => {
            let (mx, my) = state.cursor_pos;
            if state.explain_def_id.is_some()
                && explanation_modal_rect(layout.window_w.max(1) as u32, layout.window_h.max(1) as u32)
                    .contains_point((mx, my))
            {
                state.explain_scroll = (state.explain_scroll - y * 28).clamp(0, 1200);
            } else if layout.bottom_panel.contains_point((mx, my))
                && state.bottom_tab == BottomTab::Arduino
            {
                let next = state.uno_sketch_scroll as i32 - y * 2;
                state.uno_sketch_scroll = next.max(0) as usize;
            } else if layout.center_workspace.contains_point((mx, my)) {
                let mut adjusted_pot = false;
                if let Some(pot_id) = state.primary_selected_component() {
                    if let Some((cur_wiper, designator, is_pot)) = state
                        .topology
                        .component(pot_id)
                        .and_then(|c| {
                            catalog.by_id(c.def_id).map(|def| {
                                (
                                    c.param("wiper").unwrap_or(50.0),
                                    c.designator.clone(),
                                    def.electrical.model == ElectricalModelKind::Potentiometer,
                                )
                            })
                        })
                    {
                        if is_pot
                            && hit_test_components_all(
                                mx,
                                my,
                                layout.center_workspace,
                                camera,
                                state,
                                catalog,
                            )
                            .contains(&pot_id)
                        {
                            let next = adjust_pot_wiper_wheel(cur_wiper, y);
                            if (next - cur_wiper).abs() > 1e-6 {
                                state.history.execute(
                                    format!("Adjust {designator} wiper"),
                                    &mut state.topology,
                                    |topo| topo.set_component_param(pot_id, "wiper", next),
                                );
                                state.dirty_project = true;
                                if state.sim_status == SimStatus::Running
                                    || state.transient.last_solution.is_some()
                                {
                                    run_sim_step(state, catalog, 0.001, 0.0, false);
                                }
                            }
                            adjusted_pot = true;
                        }
                    }
                }
                if !adjusted_pot {
                    camera.zoom_at(y, mx, my, layout.center_workspace);
                }
            } else if state.drawer_open && layout.left_panel.contains_point((mx, my)) {
                let max_scroll = library_max_scroll(
                    layout.left_panel,
                    catalog,
                    &state.search_query,
                    &state.collapsed_categories,
                );
                state.library_scroll = (state.library_scroll - y * 36).clamp(0, max_scroll);
            }
        }
        Event::TextInput { text, .. } => {
            if state.search_focused {
                state.search_query.push_str(&text);
                state.library_scroll = 0;
            } else if let Some(ref mut edit) = state.param_edit {
                edit.buffer.push_str(&text);
            } else if let Some(field) = state.uno_focused_field {
                match field {
                    UnoTextField::HexPath => state.uno_hex_path_buf.push_str(&text),
                    UnoTextField::SerialRx => state.uno_serial_rx_buf.push_str(&text),
                    UnoTextField::SketchSource => {
                        if let Some(cid) = state.target_uno_id() {
                            edit_uno_sketch_text(state, cid, |s, cur, anchor, pref| {
                                sketch_editor::insert_text(s, cur, anchor, pref, &text);
                            });
                            ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                        }
                    }
                }
            }
        }
        Event::KeyUp {
            keycode: Some(key), ..
        } => match key {
            Keycode::LCtrl | Keycode::RCtrl => mods.ctrl = false,
            Keycode::LShift | Keycode::RShift => mods.shift = false,
            _ => {}
        },
        Event::KeyDown {
            keycode: Some(key), ..
        } => {
            match key {
                Keycode::LCtrl | Keycode::RCtrl => {
                    mods.ctrl = true;
                    return;
                }
                Keycode::LShift | Keycode::RShift => {
                    mods.shift = true;
                    return;
                }
                _ => {}
            }

            if state.param_edit.is_some() {
                match key {
                    Keycode::Backspace => {
                        if let Some(ref mut edit) = state.param_edit {
                            edit.buffer.pop();
                        }
                    }
                    Keycode::Return | Keycode::KpEnter => commit_param_edit(state, catalog),
                    Keycode::Escape => state.param_edit = None,
                    _ => {}
                }
                return;
            }

            if state.search_focused {
                match key {
                    Keycode::Backspace => {
                        state.search_query.pop();
                        state.library_scroll = 0;
                    }
                    Keycode::Escape | Keycode::Return => {
                        state.search_focused = false;
                    }
                    _ => {}
                }
                return;
            }

            if let Some(field) = state.uno_focused_field {
                if field == UnoTextField::SketchSource {
                    let (_, _, _, _, max_ed_lines) = uno_editor_layout(layout.bottom_panel);
                    if mods.ctrl {
                        match key {
                            Keycode::A => {
                                if let Some(cid) = state.target_uno_id() {
                                    let src = current_uno_sketch_str(state, cid);
                                    sketch_editor::select_all(
                                        &src,
                                        &mut state.uno_sketch_cursor,
                                        &mut state.uno_sketch_sel_anchor,
                                        &mut state.uno_sketch_preferred_col,
                                    );
                                }
                            }
                            Keycode::C => {
                                if let Some(cid) = state.target_uno_id() {
                                    let src = current_uno_sketch_str(state, cid);
                                    if let Some(sel) = sketch_editor::selected_text(
                                        &src,
                                        state.uno_sketch_cursor,
                                        state.uno_sketch_sel_anchor,
                                    ) {
                                        let _ = canvas
                                            .window()
                                            .subsystem()
                                            .clipboard()
                                            .set_clipboard_text(&sel);
                                    }
                                }
                            }
                            Keycode::X => {
                                if let Some(cid) = state.target_uno_id() {
                                    let mut cut_buf = None;
                                    edit_uno_sketch_text(state, cid, |s, cur, anchor, pref| {
                                        cut_buf = sketch_editor::cut_selection(s, cur, anchor, pref);
                                    });
                                    if let Some(txt) = cut_buf {
                                        let _ = canvas
                                            .window()
                                            .subsystem()
                                            .clipboard()
                                            .set_clipboard_text(&txt);
                                        ensure_uno_editor_cursor_visible(
                                            state,
                                            layout.bottom_panel,
                                        );
                                    }
                                }
                            }
                            Keycode::V => {
                                if let (Some(cid), Ok(clip)) = (
                                    state.target_uno_id(),
                                    canvas.window().subsystem().clipboard().clipboard_text(),
                                ) {
                                    if !clip.is_empty() {
                                        edit_uno_sketch_text(state, cid, |s, cur, anchor, pref| {
                                            sketch_editor::insert_text(
                                                s,
                                                cur,
                                                anchor,
                                                pref,
                                                &clip,
                                            );
                                        });
                                        ensure_uno_editor_cursor_visible(
                                            state,
                                            layout.bottom_panel,
                                        );
                                    }
                                }
                            }
                            Keycode::S => save_project(state),
                            Keycode::Return | Keycode::KpEnter => apply_action(
                                WidgetAction::UnoCompileSketch,
                                state,
                                camera,
                                catalog,
                                canvas,
                            ),
                            _ => {}
                        }
                        return;
                    }

                    match key {
                        Keycode::Left => {
                            if let Some(cid) = state.target_uno_id() {
                                let src = current_uno_sketch_str(state, cid);
                                sketch_editor::move_left(
                                    &src,
                                    &mut state.uno_sketch_cursor,
                                    &mut state.uno_sketch_sel_anchor,
                                    &mut state.uno_sketch_preferred_col,
                                    mods.shift,
                                );
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::Right => {
                            if let Some(cid) = state.target_uno_id() {
                                let src = current_uno_sketch_str(state, cid);
                                sketch_editor::move_right(
                                    &src,
                                    &mut state.uno_sketch_cursor,
                                    &mut state.uno_sketch_sel_anchor,
                                    &mut state.uno_sketch_preferred_col,
                                    mods.shift,
                                );
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::Up => {
                            if let Some(cid) = state.target_uno_id() {
                                let src = current_uno_sketch_str(state, cid);
                                sketch_editor::move_up(
                                    &src,
                                    &mut state.uno_sketch_cursor,
                                    &mut state.uno_sketch_sel_anchor,
                                    &mut state.uno_sketch_preferred_col,
                                    mods.shift,
                                );
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::Down => {
                            if let Some(cid) = state.target_uno_id() {
                                let src = current_uno_sketch_str(state, cid);
                                sketch_editor::move_down(
                                    &src,
                                    &mut state.uno_sketch_cursor,
                                    &mut state.uno_sketch_sel_anchor,
                                    &mut state.uno_sketch_preferred_col,
                                    mods.shift,
                                );
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::Home => {
                            if let Some(cid) = state.target_uno_id() {
                                let src = current_uno_sketch_str(state, cid);
                                sketch_editor::move_home(
                                    &src,
                                    &mut state.uno_sketch_cursor,
                                    &mut state.uno_sketch_sel_anchor,
                                    &mut state.uno_sketch_preferred_col,
                                    mods.shift,
                                );
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::End => {
                            if let Some(cid) = state.target_uno_id() {
                                let src = current_uno_sketch_str(state, cid);
                                sketch_editor::move_end(
                                    &src,
                                    &mut state.uno_sketch_cursor,
                                    &mut state.uno_sketch_sel_anchor,
                                    &mut state.uno_sketch_preferred_col,
                                    mods.shift,
                                );
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::PageUp => {
                            if let Some(cid) = state.target_uno_id() {
                                let src = current_uno_sketch_str(state, cid);
                                sketch_editor::move_page(
                                    &src,
                                    &mut state.uno_sketch_cursor,
                                    &mut state.uno_sketch_sel_anchor,
                                    &mut state.uno_sketch_preferred_col,
                                    max_ed_lines,
                                    false,
                                    mods.shift,
                                );
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::PageDown => {
                            if let Some(cid) = state.target_uno_id() {
                                let src = current_uno_sketch_str(state, cid);
                                sketch_editor::move_page(
                                    &src,
                                    &mut state.uno_sketch_cursor,
                                    &mut state.uno_sketch_sel_anchor,
                                    &mut state.uno_sketch_preferred_col,
                                    max_ed_lines,
                                    true,
                                    mods.shift,
                                );
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::Backspace => {
                            if let Some(cid) = state.target_uno_id() {
                                edit_uno_sketch_text(state, cid, |s, cur, anchor, pref| {
                                    sketch_editor::backspace(s, cur, anchor, pref);
                                });
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::Delete => {
                            if let Some(cid) = state.target_uno_id() {
                                edit_uno_sketch_text(state, cid, |s, cur, anchor, pref| {
                                    sketch_editor::delete_forward(s, cur, anchor, pref);
                                });
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::Return | Keycode::KpEnter => {
                            if let Some(cid) = state.target_uno_id() {
                                edit_uno_sketch_text(state, cid, |s, cur, anchor, pref| {
                                    sketch_editor::insert_newline_auto_indent(s, cur, anchor, pref);
                                });
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::Tab => {
                            if let Some(cid) = state.target_uno_id() {
                                edit_uno_sketch_text(state, cid, |s, cur, anchor, pref| {
                                    sketch_editor::insert_text(s, cur, anchor, pref, "  ");
                                });
                                ensure_uno_editor_cursor_visible(state, layout.bottom_panel);
                            }
                        }
                        Keycode::Escape => {
                            state.uno_focused_field = None;
                            state.uno_sketch_sel_anchor = None;
                        }
                        _ => {}
                    }
                    return;
                }

                match key {
                    Keycode::Backspace => match field {
                        UnoTextField::HexPath => {
                            state.uno_hex_path_buf.pop();
                        }
                        UnoTextField::SerialRx => {
                            state.uno_serial_rx_buf.pop();
                        }
                        UnoTextField::SketchSource => {}
                    },
                    Keycode::Return | Keycode::KpEnter => match field {
                        UnoTextField::HexPath => apply_action(
                            WidgetAction::UnoLoadFirmwareFile,
                            state,
                            camera,
                            catalog,
                            canvas,
                        ),
                        UnoTextField::SerialRx => apply_action(
                            WidgetAction::UnoSendSerial,
                            state,
                            camera,
                            catalog,
                            canvas,
                        ),
                        UnoTextField::SketchSource => {}
                    },
                    Keycode::Escape => {
                        state.uno_focused_field = None;
                    }
                    _ => {}
                }
                return;
            }

            if mods.ctrl {
                match key {
                    Keycode::Z => {
                        if mods.shift {
                            perform_redo(state, catalog);
                        } else {
                            perform_undo(state, catalog);
                        }
                    }
                    Keycode::Y => perform_redo(state, catalog),
                    Keycode::C => copy_selection(state, catalog),
                    Keycode::V => paste_clipboard(state, catalog),
                    Keycode::D => {
                        apply_action(WidgetAction::DuplicateSelected, state, camera, catalog, canvas);
                    }
                    Keycode::S => save_project(state),
                    Keycode::O => load_project(state, catalog),
                    Keycode::N => new_circuit(state, catalog),
                    _ => {}
                }
                return;
            }

            match key {
                Keycode::V => {
                    state.placement_def_id = None;
                    apply_action(
                        WidgetAction::SelectTool(ToolMode::Select),
                        state,
                        camera,
                        catalog,
                        canvas,
                    );
                }
                Keycode::H => {
                    state.placement_def_id = None;
                    apply_action(
                        WidgetAction::SelectTool(ToolMode::Pan),
                        state,
                        camera,
                        catalog,
                        canvas,
                    );
                }
                Keycode::W => {
                    state.placement_def_id = None;
                    apply_action(
                        WidgetAction::SelectTool(ToolMode::Wire),
                        state,
                        camera,
                        catalog,
                        canvas,
                    );
                }
                Keycode::P => {
                    state.placement_def_id = None;
                    apply_action(
                        WidgetAction::SelectTool(ToolMode::Probe),
                        state,
                        camera,
                        catalog,
                        canvas,
                    );
                }
                Keycode::X | Keycode::R => {
                    let act = if mods.shift {
                        WidgetAction::RotateCcw
                    } else {
                        WidgetAction::RotateCw
                    };
                    apply_action(act, state, camera, catalog, canvas);
                }
                Keycode::L => {
                    apply_action(WidgetAction::ToggleMovementLock, state, camera, catalog, canvas);
                }
                Keycode::S => {
                    apply_action(WidgetAction::ToggleStressView, state, camera, catalog, canvas);
                }
                Keycode::M => {
                    apply_action(
                        WidgetAction::ToggleFloatingMultimeter,
                        state,
                        camera,
                        catalog,
                        canvas,
                    );
                }
                Keycode::Tab => {
                    apply_action(WidgetAction::ToggleDrawer, state, camera, catalog, canvas);
                }
                Keycode::G => {
                    apply_action(WidgetAction::ToggleGrid, state, camera, catalog, canvas);
                }
                Keycode::Space => {
                    apply_action(WidgetAction::ToggleSimRun, state, camera, catalog, canvas);
                }
                Keycode::Delete | Keycode::Backspace => {
                    apply_action(WidgetAction::DeleteSelected, state, camera, catalog, canvas);
                }
                Keycode::Left | Keycode::Right => {
                    if let Some(pot_id) = state.primary_selected_component() {
                        if let Some((cur_wiper, designator, is_pot)) = state
                            .topology
                            .component(pot_id)
                            .and_then(|c| {
                                catalog.by_id(c.def_id).map(|def| {
                                    (
                                        c.param("wiper").unwrap_or(50.0),
                                        c.designator.clone(),
                                        def.electrical.model == ElectricalModelKind::Potentiometer,
                                    )
                                })
                            })
                        {
                            if is_pot {
                                let dir = if key == Keycode::Right { 1.0 } else { -1.0 };
                                let next = adjust_pot_wiper_key(cur_wiper, dir, mods.shift);
                                if (next - cur_wiper).abs() > 1e-6 {
                                    state.history.execute(
                                        format!("Adjust {designator} wiper"),
                                        &mut state.topology,
                                        |topo| topo.set_component_param(pot_id, "wiper", next),
                                    );
                                    state.dirty_project = true;
                                    if state.sim_status == SimStatus::Running
                                        || state.transient.last_solution.is_some()
                                    {
                                        run_sim_step(state, catalog, 0.001, 0.0, false);
                                    }
                                }
                            }
                        }
                    }
                }
                Keycode::Escape => {
                    state.pending_overlap_pick = None;
                    if state.overlap_menu.take().is_some() {
                    } else if state.explain_def_id.take().is_some() {
                        state.explain_scroll = 0;
                    } else if state.floating_dmm.picking_probe.take().is_some() {
                        state.push_log(LogLevel::Info, "DMM", "Cancelled probe attachment.");
                    } else if state.wire_draft.take().is_some() {
                        state.push_log(LogLevel::Info, "WIRE", "Cancelled wire routing.");
                    } else if state.placement_def_id.take().is_some() {
                        state.push_log(LogLevel::Info, "PLACE", "Cancelled placement.");
                    } else if state.active_menu.is_some() {
                        state.active_menu = None;
                    } else {
                        state.selection.clear();
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}

fn place_library_item_at(
    def_id: &'static str,
    pos: GridPos,
    rot: pixelcircuit::core::coord::Rotation,
    state: &mut AppState,
    catalog: &ComponentCatalog,
) {
    if let Some(kind) = breadboard_kind_for_def(def_id) {
        let mut placed_id = None;
        state
            .history
            .execute(format!("Place {}", kind.label()), &mut state.topology, |topo| {
                placed_id = Some(topo.add_breadboard(kind, pos, rot));
                true
            });
        if let Some(id) = placed_id {
            state.selection = vec![Selectable::Breadboard(id)];
            state.push_log(
                LogLevel::Success,
                "PLACE",
                format!("Placed {} at ({}, {}).", kind.label(), pos.x, pos.y),
            );
        }
    } else if let Some(def) = catalog.by_id(def_id) {
        let place_scale = state.placement_size_scale;
        let place_variant =
            resolve_variant_index(def_id, state.placement_variant_idx, place_scale);
        let snapped_pos = state.topology.snap_placement_origin(
            def_id,
            pos,
            rot,
            place_variant,
            place_scale,
            catalog,
        );
        if let Err(issue) = state.topology.validate_component_placement(
            def_id,
            snapped_pos,
            rot,
            place_variant,
            place_scale,
            None,
            catalog,
        ) {
            state.push_log(LogLevel::Warn, "PLACE", issue.message());
            return;
        }
        let mut placed_id = None;
        state
            .history
            .execute(format!("Place {}", def.name), &mut state.topology, |topo| {
                placed_id =
                    topo.add_component_scaled(def_id, snapped_pos, rot, place_scale, catalog);
                if let (Some(id), Some(vi)) = (placed_id, place_variant) {
                    if !variants_for_def(def_id).is_empty() {
                        topo.set_component_variant(id, vi, catalog);
                    }
                }
                placed_id.is_some()
            });
        if let Some(id) = placed_id {
            state.selection = vec![Selectable::Component(id)];
            state.sync_netlist(catalog);
            let inserted_cnt = state
                .netlist
                .inserted_into
                .keys()
                .filter(|t| t.component == id)
                .count();
            if inserted_cnt > 0 {
                state.push_log(
                    LogLevel::Success,
                    "PLACE",
                    format!(
                        "Placed {} (snapped {} lead(s) into breadboard).",
                        def.name, inserted_cnt
                    ),
                );
            } else {
                state.push_log(
                    LogLevel::Info,
                    "PLACE",
                    format!(
                        "Placed {} at ({}, {}).",
                        def.name, snapped_pos.x, snapped_pos.y
                    ),
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_workspace_left_down(
    x: i32,
    y: i32,
    clicks: u8,
    viewport: Rect,
    state: &mut AppState,
    camera: &IsoCamera,
    catalog: &ComponentCatalog,
    mods: ModState,
) {
    // 0. Floating Multimeter probe picking mode
    if let Some(pol) = state.floating_dmm.picking_probe {
        let clicked_ep = state
            .hovered_terminal
            .map(Endpoint::Terminal)
            .or_else(|| state.hovered_hole.map(Endpoint::BreadboardHole));
        if let Some(ep) = clicked_ep {
            match pol {
                ProbePolarity::Red => state.floating_dmm.red_probe = Some(ep),
                ProbePolarity::Black => state.floating_dmm.black_probe = Some(ep),
            }
            state.floating_dmm.picking_probe = None;
            state.floating_dmm.last_ohm_result = None;
            state.transient.clear_dmm_ac_samples();
            if state.floating_dmm.mode == MultimeterMode::Resistance {
                refresh_floating_dmm_ohm(state, catalog);
            } else if state.sim_status == SimStatus::Running || state.transient.last_solution.is_some()
            {
                run_sim_step(state, catalog, 0.001, 0.0, false);
            }
            let lbl = crate::ui::multimeter_window::endpoint_short_label(Some(ep), state, catalog);
            state.push_log(
                LogLevel::Success,
                "DMM",
                format!(
                    "Attached {} probe to {}.",
                    if pol == ProbePolarity::Red { "RED (+)" } else { "BLACK (COM)" },
                    lbl
                ),
            );
        }
        return;
    }

    // 1. Placement Mode: place breadboard or component at cursor_grid
    if let Some(def_id) = state.placement_def_id {
        let pos = state.cursor_grid;
        let rot = state.placement_rotation;
        place_library_item_at(def_id, pos, rot, state, catalog);
        return;
    }

    // 2. Wire Tool: start, add bend waypoints, or finish on terminal/hole/wire
    if state.active_tool == ToolMode::Wire {
        let clicked_ep = state
            .hovered_terminal
            .map(Endpoint::Terminal)
            .or_else(|| state.hovered_hole.map(Endpoint::BreadboardHole));

        if state.wire_draft.is_none() {
            if let Some(ep) = clicked_ep {
                state.wire_draft = Some(WireDraft {
                    start: ep,
                    waypoints: Vec::new(),
                    color: state.active_wire_color,
                });
            } else if let Some(wid) = state.hovered_wire {
                let jpos = state.cursor_grid;
                let mut new_junc = None;
                state
                    .history
                    .execute("Split wire for branch", &mut state.topology, |topo| {
                        new_junc = topo.split_wire_at_junction(wid, jpos);
                        new_junc.is_some()
                    });
                if let Some(jid) = new_junc {
                    state.wire_draft = Some(WireDraft {
                        start: Endpoint::Junction(jid),
                        waypoints: Vec::new(),
                        color: state.active_wire_color,
                    });
                }
            }
        } else if let Some(mut draft) = state.wire_draft.take() {
            if let Some(end_ep) = clicked_ep {
                if end_ep != draft.start {
                    let color = draft.color;
                    let start = draft.start;
                    let wps = draft.waypoints;
                    let mut created = None;
                    state.history.execute("Add wire", &mut state.topology, |topo| {
                        created = topo.add_wire_colored(start, end_ep, wps, color);
                        created.is_some()
                    });
                    if let Some(wid) = created {
                        state.selection = vec![Selectable::Wire(wid)];
                        state.sync_netlist(catalog);
                        state.push_log(
                            LogLevel::Success,
                            "WIRE",
                            format!("Connected wire W{}.", wid.0),
                        );
                    }
                }
            } else if let Some(target_wire) = state.hovered_wire {
                let jpos = state.cursor_grid;
                let color = draft.color;
                let start = draft.start;
                let wps = draft.waypoints;
                let mut created = None;
                state
                    .history
                    .execute("Connect wire branch", &mut state.topology, |topo| {
                        created = topo.connect_to_wire_colored(start, target_wire, jpos, wps, color);
                        created.is_some()
                    });
                if let Some((_, wid)) = created {
                    state.selection = vec![Selectable::Wire(wid)];
                    state.sync_netlist(catalog);
                    state.push_log(
                        LogLevel::Success,
                        "WIRE",
                        format!("Branched wire W{} at ({}, {}).", wid.0, jpos.x, jpos.y),
                    );
                }
            } else {
                if draft.waypoints.last().copied() != Some(state.cursor_grid) {
                    draft.waypoints.push(state.cursor_grid);
                }
                state.wire_draft = Some(draft);
            }
        }
        return;
    }

    // 3. Probe Tool: inspect breadboard hole, component, or quick-attach floating multimeter probe
    if state.active_tool == ToolMode::Probe {
        if state.floating_dmm.open {
            if let Some(ep) = state
                .hovered_terminal
                .map(Endpoint::Terminal)
                .or_else(|| state.hovered_hole.map(Endpoint::BreadboardHole))
            {
                if mods.shift {
                    state.floating_dmm.black_probe = Some(ep);
                } else {
                    state.floating_dmm.red_probe = Some(ep);
                }
                state.floating_dmm.last_ohm_result = None;
                state.transient.clear_dmm_ac_samples();
                if state.floating_dmm.mode == MultimeterMode::Resistance {
                    refresh_floating_dmm_ohm(state, catalog);
                }
            }
        }
        if let Some(href) = state.hovered_hole {
            state.inspected_hole = Some(href);
            state.selection = vec![Selectable::Breadboard(href.board)];
            if let Some(bb) = state.topology.breadboard(href.board) {
                let h_lbl = bb.hole(href.hole).map_or("?", |h| h.label.as_str());
                let net_v = state.netlist.net_of_hole(href).and_then(|nid| {
                    state
                        .transient
                        .last_solution
                        .as_ref()
                        .map(|s| (nid, s.net_voltage(nid)))
                });
                let msg = match net_v {
                    Some((nid, v)) => {
                        format!("{}:{} -> Net #{} = {:.3} V", bb.designator, h_lbl, nid.0, v)
                    }
                    None => format!(
                        "{}:{} ({} connected strip holes)",
                        bb.designator,
                        h_lbl,
                        bb.connected_holes(href.hole).len()
                    ),
                };
                state.push_log(LogLevel::Info, "PROBE", msg);
            }
            return;
        }
        if let Some(cid) = hit_test_component(x, y, viewport, camera, state, catalog) {
            state.selection = vec![Selectable::Component(cid)];
            return;
        }
    }

    // 4. Select / Move / Live momentary press / Double-click switch toggle / Overlap popup
    let hits = hit_test_components_all(x, y, viewport, camera, state, catalog);
    if let Some(&top_cid) = hits.first() {
        let cid = if hits.len() >= 2
            && state
                .primary_selected_component()
                .is_some_and(|sel| hits.contains(&sel))
        {
            state.primary_selected_component().unwrap_or(top_cid)
        } else {
            top_cid
        };
        if clicks >= 2 && toggle_component_switch(cid, state, catalog) {
            state.pending_overlap_pick = None;
            return;
        }
        let is_momentary_push = state.sim_status == SimStatus::Running
            && !mods.ctrl
            && hits.len() == 1
            && state.topology.component(cid).is_some_and(|comp| {
                catalog.by_id(comp.def_id).is_some_and(|d| {
                    matches!(d.electrical.model, ElectricalModelKind::Switch { momentary: true })
                })
            });
        if is_momentary_push {
            state.topology.set_component_param(cid, "closed", 1.0);
            state.pressed_momentary_button = Some(cid);
            run_sim_step(state, catalog, 0.001, 0.0, false);
        }
        toggle_or_set_selection(state, Selectable::Component(cid), mods.ctrl);
        if hits.len() >= 2 && !mods.ctrl {
            state.pending_overlap_pick = Some(((x, y), hits));
        }
        if !state.movement_locked {
            state.move_drag = Some(MoveDragState {
                last_grid: state.cursor_grid,
                snapshot_before: state.topology.clone(),
                moved: false,
            });
        }
        return;
    }

    if let Some(wid) = state.hovered_wire {
        toggle_or_set_selection(state, Selectable::Wire(wid), mods.ctrl);
        return;
    }

    if let Some(href) = state.hovered_hole {
        state.inspected_hole = Some(href);
        toggle_or_set_selection(state, Selectable::Breadboard(href.board), mods.ctrl);
        if !state.movement_locked {
            state.move_drag = Some(MoveDragState {
                last_grid: state.cursor_grid,
                snapshot_before: state.topology.clone(),
                moved: false,
            });
        }
        return;
    }

    if let Some(bb_id) = hit_test_breadboard(x, y, viewport, camera, state) {
        toggle_or_set_selection(state, Selectable::Breadboard(bb_id), mods.ctrl);
        if !state.movement_locked {
            state.move_drag = Some(MoveDragState {
                last_grid: state.cursor_grid,
                snapshot_before: state.topology.clone(),
                moved: false,
            });
        }
        return;
    }

    if !mods.ctrl {
        state.selection.clear();
        state.inspected_hole = None;
    }
    state.marquee_drag = Some(((x, y), (x, y)));
}

fn toggle_or_set_selection(state: &mut AppState, item: Selectable, ctrl: bool) {
    if ctrl {
        if let Some(pos) = state.selection.iter().position(|s| *s == item) {
            state.selection.remove(pos);
        } else {
            state.selection.push(item);
        }
    } else if !state.is_selected(item) {
        state.selection = vec![item];
    }
}

fn toggle_component_switch(
    cid: ComponentId,
    state: &mut AppState,
    catalog: &ComponentCatalog,
) -> bool {
    let Some(comp) = state.topology.component(cid) else {
        return false;
    };
    let Some(def) = catalog.by_id(comp.def_id) else {
        return false;
    };
    let key = match def.electrical.model {
        ElectricalModelKind::Switch { .. } => "closed",
        ElectricalModelKind::SpdtSwitch => "position",
        ElectricalModelKind::BenchPowerSupply => "enabled",
        _ => return false,
    };
    let cur = comp.param(key).unwrap_or(0.0);
    let next = if cur >= 0.5 { 0.0 } else { 1.0 };
    let designator = comp.designator.clone();
    state
        .history
        .execute(format!("Toggle {designator}"), &mut state.topology, |topo| {
            topo.set_component_param(cid, key, next)
        });
    state.push_log(
        LogLevel::Info,
        "SW",
        format!(
            "{} -> {}",
            designator,
            if next >= 0.5 { "CLOSED/ON" } else { "OPEN/OFF" }
        ),
    );
    if state.sim_status == SimStatus::Running || state.transient.last_solution.is_some() {
        run_sim_step(state, catalog, 0.001, 0.0, false);
    }
    true
}

fn commit_param_edit(state: &mut AppState, catalog: &ComponentCatalog) {
    let Some(edit) = state.param_edit.take() else {
        return;
    };
    let Some(comp) = state.topology.component(edit.component_id) else {
        return;
    };
    let Some(def) = catalog.by_id(comp.def_id) else {
        return;
    };
    let Some(spec) = def.electrical.params.get(edit.param_idx) else {
        return;
    };
    match parse_engineering(&edit.buffer, spec.unit) {
        Some(raw_val) => match validate_param_value(spec, raw_val) {
            Ok(valid_val) => {
                let cid = edit.component_id;
                let key = spec.key;
                let designator = comp.designator.clone();
                state
                    .history
                    .execute(format!("Edit {designator}.{key}"), &mut state.topology, |topo| {
                        topo.set_component_param(cid, key, valid_val)
                    });
                state.push_log(
                    LogLevel::Info,
                    "PROP",
                    format!(
                        "{}.{} = {}",
                        designator,
                        spec.label,
                        format_engineering(valid_val, spec.unit)
                    ),
                );
                if state.sim_status == SimStatus::Running
                    || state.transient.last_solution.is_some()
                {
                    run_sim_step(state, catalog, 0.001, 0.0, false);
                }
            }
            Err(err_msg) => {
                state.push_log(LogLevel::Warn, "PROP", err_msg);
            }
        },
        None => {
            state.push_log(
                LogLevel::Warn,
                "PROP",
                format!("Invalid value '{}'.", edit.buffer),
            );
        }
    }
}

fn perform_undo(state: &mut AppState, catalog: &ComponentCatalog) {
    if let Some(label) = state.history.undo(&mut state.topology) {
        state.topology.ensure_bench_supply(catalog);
        state.prune_stale_selection();
        state.param_edit = None;
        state.wire_draft = None;
        state.sync_netlist(catalog);
        state.push_log(LogLevel::Info, "UNDO", format!("Undid: {label}"));
    }
}

fn perform_redo(state: &mut AppState, catalog: &ComponentCatalog) {
    if let Some(label) = state.history.redo(&mut state.topology) {
        state.topology.ensure_bench_supply(catalog);
        state.prune_stale_selection();
        state.param_edit = None;
        state.wire_draft = None;
        state.sync_netlist(catalog);
        state.push_log(LogLevel::Info, "REDO", format!("Redid: {label}"));
    }
}

fn copy_selection(state: &mut AppState, _catalog: &ComponentCatalog) {
    state.clipboard.clear();
    for item in &state.selection {
        if let Selectable::Component(cid) = item {
            if let Some(comp) = state.topology.component(*cid) {
                if comp.def_id != "bench_power_supply" {
                    state.clipboard.push(comp.clone());
                }
            }
        }
    }
    if !state.clipboard.is_empty() {
        state.push_log(
            LogLevel::Info,
            "CLIP",
            format!("Copied {} component(s).", state.clipboard.len()),
        );
    }
}

fn paste_clipboard(state: &mut AppState, catalog: &ComponentCatalog) {
    if state.clipboard.is_empty() {
        return;
    }
    let items = state.clipboard.clone();
    let mut new_sel = Vec::new();
    state
        .history
        .execute("Paste components", &mut state.topology, |topo| {
            for src in &items {
                if let Some(new_id) = topo.add_component_scaled(
                    src.def_id,
                    src.origin.offset(2, 2),
                    src.rotation,
                    src.size_scale,
                    catalog,
                ) {
                    if let Some(dst) = topo.component_mut(new_id) {
                        dst.params = src.params.clone();
                    }
                    new_sel.push(Selectable::Component(new_id));
                }
            }
            !new_sel.is_empty()
        });
    if !new_sel.is_empty() {
        state.selection = new_sel;
        state.sync_netlist(catalog);
    }
}

fn save_project(state: &mut AppState) {
    match save_project_to_file(Path::new(&state.project_path), &state.topology) {
        Ok(()) => {
            state.dirty_project = false;
            state.push_log(
                LogLevel::Success,
                "FILE",
                format!("Saved circuit to '{}'.", state.project_path),
            );
        }
        Err(err) => {
            state.push_log(LogLevel::Warn, "FILE", format!("Save failed: {err}"));
        }
    }
}

fn load_project(state: &mut AppState, catalog: &ComponentCatalog) {
    match load_project_from_file(Path::new(&state.project_path), catalog) {
        Ok(mut loaded) => {
            loaded.ensure_bench_supply(catalog);
            state.topology = loaded;
            state.history.clear();
            state.transient.clear_all_mcus();
            state.transient.reset();
            state.uno_focused_field = None;
            state.uno_sketch_cursor = 0;
            state.uno_sketch_sel_anchor = None;
            state.uno_sketch_preferred_col = None;
            state.uno_sketch_scroll = 0;
            state.uno_source_dirty = false;
            state.selection.clear();
            state.wire_draft = None;
            state.placement_def_id = None;
            state.param_edit = None;
            state.floating_dmm.red_probe = None;
            state.floating_dmm.black_probe = None;
            state.floating_dmm.picking_probe = None;
            state.floating_dmm.last_ohm_result = None;
            state.last_sim_error = None;
            state.sim_status = SimStatus::Ready;
            state.sync_netlist(catalog);
            state.dirty_project = false;
            state.push_log(
                LogLevel::Success,
                "FILE",
                format!(
                    "Loaded '{}' ({} comps, {} boards, {} wires).",
                    state.project_path,
                    state.topology.components().len(),
                    state.topology.breadboards().len(),
                    state.topology.wires().len()
                ),
            );
        }
        Err(err) => {
            state.push_log(LogLevel::Warn, "FILE", format!("Load failed: {err}"));
        }
    }
}

fn new_circuit(state: &mut AppState, catalog: &ComponentCatalog) {
    let mut topo = TopologyStore::new();
    topo.ensure_bench_supply(catalog);
    state.topology = topo;
    state.history.clear();
    state.transient.clear_all_mcus();
    state.transient.reset();
    state.uno_focused_field = None;
    state.uno_sketch_cursor = 0;
    state.uno_sketch_sel_anchor = None;
    state.uno_sketch_preferred_col = None;
    state.uno_sketch_scroll = 0;
    state.uno_source_dirty = false;
    state.selection.clear();
    state.wire_draft = None;
    state.placement_def_id = None;
    state.param_edit = None;
    state.inspected_hole = None;
    state.floating_dmm.red_probe = None;
    state.floating_dmm.black_probe = None;
    state.floating_dmm.picking_probe = None;
    state.floating_dmm.last_ohm_result = None;
    state.last_sim_error = None;
    state.sim_status = SimStatus::Ready;
    state.sync_netlist(catalog);
    state.dirty_project = false;
    state.push_log(
        LogLevel::Info,
        "FILE",
        "Started new workspace with built-in Bench Power Supply.",
    );
}

#[allow(clippy::too_many_arguments)]
fn apply_action(
    action: WidgetAction,
    state: &mut AppState,
    camera: &mut IsoCamera,
    catalog: &ComponentCatalog,
    canvas: &mut sdl2::render::WindowCanvas,
) {
    if !matches!(action, WidgetAction::FocusSearch | WidgetAction::ClearSearch) {
        state.search_focused = false;
    }
    if !matches!(
        action,
        WidgetAction::UnoFocusField(_)
            | WidgetAction::UnoLoadFirmwareFile
            | WidgetAction::UnoSendSerial
            | WidgetAction::UnoCompileSketch
    ) {
        state.uno_focused_field = None;
    }

    match action {
        WidgetAction::StartLibraryScrollDrag
        | WidgetAction::StartValueSliderDrag(_)
        | WidgetAction::StartDmmDrag
        | WidgetAction::StartCatalogDrag(_)
        | WidgetAction::StartSizeSliderDrag(_)
        | WidgetAction::StartSplitter(_) => {}
        WidgetAction::ToggleMenu(menu) => {
            state.active_menu = if state.active_menu == Some(menu) {
                None
            } else {
                Some(menu)
            };
        }
        WidgetAction::TriggerMenuItem(menu, idx) => {
            state.active_menu = None;
            match (menu, idx) {
                (TopMenu::File, 0) => new_circuit(state, catalog),
                (TopMenu::File, 1) => load_project(state, catalog),
                (TopMenu::File, 2) => save_project(state),
                (TopMenu::File, 3) => state.should_quit = true,
                (TopMenu::Edit, 0) => perform_undo(state, catalog),
                (TopMenu::Edit, 1) => perform_redo(state, catalog),
                (TopMenu::Edit, 2) => {
                    apply_action(WidgetAction::DuplicateSelected, state, camera, catalog, canvas);
                }
                (TopMenu::Edit, 3) => {
                    apply_action(WidgetAction::RotateCw, state, camera, catalog, canvas);
                }
                (TopMenu::Edit, 4) => {
                    apply_action(WidgetAction::DeleteSelected, state, camera, catalog, canvas);
                }
                (TopMenu::Edit, 5) => {
                    apply_action(WidgetAction::ToggleMovementLock, state, camera, catalog, canvas);
                }
                (TopMenu::Edit, 6) => state.console_logs.clear(),
                (TopMenu::View, 0) => {
                    apply_action(WidgetAction::ToggleDrawer, state, camera, catalog, canvas);
                }
                (TopMenu::View, 1) => {
                    apply_action(
                        WidgetAction::ToggleFloatingMultimeter,
                        state,
                        camera,
                        catalog,
                        canvas,
                    );
                }
                (TopMenu::View, 2) => {
                    apply_action(WidgetAction::ToggleStressView, state, camera, catalog, canvas);
                }
                (TopMenu::View, 3) => state.show_grid = !state.show_grid,
                (TopMenu::View, 4) => {
                    camera.reset();
                    state.push_log(LogLevel::Info, "VIEW", "Camera reset to origin.");
                }
                (TopMenu::View, 5) => {
                    state.drawer_open = true;
                    state.left_width = 268;
                    state.right_width = 304;
                    state.bottom_height = 184;
                    state.push_log(LogLevel::Info, "VIEW", "Restored default panel dimensions.");
                }
                (TopMenu::Simulation, 0) => {
                    apply_action(WidgetAction::ToggleSimRun, state, camera, catalog, canvas);
                }
                (TopMenu::Simulation, 1) => {
                    apply_action(WidgetAction::StepSim, state, camera, catalog, canvas);
                }
                (TopMenu::Simulation, 2) => {
                    apply_action(WidgetAction::ResetSim, state, camera, catalog, canvas);
                }
                (TopMenu::Simulation, 3) => {
                    apply_action(WidgetAction::RepairAllDamaged, state, camera, catalog, canvas);
                }
                _ => {}
            }
        }
        WidgetAction::ToggleDrawer => {
            state.drawer_open = !state.drawer_open;
            state.active_menu = None;
        }
        WidgetAction::ToggleMovementLock => {
            state.movement_locked = !state.movement_locked;
            state.move_drag = None;
            state.push_log(
                LogLevel::Info,
                "LOCK",
                if state.movement_locked {
                    "Global workspace movement locked (wiring & simulation remain active)."
                } else {
                    "Global workspace movement unlocked."
                },
            );
        }
        WidgetAction::ToggleStressView => {
            state.stress_view = !state.stress_view;
            state.push_log(
                LogLevel::Info,
                "VIEW",
                if state.stress_view {
                    "Component Stress View enabled."
                } else {
                    "Component Stress View disabled."
                },
            );
        }
        WidgetAction::StepPlacementSize(dir) => {
            let active_id = state.placement_def_id.unwrap_or(state.selected_catalog_id);
            let variants = variants_for_def(active_id);
            if !variants.is_empty() {
                let cur_idx = resolve_variant_index(
                    active_id,
                    state.placement_variant_idx,
                    state.placement_size_scale,
                )
                .unwrap_or(0) as i32;
                let next_idx = (cur_idx + dir).clamp(0, (variants.len() - 1) as i32) as usize;
                state.placement_variant_idx = Some(next_idx);
                state.placement_size_scale = variants[next_idx].size_scale;
            } else if let Some(def) = catalog.by_id(active_id) {
                if size_scale_bounds(def.electrical.model, def.footprint.pins.len()).is_some() {
                    let cur = clamp_size_scale(
                        def.electrical.model,
                        def.footprint.pins.len(),
                        state.placement_size_scale,
                    );
                    state.placement_size_scale = clamp_size_scale(
                        def.electrical.model,
                        def.footprint.pins.len(),
                        cur + 0.25 * dir as f32,
                    );
                }
            }
        }
        WidgetAction::StepSelectedSize(dir) => {
            if let Some(cid) = state.primary_selected_component() {
                if let Some((def_id, cur_scale, cur_vi, designator)) = state
                    .topology
                    .component(cid)
                    .map(|c| (c.def_id, c.size_scale, c.variant_index, c.designator.clone()))
                {
                    let variants = variants_for_def(def_id);
                    if !variants.is_empty() {
                        let cur_idx =
                            resolve_variant_index(def_id, cur_vi, cur_scale).unwrap_or(0) as i32;
                        let next_idx =
                            (cur_idx + dir).clamp(0, (variants.len() - 1) as i32) as usize;
                        let mut block_err = None;
                        state.history.execute(
                            format!("Change {designator} package"),
                            &mut state.topology,
                            |topo| match topo.try_set_component_variant(cid, next_idx, catalog) {
                                Ok(changed) => changed,
                                Err(issue) => {
                                    block_err = Some(issue);
                                    false
                                }
                            },
                        );
                        if let Some(issue) = block_err {
                            state.push_log(LogLevel::Warn, "RESIZE", issue.message());
                        } else {
                            state.sync_netlist(catalog);
                        }
                    } else if let Some(def) = catalog.by_id(def_id) {
                        if size_scale_bounds(def.electrical.model, def.footprint.pins.len())
                            .is_some()
                        {
                            let next = clamp_size_scale(
                                def.electrical.model,
                                def.footprint.pins.len(),
                                cur_scale + 0.25 * dir as f32,
                            );
                            let mut block_err = None;
                            state.history.execute(
                                format!("Resize {designator}"),
                                &mut state.topology,
                                |topo| match topo.try_set_component_size_scale(cid, next, catalog) {
                                    Ok(changed) => changed,
                                    Err(issue) => {
                                        block_err = Some(issue);
                                        false
                                    }
                                },
                            );
                            if let Some(issue) = block_err {
                                state.push_log(LogLevel::Warn, "RESIZE", issue.message());
                            } else {
                                state.sync_netlist(catalog);
                            }
                        }
                    }
                }
            }
        }
        WidgetAction::ToggleSelectedLock => {
            if let Some(cid) = state.primary_selected_component() {
                if let Some((cur_locked, designator)) = state
                    .topology
                    .component(cid)
                    .map(|c| (c.locked, c.designator.clone()))
                {
                    let next = !cur_locked;
                    state.history.execute(
                        if next {
                            format!("Lock {designator}")
                        } else {
                            format!("Unlock {designator}")
                        },
                        &mut state.topology,
                        |topo| topo.set_component_locked(cid, next, catalog),
                    );
                    let msg = if next {
                        if let Some(bb_name) = state
                            .topology
                            .component(cid)
                            .and_then(|c| c.locked_board)
                            .and_then(|bid| state.topology.breadboard(bid))
                            .map(|b| b.designator.clone())
                        {
                            format!("{designator} locked to {bb_name}.")
                        } else {
                            format!("{designator} position locked.")
                        }
                    } else {
                        format!("{designator} unlocked.")
                    };
                    state.push_log(LogLevel::Info, "LOCK", msg);
                }
            } else if let Some(bb_id) = state.primary_selected_breadboard() {
                if let Some((cur_locked, designator)) = state
                    .topology
                    .breadboard(bb_id)
                    .map(|b| (b.locked, b.designator.clone()))
                {
                    let next = !cur_locked;
                    state.history.execute(
                        if next {
                            format!("Lock {designator}")
                        } else {
                            format!("Unlock {designator}")
                        },
                        &mut state.topology,
                        |topo| topo.set_breadboard_locked(bb_id, next),
                    );
                    state.push_log(
                        LogLevel::Info,
                        "LOCK",
                        if next {
                            format!("{designator} locked (components keep independent lock state).")
                        } else {
                            format!("{designator} unlocked.")
                        },
                    );
                }
            }
        }
        WidgetAction::RepairSelectedComponent => {
            if let Some(cid) = state.primary_selected_component() {
                let designator = state
                    .topology
                    .component(cid)
                    .map_or("Part".to_string(), |c| c.designator.clone());
                let repaired = state.history.execute(
                    format!("Repair {designator}"),
                    &mut state.topology,
                    |topo| topo.repair_component(cid),
                );
                if repaired {
                    state.sync_netlist(catalog);
                    state.push_log(LogLevel::Success, "REPAIR", format!("Repaired {designator}."));
                    if state.sim_status == SimStatus::Running || state.transient.last_solution.is_some() {
                        run_sim_step(state, catalog, 0.001, 0.0, false);
                    }
                }
            }
        }
        WidgetAction::RepairAllDamaged => {
            let mut count = 0usize;
            state.history.execute(
                "Repair all damaged components",
                &mut state.topology,
                |topo| {
                    count = topo.repair_all_components();
                    count > 0
                },
            );
            if count > 0 {
                state.sync_netlist(catalog);
                state.push_log(
                    LogLevel::Success,
                    "REPAIR",
                    format!("Repaired {count} damaged component(s)."),
                );
                if state.sim_status == SimStatus::Running || state.transient.last_solution.is_some() {
                    run_sim_step(state, catalog, 0.001, 0.0, false);
                }
            } else {
                state.push_log(LogLevel::Info, "REPAIR", "No damaged components to repair.");
            }
        }
        WidgetAction::ToggleFloatingMultimeter => {
            state.floating_dmm.open = !state.floating_dmm.open;
            if !state.floating_dmm.open {
                state.floating_dmm.picking_probe = None;
            } else if state.floating_dmm.mode == MultimeterMode::Resistance {
                refresh_floating_dmm_ohm(state, catalog);
            }
        }
        WidgetAction::CloseFloatingMultimeter => {
            state.floating_dmm.open = false;
            state.floating_dmm.picking_probe = None;
        }
        WidgetAction::SetFloatingDmmMode(mode) => {
            state.floating_dmm.mode = mode;
            state.floating_dmm.last_ohm_result = None;
            state.transient.clear_dmm_ac_samples();
            if mode == MultimeterMode::Resistance {
                refresh_floating_dmm_ohm(state, catalog);
            } else if state.sim_status == SimStatus::Running || state.transient.last_solution.is_some()
            {
                run_sim_step(state, catalog, 0.001, 0.0, false);
            }
        }
        WidgetAction::PickDmmProbe(pol) => {
            state.floating_dmm.picking_probe = if state.floating_dmm.picking_probe == Some(pol) {
                None
            } else {
                Some(pol)
            };
        }
        WidgetAction::SwapDmmProbes => {
            std::mem::swap(&mut state.floating_dmm.red_probe, &mut state.floating_dmm.black_probe);
            state.floating_dmm.last_ohm_result = None;
            state.transient.clear_dmm_ac_samples();
            if state.floating_dmm.mode == MultimeterMode::Resistance {
                refresh_floating_dmm_ohm(state, catalog);
            } else if state.transient.last_solution.is_some() {
                run_sim_step(state, catalog, 0.001, 0.0, false);
            }
        }
        WidgetAction::ClearDmmProbes => {
            state.floating_dmm.red_probe = None;
            state.floating_dmm.black_probe = None;
            state.floating_dmm.picking_probe = None;
            state.floating_dmm.last_ohm_result = None;
            state.transient.clear_dmm_ac_samples();
        }
        WidgetAction::ToggleBenchPsuPower => {
            if let Some(psu_id) = state.topology.bench_supply_id() {
                let enabled = state
                    .topology
                    .component(psu_id)
                    .and_then(|c| c.param("enabled"))
                    .unwrap_or(1.0)
                    >= 0.5;
                let next = if enabled { 0.0 } else { 1.0 };
                state
                    .history
                    .execute("Toggle Bench PSU", &mut state.topology, |topo| {
                        topo.set_component_param(psu_id, "enabled", next)
                    });
                state.push_log(
                    LogLevel::Info,
                    "PSU",
                    if next >= 0.5 {
                        "Bench Power Supply output ENABLED."
                    } else {
                        "Bench Power Supply output DISABLED."
                    },
                );
                if state.transient.last_solution.is_some() {
                    run_sim_step(state, catalog, 0.001, 0.0, false);
                }
            }
        }
        WidgetAction::StepBenchPsuVoltage(dir) => {
            if let Some(psu_id) = state.topology.bench_supply_id() {
                let cur = state
                    .topology
                    .component(psu_id)
                    .and_then(|c| c.param("voltage"))
                    .unwrap_or(5.0);
                let next = smart_step_value(cur, dir, 0.0, PSU_MAX_VOLTS, SliderScale::Linear);
                state
                    .history
                    .execute("Adjust PSU voltage", &mut state.topology, |topo| {
                        topo.set_component_param(psu_id, "voltage", next)
                    });
                if state.transient.last_solution.is_some() {
                    run_sim_step(state, catalog, 0.001, 0.0, false);
                }
            }
        }
        WidgetAction::StepBenchPsuCurrent(dir) => {
            if let Some(psu_id) = state.topology.bench_supply_id() {
                let cur = state
                    .topology
                    .component(psu_id)
                    .and_then(|c| c.param("i_limit"))
                    .unwrap_or(1.0);
                let next = smart_step_value(
                    cur,
                    dir,
                    PSU_MIN_AMPS,
                    PSU_MAX_AMPS,
                    SliderScale::Logarithmic,
                );
                state
                    .history
                    .execute("Adjust PSU current limit", &mut state.topology, |topo| {
                        topo.set_component_param(psu_id, "i_limit", next)
                    });
                if state.transient.last_solution.is_some() {
                    run_sim_step(state, catalog, 0.001, 0.0, false);
                }
            }
        }
        WidgetAction::SelectBenchPsu => {
            if let Some(psu_id) = state.topology.bench_supply_id() {
                state.selection = vec![Selectable::Component(psu_id)];
            }
        }
        WidgetAction::SelectTool(tool) => {
            state.active_menu = None;
            state.placement_def_id = None;
            if tool != ToolMode::Wire {
                state.wire_draft = None;
            }
            state.active_tool = tool;
            state.push_log(LogLevel::Info, "TOOL", format!("Active tool: {}", tool.label()));
        }
        WidgetAction::SelectWireColor(idx) => {
            if let Some(&wc) = WireColor::ALL.get(idx) {
                state.active_wire_color = wc;
                if let Some(ref mut draft) = state.wire_draft {
                    draft.color = wc;
                }
                state.push_log(LogLevel::Info, "WIRE", format!("Wire color: {}", wc.label()));
            }
        }
        WidgetAction::ToggleSimRun => {
            state.active_menu = None;
            state.sim_status = match state.sim_status {
                SimStatus::Running => SimStatus::Paused,
                SimStatus::Ready | SimStatus::Paused => SimStatus::Running,
            };
            if state.sim_status == SimStatus::Running {
                run_sim_step(state, catalog, 0.001, 0.0, true);
            } else {
                state.push_log(LogLevel::Info, "SOLVER", "Simulation paused.");
            }
        }
        WidgetAction::StepSim => {
            state.active_menu = None;
            state.sim_status = SimStatus::Paused;
            run_sim_step(state, catalog, 0.001, 0.25, true);
        }
        WidgetAction::ResetSim => {
            state.active_menu = None;
            state.sim_status = SimStatus::Ready;
            state.topology.repair_all_components();
            state.topology.reset_thermal_state();
            state.transient.reset();
            state.last_sim_error = None;
            state.sync_netlist(catalog);
            state.push_log(
                LogLevel::Info,
                "SOLVER",
                "Simulation reset (all damaged parts repaired and cooled to ambient).",
            );
        }
        WidgetAction::StepAmbientTemp(dir) => {
            let cur_amb = state.topology.ambient_temp_c();
            let next_amb = (cur_amb + dir as f64 * 5.0).clamp(-40.0, 125.0);
            if (next_amb - cur_amb).abs() > 1e-6 {
                state.topology.set_ambient_temp_c(next_amb);
                if state.sim_status == SimStatus::Ready && state.transient.last_solution.is_none() {
                    state.topology.reset_thermal_state();
                }
                state.dirty_project = true;
                state.push_log(
                    LogLevel::Info,
                    "THERMAL",
                    format!("Ambient temperature set to {next_amb:.0} C."),
                );
                if state.transient.last_solution.is_some() {
                    run_sim_step(state, catalog, 0.001, 0.0, false);
                }
            }
        }
        WidgetAction::ToggleGrid => {
            state.show_grid = !state.show_grid;
        }
        WidgetAction::ResetZoom => {
            camera.reset();
        }
        WidgetAction::FocusSearch => {
            state.active_menu = None;
            state.search_focused = true;
        }
        WidgetAction::ClearSearch => {
            state.search_query.clear();
            state.library_scroll = 0;
            state.search_focused = true;
        }
        WidgetAction::ToggleCategory(cat_idx) => {
            if let Some(&cat) = ComponentCategory::ALL.get(cat_idx) {
                if !state.collapsed_categories.remove(&cat) {
                    state.collapsed_categories.insert(cat);
                }
            }
        }
        WidgetAction::SelectInspectorTab(tab) => {
            state.inspector_tab = tab;
        }
        WidgetAction::RotateCcw => {
            rotate_active(state, catalog, false);
        }
        WidgetAction::RotateCw => {
            rotate_active(state, catalog, true);
        }
        WidgetAction::DuplicateSelected => {
            let selected = state.selection.clone();
            let mut new_sel = Vec::new();
            state
                .history
                .execute("Duplicate selection", &mut state.topology, |topo| {
                    for item in &selected {
                        if let Selectable::Component(cid) = item {
                            if let Some(nid) =
                                topo.duplicate_component(*cid, GridPos::new(3, 2), catalog)
                            {
                                new_sel.push(Selectable::Component(nid));
                            }
                        }
                    }
                    !new_sel.is_empty()
                });
            if !new_sel.is_empty() {
                state.selection = new_sel;
                state.sync_netlist(catalog);
            }
        }
        WidgetAction::DeleteSelected => {
            if state.selection.is_empty() {
                return;
            }
            let selected = state.selection.clone();
            state
                .history
                .execute("Delete selection", &mut state.topology, |topo| {
                    let mut changed = false;
                    for item in &selected {
                        match item {
                            Selectable::Component(cid) => changed |= topo.remove_component(*cid),
                            Selectable::Breadboard(bb_id) => {
                                changed |= topo.remove_breadboard(*bb_id)
                            }
                            Selectable::Wire(wid) => changed |= topo.remove_wire(*wid),
                        }
                    }
                    changed
                });
            state.prune_stale_selection();
            state.param_edit = None;
            state.sync_netlist(catalog);
        }
        WidgetAction::OpenComponentExplanation => {
            let target_def_id = state
                .placement_def_id
                .or_else(|| {
                    state
                        .primary_selected_component()
                        .and_then(|cid| state.topology.component(cid).map(|c| c.def_id))
                })
                .or_else(|| {
                    state
                        .primary_selected_breadboard()
                        .and_then(|bid| state.topology.breadboard(bid).map(|b| b.kind.def_id()))
                });
            if let Some(def_id) = target_def_id {
                if state.explain_def_id != Some(def_id) {
                    state.explain_scroll = 0;
                }
                state.explain_def_id = Some(def_id);
                state.active_menu = None;
            }
        }
        WidgetAction::CloseComponentExplanation => {
            state.explain_def_id = None;
            state.explain_scroll = 0;
        }
        WidgetAction::StartParamEdit(p_idx) => {
            if let Some(cid) = state.primary_selected_component() {
                if let Some(comp) = state.topology.component(cid) {
                    if let Some(def) = catalog.by_id(comp.def_id) {
                        if let Some(spec) = def.electrical.params.get(p_idx) {
                            let val = comp.param(spec.key).unwrap_or(spec.default_value);
                            state.param_edit = Some(ParamTextEdit {
                                component_id: cid,
                                param_idx: p_idx,
                                buffer: format_engineering(val, spec.unit),
                            });
                        }
                    }
                }
            }
        }
        WidgetAction::StepParam(p_idx, dir) => {
            if let Some(cid) = state.primary_selected_component() {
                if let Some((spec, current, designator)) =
                    state.topology.component(cid).and_then(|comp| {
                        catalog.by_id(comp.def_id).and_then(|def| {
                            def.electrical.params.get(p_idx).map(|spec| {
                                let cur = comp.param(spec.key).unwrap_or(spec.default_value);
                                (spec, cur, comp.designator.clone())
                            })
                        })
                    })
                {
                    let next = step_param_value(current, spec.unit, dir)
                        .clamp(spec.min_value, spec.max_value);
                    let key = spec.key;
                    if state.history.execute(
                        format!("Adjust {designator}.{key}"),
                        &mut state.topology,
                        |topo| topo.set_component_param(cid, key, next),
                    ) && (state.sim_status == SimStatus::Running
                        || state.transient.last_solution.is_some())
                    {
                        run_sim_step(state, catalog, 0.001, 0.0, false);
                    }
                }
            }
        }
        WidgetAction::ResetParam(p_idx) => {
            if let Some(cid) = state.primary_selected_component() {
                if let Some((spec, designator)) = state.topology.component(cid).and_then(|comp| {
                    catalog.by_id(comp.def_id).and_then(|def| {
                        def.electrical
                            .params
                            .get(p_idx)
                            .map(|spec| (spec, comp.designator.clone()))
                    })
                }) {
                    let key = spec.key;
                    let def_val = spec.default_value;
                    if state.history.execute(
                        format!("Reset {designator}.{key}"),
                        &mut state.topology,
                        |topo| topo.set_component_param(cid, key, def_val),
                    ) && (state.sim_status == SimStatus::Running
                        || state.transient.last_solution.is_some())
                    {
                        run_sim_step(state, catalog, 0.001, 0.0, false);
                    }
                }
            }
        }
        WidgetAction::ToggleSwitchParam(p_idx) => {
            if let Some(cid) = state.primary_selected_component() {
                if let Some((spec, current, designator)) =
                    state.topology.component(cid).and_then(|comp| {
                        catalog.by_id(comp.def_id).and_then(|def| {
                            def.electrical.params.get(p_idx).map(|spec| {
                                let cur = comp.param(spec.key).unwrap_or(spec.default_value);
                                (spec, cur, comp.designator.clone())
                            })
                        })
                    })
                {
                    let next = if current >= 0.5 { 0.0 } else { 1.0 };
                    let key = spec.key;
                    if state.history.execute(
                        format!("Toggle {designator}.{key}"),
                        &mut state.topology,
                        |topo| topo.set_component_param(cid, key, next),
                    ) && (state.sim_status == SimStatus::Running
                        || state.transient.last_solution.is_some())
                    {
                        run_sim_step(state, catalog, 0.001, 0.0, false);
                    }
                }
            }
        }
        WidgetAction::SetSelectedWireColor(idx) => {
            if let (Some(Selectable::Wire(wid)), Some(&wc)) =
                (state.selection.first().copied(), WireColor::ALL.get(idx))
            {
                state
                    .history
                    .execute("Change wire color", &mut state.topology, |topo| {
                        topo.set_wire_color(wid, wc)
                    });
            }
        }
        WidgetAction::SelectBottomTab(tab) => {
            state.bottom_tab = tab;
        }
        WidgetAction::SelectMultimeterMode(mode) => {
            state.multimeter_mode = mode;
        }
        WidgetAction::ScopeTimeStep(dir) => {
            let cur = state.transient.scope.time_per_div_ms;
            let next = if dir > 0 { cur * 1.5 } else { cur / 1.5 };
            state.transient.scope.time_per_div_ms = next.clamp(0.1, 1000.0);
        }
        WidgetAction::ScopeVoltStep(dir) => {
            let cur = state.transient.scope.volts_per_div;
            let next = if dir > 0 { cur * 1.5 } else { cur / 1.5 };
            state.transient.scope.volts_per_div = next.clamp(0.1, 50.0);
        }
        WidgetAction::ClearConsole => {
            state.console_logs.clear();
        }
        WidgetAction::UnoFocusField(field) => {
            state.uno_focused_field = Some(field);
        }
        WidgetAction::UnoLoadExample(idx) => {
            if let (Some(cid), Some(ex)) = (state.target_uno_id(), ARDUINO_EXAMPLES.get(idx)) {
                let rt = state
                    .transient
                    .uno_runtimes
                    .entry(cid)
                    .or_insert_with(UnoR3Runtime::with_default_blink);
                rt.load_example(ex.id);
                state.topology.set_mcu_program(PersistedMcuProgram {
                    component_id: cid,
                    example_id: Some(ex.id.to_string()),
                    sketch_source: rt.sketch_source.clone(),
                    firmware_hex: rt.firmware_hex.clone(),
                });
                state.dirty_project = true;
                state.uno_sketch_scroll = 0;
                state.uno_sketch_cursor = 0;
                state.uno_sketch_sel_anchor = None;
                state.uno_sketch_preferred_col = None;
                state.uno_source_dirty = false;
                state.uno_compile_status = format!("Loaded built-in example '{}'", ex.title);
                state.push_log(
                    LogLevel::Success,
                    "MCU",
                    format!("Flashed example '{}' to ATmega328P.", ex.title),
                );
            }
        }
        WidgetAction::UnoRun => {
            if let Some(cid) = state.target_uno_id() {
                let rt = ensure_uno_runtime(state, cid);
                rt.run_mode = UnoRunMode::Running;
                if state.sim_status != SimStatus::Running {
                    state.sim_status = SimStatus::Running;
                    run_sim_step(state, catalog, 0.001, 0.0, false);
                }
            }
        }
        WidgetAction::UnoPause => {
            if let Some(cid) = state.target_uno_id() {
                let rt = ensure_uno_runtime(state, cid);
                rt.run_mode = UnoRunMode::Paused;
            }
        }
        WidgetAction::UnoReset => {
            if let Some(cid) = state.target_uno_id() {
                let rt = ensure_uno_runtime(state, cid);
                rt.cpu.reset();
                rt.serial_console.clear();
                rt.run_mode = UnoRunMode::Running;
                state.push_log(LogLevel::Info, "MCU", "ATmega328P reset to 0x0000.");
            }
        }
        WidgetAction::UnoStop => {
            if let Some(cid) = state.target_uno_id() {
                let rt = ensure_uno_runtime(state, cid);
                rt.run_mode = UnoRunMode::Stopped;
                rt.cpu.reset();
                rt.l_led_on = false;
                if state.transient.last_solution.is_some() {
                    run_sim_step(state, catalog, 0.001, 0.0, false);
                }
            }
        }
        WidgetAction::UnoCompileSketch => {
            if state.uno_compile_rx.is_some() {
                return;
            }
            if let Some(cid) = state.target_uno_id() {
                let src = state
                    .topology
                    .mcu_program(cid)
                    .map(|p| p.sketch_source.clone())
                    .or_else(|| {
                        state
                            .transient
                            .uno_runtimes
                            .get(&cid)
                            .map(|r| r.sketch_source.clone())
                    })
                    .unwrap_or_else(|| ARDUINO_EXAMPLES[0].cpp_source.to_string());
                let name = state
                    .topology
                    .component(cid)
                    .map_or("uno_sketch".to_string(), |c| c.designator.clone());
                let (tx, rx) = mpsc::channel();
                state.uno_compile_rx = Some(rx);
                state.uno_compiling_target = Some(cid);
                state.uno_compile_status = "Compiling Arduino C++ in background...".to_string();
                std::thread::spawn(move || {
                    let res = compile_uno_sketch(&src, &name);
                    let _ = tx.send(res);
                });
            }
        }
        WidgetAction::UnoLoadFirmwareFile => {
            let path_txt = state.uno_hex_path_buf.trim().to_string();
            if path_txt.is_empty() {
                state.uno_compile_status = "Enter a .hex or .elf file path first.".to_string();
                return;
            }
            if let Some(cid) = state.target_uno_id() {
                match load_firmware_file(Path::new(&path_txt)) {
                    Ok(img) => {
                        let words = img.programmed_words;
                        let (src_clone, hex_clone) = {
                            let rt = ensure_uno_runtime(state, cid);
                            rt.load_firmware(&img, None);
                            rt.selected_example_id = "custom";
                            (rt.sketch_source.clone(), rt.firmware_hex.clone())
                        };
                        state.topology.set_mcu_program(PersistedMcuProgram {
                            component_id: cid,
                            example_id: None,
                            sketch_source: src_clone,
                            firmware_hex: hex_clone,
                        });
                        state.dirty_project = true;
                        state.uno_source_dirty = false;
                        state.uno_compile_status = format!("Loaded {words} words from {path_txt}");
                        state.push_log(
                            LogLevel::Success,
                            "MCU",
                            format!("Flashed {words} AVR words from '{path_txt}'."),
                        );
                    }
                    Err(err) => {
                        state.uno_compile_status = format!("Load error: {err}");
                        state.push_log(LogLevel::Warn, "MCU", format!("Firmware load failed: {err}"));
                    }
                }
            }
        }
        WidgetAction::UnoSendSerial => {
            if let Some(cid) = state.target_uno_id() {
                let mut payload = state.uno_serial_rx_buf.clone();
                if !payload.is_empty() {
                    payload.push('\n');
                    let rt = ensure_uno_runtime(state, cid);
                    rt.cpu.peripherals.push_serial_rx(payload.as_bytes());
                    state.uno_serial_rx_buf.clear();
                }
            }
        }
        WidgetAction::UnoClearSerial => {
            if let Some(cid) = state.target_uno_id() {
                if let Some(rt) = state.transient.uno_runtimes.get_mut(&cid) {
                    rt.serial_console.clear();
                }
            }
        }
        WidgetAction::SelectOverlapComponent(cid) => {
            state.overlap_menu = None;
            state.pending_overlap_pick = None;
            if state.topology.component(cid).is_some() {
                state.selection = vec![Selectable::Component(cid)];
            }
        }
    }
}

fn ensure_uno_runtime<'a>(state: &'a mut AppState, cid: ComponentId) -> &'a mut UnoR3Runtime {
    let persisted = state.topology.mcu_program(cid).cloned();
    state
        .transient
        .uno_runtimes
        .entry(cid)
        .or_insert_with(|| {
            let mut rt = UnoR3Runtime::with_default_blink();
            if let Some(p) = persisted {
                rt.sketch_source = p.sketch_source;
                if let Some(ref ex_id) = p.example_id {
                    rt.load_example(ex_id);
                } else if !p.firmware_hex.trim().is_empty() {
                    let _ = rt.load_hex_str(&p.firmware_hex, "persisted.hex");
                }
            }
            rt
        })
}

fn current_uno_sketch_str(state: &AppState, cid: ComponentId) -> String {
    state
        .topology
        .mcu_program(cid)
        .map(|p| p.sketch_source.clone())
        .or_else(|| {
            state
                .transient
                .uno_runtimes
                .get(&cid)
                .map(|r| r.sketch_source.clone())
        })
        .unwrap_or_else(|| ARDUINO_EXAMPLES[0].cpp_source.to_string())
}

fn ensure_uno_editor_cursor_visible(state: &mut AppState, bottom_panel: Rect) {
    let Some(cid) = state.target_uno_id() else {
        return;
    };
    let (_, _, _, _, max_ed_lines) = uno_editor_layout(bottom_panel);
    let src = current_uno_sketch_str(state, cid);
    sketch_editor::ensure_cursor_visible(
        &src,
        state.uno_sketch_cursor,
        &mut state.uno_sketch_scroll,
        max_ed_lines,
    );
}

fn place_uno_cursor_from_mouse(
    mx: i32,
    my: i32,
    bottom_panel: Rect,
    state: &mut AppState,
    extend_selection: bool,
) {
    let Some(cid) = state.target_uno_id() else {
        return;
    };
    let (ed_r, text_x, text_y, line_h, max_ed_lines) = uno_editor_layout(bottom_panel);
    if my < ed_r.y() {
        return;
    }
    let rel_y = (my - text_y).max(0);
    let line_offset = (rel_y / line_h.max(1)) as usize;
    let target_line = state.uno_sketch_scroll + line_offset;
    let char_w = state.uno_editor_char_w.max(4.0);
    let rel_x = (mx - text_x).max(0) as f32;
    let target_col = (rel_x / char_w).round() as usize;
    let src = current_uno_sketch_str(state, cid);
    sketch_editor::set_cursor_from_line_col(
        &src,
        &mut state.uno_sketch_cursor,
        &mut state.uno_sketch_sel_anchor,
        &mut state.uno_sketch_preferred_col,
        target_line,
        target_col,
        extend_selection,
    );
    sketch_editor::ensure_cursor_visible(
        &src,
        state.uno_sketch_cursor,
        &mut state.uno_sketch_scroll,
        max_ed_lines,
    );
}

fn edit_uno_sketch_text<F: FnOnce(&mut String, &mut usize, &mut Option<usize>, &mut Option<usize>)>(
    state: &mut AppState,
    cid: ComponentId,
    f: F,
) {
    let mut prog = state.topology.mcu_program(cid).cloned().unwrap_or_else(|| {
        let rt = state.transient.uno_runtimes.get(&cid);
        PersistedMcuProgram {
            component_id: cid,
            example_id: None,
            sketch_source: rt
                .map(|r| r.sketch_source.clone())
                .unwrap_or_else(|| ARDUINO_EXAMPLES[0].cpp_source.to_string()),
            firmware_hex: rt.map(|r| r.firmware_hex.clone()).unwrap_or_default(),
        }
    });
    prog.example_id = None;
    f(
        &mut prog.sketch_source,
        &mut state.uno_sketch_cursor,
        &mut state.uno_sketch_sel_anchor,
        &mut state.uno_sketch_preferred_col,
    );
    if let Some(rt) = state.transient.uno_runtimes.get_mut(&cid) {
        rt.sketch_source = prog.sketch_source.clone();
        rt.selected_example_id = "custom";
    }
    state.topology.set_mcu_program(prog);
    state.dirty_project = true;
    state.uno_source_dirty = true;
}

fn poll_uno_compile(state: &mut AppState) {
    let Some(ref rx) = state.uno_compile_rx else {
        return;
    };
    let Ok(result) = rx.try_recv() else {
        return;
    };
    state.uno_compile_rx = None;
    let target = state.uno_compiling_target.take();
    match result {
        Ok(outcome) => {
            if let Some(cid) = target.or_else(|| state.target_uno_id()) {
                let words = outcome.firmware.programmed_words;
                let tool = outcome.toolchain_used.clone();
                let (src_clone, hex_clone) = {
                    let rt = ensure_uno_runtime(state, cid);
                    rt.load_firmware(&outcome.firmware, None);
                    rt.selected_example_id = "custom";
                    (rt.sketch_source.clone(), rt.firmware_hex.clone())
                };
                state.topology.set_mcu_program(PersistedMcuProgram {
                    component_id: cid,
                    example_id: None,
                    sketch_source: src_clone,
                    firmware_hex: hex_clone,
                });
                state.dirty_project = true;
                state.uno_source_dirty = false;
                state.uno_compile_status = format!("Compiled with {tool}: {words} AVR words");
                state.push_log(
                    LogLevel::Success,
                    "MCU",
                    format!("Compiled & flashed {words} AVR words via {tool}."),
                );
            }
        }
        Err(err) => {
            let first_line = err.lines().next().unwrap_or("Compile failed").to_string();
            state.uno_compile_status = first_line;
            for line in err.lines().take(5) {
                state.push_log(LogLevel::Warn, "MCU", line.to_string());
            }
        }
    }
}

fn rotate_active(state: &mut AppState, catalog: &ComponentCatalog, cw: bool) {
    if state.placement_def_id.is_some() || state.catalog_drag.is_some() || state.selection.is_empty()
    {
        state.placement_rotation = if cw {
            state.placement_rotation.cw()
        } else {
            state.placement_rotation.ccw()
        };
        return;
    }
    let selected = state.selection.clone();
    let mut blocked_issue = None;
    state
        .history
        .execute("Rotate selection", &mut state.topology, |topo| {
            let mut changed = false;
            for item in &selected {
                match item {
                    Selectable::Component(cid) => {
                        if let Some(rot) = topo.component(*cid).map(|c| c.rotation) {
                            let next = if cw { rot.cw() } else { rot.ccw() };
                            match topo.try_rotate_component(*cid, next, catalog) {
                                Ok(c) => changed |= c,
                                Err(issue) => {
                                    if blocked_issue.is_none() {
                                        blocked_issue = Some(issue);
                                    }
                                }
                            }
                        }
                    }
                    Selectable::Breadboard(bb_id) => {
                        if let Some(rot) = topo.breadboard(*bb_id).map(|b| b.rotation) {
                            let next = if cw { rot.cw() } else { rot.ccw() };
                            changed |= topo.rotate_breadboard(*bb_id, next);
                        }
                    }
                    Selectable::Wire(_) => {}
                }
            }
            changed
        });
    if let Some(issue) = blocked_issue {
        state.push_log(LogLevel::Warn, "ROTATE", issue.message());
    }
    state.sync_netlist(catalog);
}

fn apply_size_slider_x(
    is_selected: bool,
    track_x: i32,
    track_w: i32,
    mouse_x: i32,
    state: &mut AppState,
    catalog: &ComponentCatalog,
) -> bool {
    let frac = ((mouse_x - track_x) as f32 / track_w.max(1) as f32).clamp(0.0, 1.0);
    if is_selected {
        let Some(cid) = state.primary_selected_component() else {
            return false;
        };
        let Some(def_id) = state.topology.component(cid).map(|c| c.def_id) else {
            return false;
        };
        let variants = variants_for_def(def_id);
        if !variants.is_empty() {
            let target_idx = ((frac * (variants.len() - 1) as f32).round() as usize)
                .min(variants.len() - 1);
            match state
                .topology
                .try_set_component_variant(cid, target_idx, catalog)
            {
                Ok(changed) => {
                    if changed {
                        state.sync_netlist(catalog);
                    }
                    return changed;
                }
                Err(issue) => {
                    let msg = issue.message();
                    if state.console_logs.last().is_none_or(|l| l.message != msg) {
                        state.push_log(LogLevel::Warn, "RESIZE", msg);
                    }
                    return false;
                }
            }
        }
        let Some(def) = catalog.by_id(def_id) else {
            return false;
        };
        let Some((min_s, max_s)) = size_scale_bounds(def.electrical.model, def.footprint.pins.len())
        else {
            return false;
        };
        let raw = min_s + frac * (max_s - min_s);
        let snapped = clamp_size_scale(def.electrical.model, def.footprint.pins.len(), raw);
        match state
            .topology
            .try_set_component_size_scale(cid, snapped, catalog)
        {
            Ok(changed) => {
                if changed {
                    state.sync_netlist(catalog);
                }
                changed
            }
            Err(issue) => {
                let msg = issue.message();
                if state.console_logs.last().is_none_or(|l| l.message != msg) {
                    state.push_log(LogLevel::Warn, "RESIZE", msg);
                }
                false
            }
        }
    } else {
        let active_id = state.placement_def_id.unwrap_or(state.selected_catalog_id);
        let variants = variants_for_def(active_id);
        if !variants.is_empty() {
            let target_idx = ((frac * (variants.len() - 1) as f32).round() as usize)
                .min(variants.len() - 1);
            let changed = state.placement_variant_idx != Some(target_idx);
            state.placement_variant_idx = Some(target_idx);
            state.placement_size_scale = variants[target_idx].size_scale;
            return changed;
        }
        let Some(def) = catalog.by_id(active_id) else {
            return false;
        };
        let Some((min_s, max_s)) = size_scale_bounds(def.electrical.model, def.footprint.pins.len())
        else {
            return false;
        };
        let raw = min_s + frac * (max_s - min_s);
        let snapped = clamp_size_scale(def.electrical.model, def.footprint.pins.len(), raw);
        if (state.placement_size_scale - snapped).abs() > 1e-4 {
            state.placement_size_scale = snapped;
            true
        } else {
            false
        }
    }
}

fn apply_value_slider_x(
    target: ValueSliderTarget,
    component_id: ComponentId,
    track_x: i32,
    track_w: i32,
    mouse_x: i32,
    state: &mut AppState,
    catalog: &ComponentCatalog,
) -> bool {
    let frac = ((mouse_x - track_x) as f32 / track_w.max(1) as f32).clamp(0.0, 1.0);
    let (key, next_val) = match target {
        ValueSliderTarget::PsuVoltage => (
            "voltage",
            slider_frac_to_value(frac, 0.0, PSU_MAX_VOLTS, SliderScale::Linear),
        ),
        ValueSliderTarget::PsuCurrent => (
            "i_limit",
            slider_frac_to_value(frac, PSU_MIN_AMPS, PSU_MAX_AMPS, SliderScale::Logarithmic),
        ),
        ValueSliderTarget::CompParam(p_idx) => {
            let Some(def_id) = state.topology.component(component_id).map(|c| c.def_id) else {
                return false;
            };
            let Some(def) = catalog.by_id(def_id) else {
                return false;
            };
            let Some(spec) = def.electrical.params.get(p_idx) else {
                return false;
            };
            let scale = param_slider_scale(spec.key, spec.min_value, spec.max_value);
            (
                spec.key,
                slider_frac_to_value(frac, spec.min_value, spec.max_value, scale),
            )
        }
    };
    let prev = state
        .topology
        .component(component_id)
        .and_then(|c| c.param(key));
    let changed = state
        .topology
        .set_component_param(component_id, key, next_val)
        && prev.is_none_or(|v| (v - next_val).abs() > 1e-12);
    if changed && state.transient.last_solution.is_some() {
        run_sim_step(state, catalog, 0.001, 0.0, false);
    }
    changed
}

fn step_param_value(current: f64, unit: ParamUnit, dir: i32) -> f64 {
    match unit {
        ParamUnit::Boolean => {
            if current >= 0.5 {
                0.0
            } else {
                1.0
            }
        }
        ParamUnit::Percent => current + (dir as f64) * 5.0,
        ParamUnit::Rpm => {
            let step = if current.abs() >= 5000.0 { 500.0 } else { 250.0 };
            current + (dir as f64) * step
        }
        ParamUnit::Volts | ParamUnit::Amps | ParamUnit::Watts => {
            let step = if current.abs() >= 10.0 {
                1.0
            } else if current.abs() >= 1.0 {
                0.5
            } else {
                0.05
            };
            current + (dir as f64) * step
        }
        _ => {
            if dir > 0 {
                if current <= 0.0 {
                    1.0
                } else {
                    current * 1.5
                }
            } else {
                current / 1.5
            }
        }
    }
}

fn adjust_pot_wiper_wheel(current_pct: f64, wheel_y: i32) -> f64 {
    (current_pct + wheel_y as f64 * 2.0).clamp(0.0, 100.0)
}

fn adjust_pot_wiper_key(current_pct: f64, dir: f64, fine_shift: bool) -> f64 {
    let step = if fine_shift { 1.0 } else { 5.0 };
    (current_pct + dir * step).clamp(0.0, 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn potentiometer_keyboard_and_wheel_adjust_zero_to_hundred_percent() {
        // Default 50% steps cleanly in 0..=100% without collapsing to 0..=1
        assert!((adjust_pot_wiper_wheel(50.0, 1) - 52.0).abs() < 1e-9);
        assert!((adjust_pot_wiper_wheel(50.0, -1) - 48.0).abs() < 1e-9);
        assert!((adjust_pot_wiper_wheel(99.0, 2) - 100.0).abs() < 1e-9);
        assert!((adjust_pot_wiper_wheel(1.0, -2) - 0.0).abs() < 1e-9);

        assert!((adjust_pot_wiper_key(50.0, 1.0, false) - 55.0).abs() < 1e-9);
        assert!((adjust_pot_wiper_key(50.0, -1.0, false) - 45.0).abs() < 1e-9);
        assert!((adjust_pot_wiper_key(50.0, 1.0, true) - 51.0).abs() < 1e-9);
        assert!((adjust_pot_wiper_key(50.0, -1.0, true) - 49.0).abs() < 1e-9);
        assert!((adjust_pot_wiper_key(98.0, 1.0, false) - 100.0).abs() < 1e-9);
        assert!((adjust_pot_wiper_key(2.0, -1.0, false) - 0.0).abs() < 1e-9);

        assert!((step_param_value(50.0, ParamUnit::Percent, 1) - 55.0).abs() < 1e-9);
        assert!((step_param_value(50.0, ParamUnit::Percent, -1) - 45.0).abs() < 1e-9);
    }

    #[test]
    fn potentiometer_mouse_slider_sets_exact_percentages_and_preserves_resistance() {
        let catalog = ComponentCatalog::new();
        let mut state = AppState::new(&catalog);
        let pot_id = state
            .topology
            .add_component(
                "potentiometer",
                GridPos::new(0, 0),
                pixelcircuit::core::coord::Rotation::Deg0,
                &catalog,
            )
            .unwrap();
        state
            .topology
            .set_component_param(pot_id, "resistance", 25_000.0);

        let track_x = 100;
        let track_w = 200;
        for (mouse_x, expected_pct) in [
            (100, 0.0),
            (150, 25.0),
            (200, 50.0),
            (250, 75.0),
            (300, 100.0),
        ] {
            apply_value_slider_x(
                ValueSliderTarget::CompParam(1),
                pot_id,
                track_x,
                track_w,
                mouse_x,
                &mut state,
                &catalog,
            );
            let comp = state.topology.component(pot_id).unwrap();
            let wiper = comp.param("wiper").unwrap();
            let resistance = comp.param("resistance").unwrap();
            assert!(
                (wiper - expected_pct).abs() < 1e-6,
                "expected {expected_pct}%, got {wiper}%"
            );
            assert!(
                (resistance - 25_000.0).abs() < 1e-6,
                "resistance must stay 25k, got {resistance}"
            );
        }
    }
}
