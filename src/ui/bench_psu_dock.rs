use pixelcircuit::core::electrical::{format_engineering, ParamUnit};
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::WindowCanvas;

use crate::app::state::{AppState, WidgetId};
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::controls::{
    render_horizontal_slider, value_to_slider_frac, SliderScale, ValueSliderTarget,
};
use crate::ui::hit_map::{HitMap, WidgetAction};
use crate::ui::theme::{
    self, ACCENT_AMBER, ACCENT_CYAN, ACCENT_GREEN, BG_INPUT, BG_PANEL, BG_PANEL_HEADER,
    BORDER_STRONG, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

pub const PSU_MAX_VOLTS: f64 = 200.0;
pub const PSU_MIN_AMPS: f64 = 0.001;
pub const PSU_MAX_AMPS: f64 = 1000.0;

#[allow(clippy::too_many_arguments)]
pub fn render_bench_psu_dock(
    canvas: &mut WindowCanvas,
    viewport: Rect,
    state: &AppState,
    hit_map: &mut HitMap,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    if viewport.width() < 320 || viewport.height() < 180 {
        return Ok(());
    }
    let Some(psu) = state.topology.bench_supply() else {
        return Ok(());
    };

    let dock_w = 278u32;
    let dock_h = 128u32;
    let dock = Rect::new(
        viewport.x() + viewport.width() as i32 - dock_w as i32 - 12,
        viewport.y() + 10,
        dock_w,
        dock_h,
    );

    let enabled = psu.param("enabled").unwrap_or(1.0) >= 0.5;
    let v_set = psu.param("voltage").unwrap_or(5.0).clamp(0.0, PSU_MAX_VOLTS);
    let i_lim = psu
        .param("i_limit")
        .unwrap_or(1.0)
        .clamp(PSU_MIN_AMPS, PSU_MAX_AMPS);
    let reading = state
        .transient
        .last_solution
        .as_ref()
        .and_then(|s| s.component_readings.get(&psu.id));

    let is_cc = enabled && reading.is_some_and(|r| r.current_limited);
    let v_out = if enabled {
        reading.map_or(v_set, |r| r.voltage_drop)
    } else {
        0.0
    };
    let i_out = if enabled {
        reading.map_or(0.0, |r| r.current_amps)
    } else {
        0.0
    };
    let p_out = (v_out * i_out).max(0.0);

    let border_col = if !enabled {
        BORDER_SUBTLE
    } else if is_cc {
        ACCENT_AMBER
    } else {
        BORDER_STRONG
    };

    theme::fill_rect_color(
        canvas,
        Rect::new(dock.x() + 2, dock.y() + 3, dock_w, dock_h),
        Color::RGBA(0, 0, 0, 110),
    )?;
    theme::draw_panel_frame(canvas, dock, BG_PANEL, border_col)?;

    let hdr = Rect::new(dock.x() + 1, dock.y() + 1, dock_w - 2, 24);
    theme::fill_rect_color(canvas, hdr, BG_PANEL_HEADER)?;
    hit_map.push(
        Rect::new(hdr.x(), hdr.y(), dock_w.saturating_sub(62), 24),
        WidgetId::PsuSelectBtn,
        WidgetAction::SelectBenchPsu,
    );

    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        10,
        TEXT_SECONDARY,
        "BENCH PSU",
        hdr.x() + 8,
        hdr.y() + 6,
        frame,
    )?;

    let (mode_lbl, mode_col) = if !enabled {
        ("OFF", TEXT_MUTED)
    } else if is_cc {
        ("CC LIMIT", ACCENT_AMBER)
    } else {
        ("CV", ACCENT_GREEN)
    };
    let badge_r = Rect::new(hdr.x() + 78, hdr.y() + 4, 58, 16);
    theme::draw_panel_frame(canvas, badge_r, BG_INPUT, mode_col)?;
    let (mw, _) = text_cache.measure(fonts, FontRole::MonoBold, 9, mode_lbl)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        9,
        mode_col,
        mode_lbl,
        badge_r.x() + (58 - mw as i32) / 2,
        badge_r.y() + 3,
        frame,
    )?;

    let p_str = format_engineering(p_out, ParamUnit::Watts);
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        10,
        if enabled && p_out > 0.01 {
            TEXT_PRIMARY
        } else {
            TEXT_MUTED
        },
        &p_str,
        hdr.x() + 142,
        hdr.y() + 6,
        frame,
    )?;

    let pwr_btn = Rect::new(hdr.x() + dock_w as i32 - 54, hdr.y() + 3, 46, 18);
    let pwr_id = WidgetId::PsuPowerToggle;
    theme::draw_control_box(
        canvas,
        pwr_btn,
        state.hovered_widget == Some(pwr_id),
        state.active_widget == Some(pwr_id),
        enabled,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        10,
        if enabled { ACCENT_GREEN } else { TEXT_SECONDARY },
        if enabled { "ON" } else { "OFF" },
        pwr_btn.x() + if enabled { 15 } else { 12 },
        pwr_btn.y() + 3,
        frame,
    )?;
    hit_map.push(pwr_btn, pwr_id, WidgetAction::ToggleBenchPsuPower);

    let rx = dock.x() + dock_w as i32 - 8;

    // Voltage label + [-] [+] buttons + linear slider (0..200 V)
    let row1_y = dock.y() + 30;
    let v_str = format!(
        "V: {} (set {})",
        format_engineering(v_out, ParamUnit::Volts),
        format_engineering(v_set, ParamUnit::Volts)
    );
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        11,
        if enabled { ACCENT_CYAN } else { TEXT_MUTED },
        &v_str,
        dock.x() + 9,
        row1_y + 2,
        frame,
    )?;
    for (rect, id, lbl, act) in [
        (
            Rect::new(rx - 44, row1_y, 20, 18),
            WidgetId::PsuVoltMinus,
            "-",
            WidgetAction::StepBenchPsuVoltage(-1),
        ),
        (
            Rect::new(rx - 20, row1_y, 20, 18),
            WidgetId::PsuVoltPlus,
            "+",
            WidgetAction::StepBenchPsuVoltage(1),
        ),
    ] {
        theme::draw_control_box(
            canvas,
            rect,
            state.hovered_widget == Some(id),
            state.active_widget == Some(id),
            false,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            TEXT_PRIMARY,
            lbl,
            rect.x() + 6,
            rect.y() + 2,
            frame,
        )?;
        hit_map.push(rect, id, act);
    }

    let v_slider_rect = Rect::new(dock.x() + 10, row1_y + 21, dock_w - 20, 14);
    let v_frac = value_to_slider_frac(v_set, 0.0, PSU_MAX_VOLTS, SliderScale::Linear);
    render_horizontal_slider(
        canvas,
        v_slider_rect,
        v_frac,
        state.hovered_widget == Some(WidgetId::PsuVoltSlider),
        state.dragging_value_slider
            .as_ref()
            .is_some_and(|s| s.target == ValueSliderTarget::PsuVoltage),
        WidgetId::PsuVoltSlider,
        WidgetAction::StartValueSliderDrag(ValueSliderTarget::PsuVoltage),
        hit_map,
    )?;

    // Current limit label + [-] [+] buttons + logarithmic slider (0.001..1000 A)
    let row2_y = dock.y() + 74;
    let i_str = format!(
        "I: {} (lim {})",
        format_engineering(i_out, ParamUnit::Amps),
        format_engineering(i_lim, ParamUnit::Amps)
    );
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        11,
        if is_cc {
            ACCENT_AMBER
        } else if enabled {
            TEXT_PRIMARY
        } else {
            TEXT_MUTED
        },
        &i_str,
        dock.x() + 9,
        row2_y + 2,
        frame,
    )?;

    for (rect, id, lbl, act) in [
        (
            Rect::new(rx - 44, row2_y, 20, 18),
            WidgetId::PsuCurrMinus,
            "-",
            WidgetAction::StepBenchPsuCurrent(-1),
        ),
        (
            Rect::new(rx - 20, row2_y, 20, 18),
            WidgetId::PsuCurrPlus,
            "+",
            WidgetAction::StepBenchPsuCurrent(1),
        ),
    ] {
        theme::draw_control_box(
            canvas,
            rect,
            state.hovered_widget == Some(id),
            state.active_widget == Some(id),
            false,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            TEXT_PRIMARY,
            lbl,
            rect.x() + 6,
            rect.y() + 2,
            frame,
        )?;
        hit_map.push(rect, id, act);
    }

    let i_slider_rect = Rect::new(dock.x() + 10, row2_y + 21, dock_w - 20, 14);
    let i_frac = value_to_slider_frac(i_lim, PSU_MIN_AMPS, PSU_MAX_AMPS, SliderScale::Logarithmic);
    render_horizontal_slider(
        canvas,
        i_slider_rect,
        i_frac,
        state.hovered_widget == Some(WidgetId::PsuCurrSlider),
        state.dragging_value_slider
            .as_ref()
            .is_some_and(|s| s.target == ValueSliderTarget::PsuCurrent),
        WidgetId::PsuCurrSlider,
        WidgetAction::StartValueSliderDrag(ValueSliderTarget::PsuCurrent),
        hit_map,
    )?;

    Ok(())
}
