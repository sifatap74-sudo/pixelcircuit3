use pixelcircuit::core::electrical::{format_engineering, ParamUnit};
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::WindowCanvas;

use crate::app::state::{AppState, WidgetId};
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::controls::{
    render_horizontal_slider_accent, value_to_slider_frac, SliderScale, ValueSliderTarget,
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
    let dock_h = 152u32;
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

    theme::draw_soft_shadow(canvas, dock, 3, 4, 150)?;
    theme::draw_panel_frame(canvas, dock, BG_PANEL, border_col)?;
    // Subtle instrument top accent stripe
    theme::fill_rect_color(
        canvas,
        Rect::new(dock.x() + 1, dock.y() + 1, dock_w - 2, 2),
        if !enabled {
            BORDER_SUBTLE
        } else if is_cc {
            ACCENT_AMBER
        } else {
            ACCENT_CYAN
        },
    )?;

    let hdr = Rect::new(dock.x() + 1, dock.y() + 3, dock_w - 2, 24);
    theme::fill_rect_color(canvas, hdr, BG_PANEL_HEADER)?;
    theme::draw_section_rule(canvas, hdr.x(), hdr.y() + 23, hdr.width() as i32)?;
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
        TEXT_PRIMARY,
        "BENCH PSU",
        hdr.x() + 9,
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
    let badge_w = if is_cc { 58u32 } else { 32u32 };
    let badge_r = Rect::new(hdr.x() + dock_w as i32 - 60 - badge_w as i32, hdr.y() + 4, badge_w, 16);
    theme::draw_panel_frame(
        canvas,
        badge_r,
        Color::RGBA(mode_col.r, mode_col.g, mode_col.b, 28),
        mode_col,
    )?;
    let (mw, _) = text_cache.measure(fonts, FontRole::MonoBold, 9, mode_lbl)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        9,
        mode_col,
        mode_lbl,
        badge_r.x() + (badge_w as i32 - mw as i32) / 2,
        badge_r.y() + 3,
        frame,
    )?;

    let pwr_btn = Rect::new(hdr.x() + dock_w as i32 - 54, hdr.y() + 3, 46, 18);
    let pwr_id = WidgetId::PsuPowerToggle;
    theme::draw_accent_button(
        canvas,
        pwr_btn,
        state.hovered_widget == Some(pwr_id),
        state.active_widget == Some(pwr_id),
        if enabled { ACCENT_GREEN } else { TEXT_MUTED },
        enabled,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        10,
        if enabled { TEXT_PRIMARY } else { TEXT_SECONDARY },
        if enabled { "ON" } else { "OFF" },
        pwr_btn.x() + if enabled { 15 } else { 12 },
        pwr_btn.y() + 3,
        frame,
    )?;
    hit_map.push(pwr_btn, pwr_id, WidgetAction::ToggleBenchPsuPower);

    // 3-column recessed LCD readout well: OUT V | OUT I | POWER
    let lcd = Rect::new(dock.x() + 9, dock.y() + 32, dock_w - 18, 38);
    theme::draw_panel_frame(canvas, lcd, BG_INPUT, BORDER_SUBTLE)?;
    let col_w = (lcd.width() / 3) as i32;
    let v_out_s = format_engineering(v_out, ParamUnit::Volts);
    let i_out_s = format_engineering(i_out, ParamUnit::Amps);
    let p_out_s = format_engineering(p_out, ParamUnit::Watts);
    let cells = [
        ("OUT V", v_out_s.as_str(), if enabled { ACCENT_CYAN } else { TEXT_MUTED }),
        ("OUT I", i_out_s.as_str(), if is_cc { ACCENT_AMBER } else if enabled { ACCENT_GREEN } else { TEXT_MUTED }),
        ("POWER", p_out_s.as_str(), if enabled && p_out > 0.01 { TEXT_PRIMARY } else { TEXT_MUTED }),
    ];
    for (i, (lbl, val, col)) in cells.iter().enumerate() {
        let cx = lcd.x() + i as i32 * col_w;
        if i > 0 {
            canvas.set_draw_color(BORDER_SUBTLE);
            canvas.draw_line((cx, lcd.y() + 6), (cx, lcd.y() + lcd.height() as i32 - 6))?;
        }
        let (lw, _) = text_cache.measure(fonts, FontRole::MonoRegular, 9, lbl)?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoRegular,
            9,
            TEXT_MUTED,
            lbl,
            cx + (col_w - lw as i32) / 2,
            lcd.y() + 5,
            frame,
        )?;
        let (vw, _) = text_cache.measure(fonts, FontRole::MonoBold, 11, val)?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            *col,
            val,
            cx + (col_w - vw as i32) / 2,
            lcd.y() + 19,
            frame,
        )?;
    }

    let rx = dock.x() + dock_w as i32 - 9;

    // Voltage setpoint row + [-] [+] buttons + cyan linear slider (0..200 V)
    let row1_y = dock.y() + 76;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        10,
        TEXT_SECONDARY,
        "Set Voltage",
        dock.x() + 10,
        row1_y + 2,
        frame,
    )?;
    let v_set_str = format_engineering(v_set, ParamUnit::Volts);
    let (vsw, _) = text_cache.measure(fonts, FontRole::MonoBold, 11, &v_set_str)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        11,
        if enabled { ACCENT_CYAN } else { TEXT_MUTED },
        &v_set_str,
        rx - 50 - vsw as i32,
        row1_y + 2,
        frame,
    )?;
    for (rect, id, lbl, act) in [
        (
            Rect::new(rx - 44, row1_y, 20, 17),
            WidgetId::PsuVoltMinus,
            "-",
            WidgetAction::StepBenchPsuVoltage(-1),
        ),
        (
            Rect::new(rx - 20, row1_y, 20, 17),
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
            rect.y() + 1,
            frame,
        )?;
        hit_map.push(rect, id, act);
    }

    let v_slider_rect = Rect::new(dock.x() + 10, row1_y + 20, dock_w - 20, 14);
    let v_frac = value_to_slider_frac(v_set, 0.0, PSU_MAX_VOLTS, SliderScale::Linear);
    render_horizontal_slider_accent(
        canvas,
        v_slider_rect,
        v_frac,
        state.hovered_widget == Some(WidgetId::PsuVoltSlider),
        state.dragging_value_slider
            .as_ref()
            .is_some_and(|s| s.target == ValueSliderTarget::PsuVoltage),
        ACCENT_CYAN,
        WidgetId::PsuVoltSlider,
        WidgetAction::StartValueSliderDrag(ValueSliderTarget::PsuVoltage),
        hit_map,
    )?;

    // Current limit row + [-] [+] buttons + green logarithmic slider (0.001..1000 A)
    let row2_y = dock.y() + 114;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        10,
        TEXT_SECONDARY,
        "I Limit",
        dock.x() + 10,
        row2_y + 2,
        frame,
    )?;
    let i_lim_str = format_engineering(i_lim, ParamUnit::Amps);
    let (ilw, _) = text_cache.measure(fonts, FontRole::MonoBold, 11, &i_lim_str)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        11,
        if is_cc {
            ACCENT_AMBER
        } else if enabled {
            ACCENT_GREEN
        } else {
            TEXT_MUTED
        },
        &i_lim_str,
        rx - 50 - ilw as i32,
        row2_y + 2,
        frame,
    )?;

    for (rect, id, lbl, act) in [
        (
            Rect::new(rx - 44, row2_y, 20, 17),
            WidgetId::PsuCurrMinus,
            "-",
            WidgetAction::StepBenchPsuCurrent(-1),
        ),
        (
            Rect::new(rx - 20, row2_y, 20, 17),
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
            rect.y() + 1,
            frame,
        )?;
        hit_map.push(rect, id, act);
    }

    let i_slider_rect = Rect::new(dock.x() + 10, row2_y + 20, dock_w - 20, 14);
    let i_frac = value_to_slider_frac(i_lim, PSU_MIN_AMPS, PSU_MAX_AMPS, SliderScale::Logarithmic);
    render_horizontal_slider_accent(
        canvas,
        i_slider_rect,
        i_frac,
        state.hovered_widget == Some(WidgetId::PsuCurrSlider),
        state.dragging_value_slider
            .as_ref()
            .is_some_and(|s| s.target == ValueSliderTarget::PsuCurrent),
        if is_cc { ACCENT_AMBER } else { ACCENT_GREEN },
        WidgetId::PsuCurrSlider,
        WidgetAction::StartValueSliderDrag(ValueSliderTarget::PsuCurrent),
        hit_map,
    )?;

    Ok(())
}
