use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::WindowCanvas;

use crate::app::state::WidgetId;
use crate::ui::hit_map::{HitMap, WidgetAction};
use crate::ui::theme::{
    self, ACCENT_CYAN, BG_INPUT, BORDER_STRONG, BORDER_SUBTLE, TEXT_PRIMARY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderScale {
    Linear,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueSliderTarget {
    PsuVoltage,
    PsuCurrent,
    CompParam(usize),
}

pub fn param_slider_scale(key: &str, min_val: f64, max_val: f64) -> SliderScale {
    if min_val > 0.0
        && max_val > min_val
        && (max_val / min_val >= 25.0
            || matches!(
                key,
                "resistance"
                    | "capacitance"
                    | "inductance"
                    | "freq_hz"
                    | "i_limit"
                    | "r_winding"
                    | "r_internal"
                    | "esr"
            ))
    {
        SliderScale::Logarithmic
    } else {
        SliderScale::Linear
    }
}

pub fn value_to_slider_frac(val: f64, min_val: f64, max_val: f64, scale: SliderScale) -> f32 {
    if max_val <= min_val {
        return 0.0;
    }
    let clamped = val.clamp(min_val, max_val);
    let frac = match scale {
        SliderScale::Linear => (clamped - min_val) / (max_val - min_val),
        SliderScale::Logarithmic => {
            if min_val <= 0.0 {
                (clamped - min_val) / (max_val - min_val)
            } else {
                let lo = min_val.ln();
                let hi = max_val.ln();
                (clamped.ln() - lo) / (hi - lo).max(1e-9)
            }
        }
    };
    (frac as f32).clamp(0.0, 1.0)
}

pub fn slider_frac_to_value(frac: f32, min_val: f64, max_val: f64, scale: SliderScale) -> f64 {
    if max_val <= min_val {
        return min_val;
    }
    let f = (frac as f64).clamp(0.0, 1.0);
    let raw = match scale {
        SliderScale::Linear => min_val + f * (max_val - min_val),
        SliderScale::Logarithmic => {
            if min_val <= 0.0 {
                min_val + f * (max_val - min_val)
            } else {
                let lo = min_val.ln();
                let hi = max_val.ln();
                (lo + f * (hi - lo)).exp()
            }
        }
    };
    round_clean(raw.clamp(min_val, max_val))
}

pub fn smart_step_value(
    cur: f64,
    dir: i32,
    min_val: f64,
    max_val: f64,
    scale: SliderScale,
) -> f64 {
    if dir == 0 || max_val <= min_val {
        return cur.clamp(min_val, max_val);
    }
    let step = match scale {
        SliderScale::Logarithmic => {
            let base = cur.abs().max(min_val.abs()).max(1e-12);
            let mag = 10.0_f64.powi(base.log10().floor() as i32);
            let s = (mag * 0.1).max(min_val * 0.1);
            if dir < 0 && (cur - min_val) <= s * 1.05 && base <= mag * 1.05 {
                (mag * 0.01).max(1e-12)
            } else {
                s
            }
        }
        SliderScale::Linear => {
            let span = max_val - min_val;
            if span >= 150.0 {
                if cur >= 50.0 || (cur >= 49.0 && dir > 0) {
                    5.0
                } else if cur >= 10.0 || (cur >= 9.5 && dir > 0) {
                    1.0
                } else {
                    0.5
                }
            } else {
                (span / 40.0).max(1e-6)
            }
        }
    };
    round_clean((cur + dir as f64 * step).clamp(min_val, max_val))
}

fn round_clean(v: f64) -> f64 {
    if v == 0.0 || !v.is_finite() {
        return 0.0;
    }
    let mag = v.abs().log10().floor();
    let factor = 10.0_f64.powi(3 - mag as i32);
    (v * factor).round() / factor
}

#[allow(clippy::too_many_arguments)]
pub fn render_horizontal_slider(
    canvas: &mut WindowCanvas,
    hit_rect: Rect,
    frac: f32,
    hovered: bool,
    active: bool,
    widget_id: WidgetId,
    action: WidgetAction,
    hit_map: &mut HitMap,
) -> Result<(), String> {
    render_horizontal_slider_accent(
        canvas,
        hit_rect,
        frac,
        hovered,
        active,
        ACCENT_CYAN,
        widget_id,
        action,
        hit_map,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_horizontal_slider_accent(
    canvas: &mut WindowCanvas,
    hit_rect: Rect,
    frac: f32,
    hovered: bool,
    active: bool,
    accent: Color,
    widget_id: WidgetId,
    action: WidgetAction,
    hit_map: &mut HitMap,
) -> Result<(), String> {
    let track_h = 4u32;
    let track_y = hit_rect.y() + (hit_rect.height() as i32 - track_h as i32) / 2;
    let track_r = Rect::new(hit_rect.x(), track_y, hit_rect.width().max(12), track_h);
    theme::draw_panel_frame(canvas, track_r, BG_INPUT, BORDER_SUBTLE)?;

    let f = frac.clamp(0.0, 1.0);
    let fill_w = ((track_r.width() as f32) * f).round() as u32;
    if fill_w > 0 {
        let fill_col = if active {
            Color::RGB(
                accent.r.saturating_add(30),
                accent.g.saturating_add(30),
                accent.b.saturating_add(30),
            )
        } else {
            accent
        };
        theme::fill_rect_color(
            canvas,
            Rect::new(track_r.x(), track_r.y(), fill_w, track_r.height()),
            fill_col,
        )?;
    }

    let knob_w = 10i32;
    let knob_h = hit_rect.height().clamp(12, 14);
    let knob_x = track_r.x()
        + ((track_r.width() as i32 - knob_w).max(0) as f32 * f).round() as i32;
    let knob_y = hit_rect.y() + (hit_rect.height() as i32 - knob_h as i32) / 2;
    let knob_r = Rect::new(knob_x, knob_y, knob_w as u32, knob_h);
    let knob_fill = if hovered || active {
        accent
    } else {
        Color::RGBA(
            (accent.r as u16 + 70).min(255) as u8,
            (accent.g as u16 + 70).min(255) as u8,
            (accent.b as u16 + 70).min(255) as u8,
            255,
        )
    };
    theme::draw_panel_frame(
        canvas,
        knob_r,
        knob_fill,
        if hovered || active { TEXT_PRIMARY } else { BORDER_STRONG },
    )?;
    // Subtle inner highlight stripe for instrument-grade knob contrast.
    if knob_h >= 6 {
        canvas.set_draw_color(Color::RGBA(255, 255, 255, if active { 140 } else { 70 }));
        canvas.draw_line(
            (knob_r.x() + 2, knob_r.y() + 2),
            (knob_r.x() + knob_w - 3, knob_r.y() + 2),
        )?;
    }

    hit_map.push(hit_rect, widget_id, action);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logarithmic_and_linear_sliders_map_endpoints_and_midpoint() {
        let mid_a = slider_frac_to_value(0.5, 0.001, 1000.0, SliderScale::Logarithmic);
        assert!((mid_a - 1.0).abs() < 1e-3, "log midpoint of 0.001..1000 should be ~1.0, got {mid_a}");
        let back_f = value_to_slider_frac(1.0, 0.001, 1000.0, SliderScale::Logarithmic);
        assert!((back_f - 0.5).abs() < 1e-4);

        let min_a = slider_frac_to_value(0.0, 0.001, 1000.0, SliderScale::Logarithmic);
        let max_a = slider_frac_to_value(1.0, 0.001, 1000.0, SliderScale::Logarithmic);
        assert!((min_a - 0.001).abs() < 1e-9);
        assert!((max_a - 1000.0).abs() < 1e-6);

        let mid_v = slider_frac_to_value(0.5, 0.0, 200.0, SliderScale::Linear);
        assert!((mid_v - 100.0).abs() < 1e-6);
    }
}
