use std::collections::HashSet;

use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::electrical::{
    clamp_size_scale, size_scale_bounds, ComponentCategory, SimSupportLevel,
};
use pixelcircuit::core::variants::{
    resolve_component_footprint, resolve_variant, resolve_variant_index, variants_for_def,
};
use sdl2::rect::{Point, Rect};
use sdl2::render::WindowCanvas;

use crate::app::state::{AppState, WidgetId};
use crate::render::sprites::SpriteCache;
use crate::render::text_cache::{FontBank, FontRole, TextCache};
use crate::ui::hit_map::{HitMap, WidgetAction};
use crate::ui::theme::{
    self, ACCENT_BLUE, ACCENT_CYAN, ACCENT_GREEN, ACCENT_AMBER, BG_INPUT, BG_PANEL,
    BG_PANEL_HEADER, BG_SELECTED, BG_SURFACE, BG_SURFACE_HOVER, BORDER_FOCUS, BORDER_STRONG,
    BORDER_SUBTLE, PANEL_HEADER_HEIGHT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

pub fn library_list_rect(panel_rect: Rect) -> Rect {
    let search_y = panel_rect.y() + PANEL_HEADER_HEIGHT + 8;
    let size_y = search_y + 28 + 6;
    let list_top = size_y + 56 + 8;
    Rect::new(
        panel_rect.x() + 1,
        list_top,
        panel_rect.width().saturating_sub(2),
        (panel_rect.y() + panel_rect.height() as i32 - list_top - 2).max(10) as u32,
    )
}

pub fn library_content_height(
    catalog: &ComponentCatalog,
    query: &str,
    collapsed: &HashSet<ComponentCategory>,
) -> i32 {
    let query = query.trim();
    let filtering = !query.is_empty();
    let mut h = 0i32;
    for &cat in ComponentCategory::ALL.iter() {
        let items = catalog.search(query, Some(cat));
        if items.is_empty() {
            continue;
        }
        h += 26;
        if !filtering && collapsed.contains(&cat) {
            continue;
        }
        h += (items.len() as i32) * 54 + 4;
    }
    h
}

pub fn library_max_scroll(
    panel_rect: Rect,
    catalog: &ComponentCatalog,
    query: &str,
    collapsed: &HashSet<ComponentCategory>,
) -> i32 {
    let list_h = library_list_rect(panel_rect).height() as i32;
    let content_h = library_content_height(catalog, query, collapsed);
    (content_h - list_h + 8).max(0)
}

pub fn library_scrollbar_geometry(
    list_rect: Rect,
    content_h: i32,
    scroll: i32,
) -> Option<(Rect, Rect)> {
    let view_h = list_rect.height() as i32;
    let total_h = content_h + 8;
    if total_h <= view_h || view_h < 24 {
        return None;
    }
    let track_rect = Rect::new(
        list_rect.x() + list_rect.width() as i32 - 10,
        list_rect.y() + 2,
        8,
        (view_h - 4).max(12) as u32,
    );
    let track_h = track_rect.height() as i32;
    let max_scroll = (total_h - view_h).max(1);
    let thumb_h = ((view_h as f32 / total_h as f32) * track_h as f32)
        .round()
        .clamp(24.0, track_h as f32) as i32;
    let travel = (track_h - thumb_h).max(0);
    let frac = (scroll.clamp(0, max_scroll) as f32) / max_scroll as f32;
    let thumb_y = track_rect.y() + (travel as f32 * frac).round() as i32;
    let thumb_rect = Rect::new(track_rect.x() + 1, thumb_y, 6, thumb_h as u32);
    Some((track_rect, thumb_rect))
}

#[allow(clippy::too_many_arguments)]
pub fn render_library_panel(
    canvas: &mut WindowCanvas,
    panel_rect: Rect,
    catalog: &ComponentCatalog,
    state: &AppState,
    hit_map: &mut HitMap,
    sprites: &mut SpriteCache<'_>,
    fonts: &mut FontBank<'_>,
    text_cache: &mut TextCache<'_>,
    frame: u64,
) -> Result<(), String> {
    if !state.drawer_open || panel_rect.width() == 0 {
        return Ok(());
    }

    theme::draw_panel_frame(canvas, panel_rect, BG_PANEL, BORDER_SUBTLE)?;

    let header_rect = Rect::new(
        panel_rect.x(),
        panel_rect.y(),
        panel_rect.width(),
        PANEL_HEADER_HEIGHT as u32,
    );
    theme::fill_rect_color(canvas, header_rect, BG_PANEL_HEADER)?;
    canvas.set_draw_color(BORDER_SUBTLE);
    canvas.draw_line(
        Point::new(header_rect.x(), header_rect.y() + PANEL_HEADER_HEIGHT - 1),
        Point::new(
            header_rect.x() + header_rect.width() as i32,
            header_rect.y() + PANEL_HEADER_HEIGHT - 1,
        ),
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiBold,
        11,
        TEXT_SECONDARY,
        "COMPONENTS",
        header_rect.x() + 12,
        header_rect.y() + 8,
        frame,
    )?;

    // Collapse drawer button in header
    let close_rect = Rect::new(
        header_rect.x() + header_rect.width() as i32 - 30,
        header_rect.y() + 4,
        22,
        22,
    );
    let close_id = WidgetId::DrawerToggle;
    theme::draw_control_box(
        canvas,
        close_rect,
        state.hovered_widget == Some(close_id),
        state.active_widget == Some(close_id),
        false,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        11,
        TEXT_SECONDARY,
        "<<",
        close_rect.x() + 3,
        close_rect.y() + 4,
        frame,
    )?;
    hit_map.push(close_rect, close_id, WidgetAction::ToggleDrawer);

    let count_badge = format!("{} parts", catalog.all().len());
    let (cw, _) = text_cache.measure(fonts, FontRole::MonoRegular, 10, &count_badge)?;
    let badge_w = cw + 12;
    let badge_r = Rect::new(close_rect.x() - badge_w as i32 - 6, header_rect.y() + 6, badge_w, 18);
    theme::draw_panel_frame(canvas, badge_r, BG_INPUT, BORDER_SUBTLE)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoRegular,
        10,
        TEXT_SECONDARY,
        &count_badge,
        badge_r.x() + 6,
        badge_r.y() + 3,
        frame,
    )?;

    let search_rect = Rect::new(
        panel_rect.x() + 10,
        panel_rect.y() + PANEL_HEADER_HEIGHT + 8,
        panel_rect.width().saturating_sub(20),
        28,
    );
    let search_border = if state.search_focused {
        BORDER_FOCUS
    } else if state.hovered_widget == Some(WidgetId::SearchBox) {
        BORDER_STRONG
    } else {
        BORDER_SUBTLE
    };
    theme::draw_panel_frame(canvas, search_rect, BG_INPUT, search_border)?;
    hit_map.push(search_rect, WidgetId::SearchBox, WidgetAction::FocusSearch);

    if state.search_query.is_empty() {
        let placeholder = if state.search_focused {
            "Type to filter..."
        } else {
            "Search or drag parts..."
        };
        text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            12,
            TEXT_MUTED,
            placeholder,
            search_rect.x() + 9,
            search_rect.y() + 7,
            frame,
        )?;
    } else {
        let (tw, _) = text_cache.draw(
            canvas,
            fonts,
            FontRole::UiRegular,
            12,
            TEXT_PRIMARY,
            &state.search_query,
            search_rect.x() + 9,
            search_rect.y() + 7,
            frame,
        )?;
        if state.search_focused && (frame / 30) % 2 == 0 {
            canvas.set_draw_color(ACCENT_BLUE);
            let cx = (search_rect.x() + 10 + tw as i32)
                .min(search_rect.x() + search_rect.width() as i32 - 26);
            canvas.draw_line(
                Point::new(cx, search_rect.y() + 6),
                Point::new(cx, search_rect.y() + 21),
            )?;
        }

        let clear_rect = Rect::new(
            search_rect.x() + search_rect.width() as i32 - 22,
            search_rect.y() + 4,
            18,
            20,
        );
        let c_id = WidgetId::SearchClear;
        if state.hovered_widget == Some(c_id) {
            theme::fill_rect_color(canvas, clear_rect, BG_SURFACE_HOVER)?;
        }
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            TEXT_SECONDARY,
            "x",
            clear_rect.x() + 6,
            clear_rect.y() + 3,
            frame,
        )?;
        hit_map.push(clear_rect, c_id, WidgetAction::ClearSearch);
    }

    // Placement package / variant selector bar
    let active_def_id = state.placement_def_id.unwrap_or(state.selected_catalog_id);
    let active_def = catalog.by_id(active_def_id);
    let variants = variants_for_def(active_def_id);
    let size_bounds = active_def.and_then(|def| {
        size_scale_bounds(def.electrical.model, def.footprint.pins.len())
    });
    let active_variant_idx =
        resolve_variant_index(active_def_id, state.placement_variant_idx, state.placement_size_scale);
    let active_variant = resolve_variant(
        active_def_id,
        state.placement_variant_idx,
        state.placement_size_scale,
    );
    let effective_scale = active_def.map_or(1.0, |def| {
        let base_s = active_variant.map_or(state.placement_size_scale, |v| v.size_scale);
        clamp_size_scale(def.electrical.model, def.footprint.pins.len(), base_s)
    });

    let size_rect = Rect::new(
        panel_rect.x() + 10,
        search_rect.y() + search_rect.height() as i32 + 6,
        panel_rect.width().saturating_sub(20),
        56,
    );
    theme::draw_panel_frame(canvas, size_rect, BG_SURFACE, BORDER_SUBTLE)?;
    let header_title = if !variants.is_empty() {
        "Package / Variant"
    } else {
        "Package"
    };
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        11,
        TEXT_SECONDARY,
        header_title,
        size_rect.x() + 8,
        size_rect.y() + 5,
        frame,
    )?;
    let resolved_preview = active_def.map(|def| {
        resolve_component_footprint(
            def.id,
            def.footprint,
            active_variant_idx,
            effective_scale,
        )
    });
    let (badge_lbl, badge_col, sub_lbl) = if let Some(v) = active_variant {
        let h_cnt = resolved_preview.as_ref().map_or(0, |r| r.hole_count());
        let d = v.dimensions_mm;
        (
            format!("{} ({}h)", v.code, h_cnt),
            ACCENT_CYAN,
            format!("{:.1}x{:.1}x{:.1}mm | {}", d.body_length_mm, d.body_width_mm, d.body_height_mm, v.label),
        )
    } else if size_bounds.is_some() {
        let h_cnt = resolved_preview.as_ref().map_or(0, |r| r.hole_count());
        (
            format!("{effective_scale:.2}x ({}h)", h_cnt),
            ACCENT_CYAN,
            resolved_preview.as_ref().map_or_else(
                || format!("Scaled footprint ({effective_scale:.2}x)"),
                |r| r.dimensions_mm.summary_mm(),
            ),
        )
    } else {
        (
            resolved_preview
                .as_ref()
                .map_or("Fixed".to_string(), |r| format!("Fixed ({}h)", r.hole_count())),
            TEXT_MUTED,
            resolved_preview.as_ref().map_or_else(
                || active_def.map_or("Standard datasheet package".to_string(), |d| {
                    d.datasheet.identity.part_number.to_string()
                }),
                |r| r.dimensions_mm.summary_mm(),
            ),
        )
    };
    let (slw, _) = text_cache.measure(fonts, FontRole::MonoBold, 10, &badge_lbl)?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::MonoBold,
        10,
        badge_col,
        &badge_lbl,
        size_rect.x() + size_rect.width() as i32 - slw as i32 - 8,
        size_rect.y() + 6,
        frame,
    )?;
    text_cache.draw(
        canvas,
        fonts,
        FontRole::UiRegular,
        10,
        TEXT_MUTED,
        &sub_lbl,
        size_rect.x() + 8,
        size_rect.y() + 20,
        frame,
    )?;

    let btn_y = size_rect.y() + 34;
    let minus_r = Rect::new(size_rect.x() + 8, btn_y, 20, 18);
    let plus_r = Rect::new(size_rect.x() + size_rect.width() as i32 - 28, btn_y, 20, 18);
    let track_x = minus_r.x() + minus_r.width() as i32 + 6;
    let track_w = (plus_r.x() - 6 - track_x).max(20) as u32;
    let slider_hit_r = Rect::new(track_x, btn_y, track_w, 18);
    let track_r = Rect::new(track_x, btn_y + 6, track_w, 6);

    let can_step = !variants.is_empty() || size_bounds.is_some();
    if can_step {
        theme::draw_control_box(
            canvas,
            minus_r,
            state.hovered_widget == Some(WidgetId::PlacementSizeStep(-1)),
            state.active_widget == Some(WidgetId::PlacementSizeStep(-1)),
            false,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            TEXT_PRIMARY,
            "<",
            minus_r.x() + 6,
            minus_r.y() + 2,
            frame,
        )?;
        hit_map.push(
            minus_r,
            WidgetId::PlacementSizeStep(-1),
            WidgetAction::StepPlacementSize(-1),
        );

        theme::draw_control_box(
            canvas,
            plus_r,
            state.hovered_widget == Some(WidgetId::PlacementSizeStep(1)),
            state.active_widget == Some(WidgetId::PlacementSizeStep(1)),
            false,
        )?;
        text_cache.draw(
            canvas,
            fonts,
            FontRole::MonoBold,
            11,
            TEXT_PRIMARY,
            ">",
            plus_r.x() + 6,
            plus_r.y() + 2,
            frame,
        )?;
        hit_map.push(
            plus_r,
            WidgetId::PlacementSizeStep(1),
            WidgetAction::StepPlacementSize(1),
        );

        theme::draw_panel_frame(canvas, track_r, BG_INPUT, BORDER_SUBTLE)?;
        let frac = if let (Some(vi), true) = (active_variant_idx, variants.len() > 1) {
            (vi as f32 / (variants.len() - 1) as f32).clamp(0.0, 1.0)
        } else if let Some((min_s, max_s)) = size_bounds {
            ((effective_scale - min_s) / (max_s - min_s).max(0.01)).clamp(0.0, 1.0)
        } else {
            0.5
        };
        let fill_w = ((track_w as f32) * frac).round() as u32;
        if fill_w > 0 {
            theme::fill_rect_color(
                canvas,
                Rect::new(track_r.x(), track_r.y(), fill_w, track_r.height()),
                ACCENT_CYAN,
            )?;
        }
        let knob_x = track_r.x() + (fill_w as i32).clamp(3, track_w as i32 - 3) - 4;
        let knob_r = Rect::new(knob_x, btn_y + 2, 9, 14);
        theme::draw_panel_frame(
            canvas,
            knob_r,
            if state.hovered_widget == Some(WidgetId::PlacementSizeSlider) {
                ACCENT_CYAN
            } else {
                TEXT_PRIMARY
            },
            BORDER_STRONG,
        )?;
        hit_map.push(
            slider_hit_r,
            WidgetId::PlacementSizeSlider,
            WidgetAction::StartSizeSliderDrag(false),
        );
    } else {
        theme::draw_panel_frame(canvas, minus_r, BG_INPUT, BORDER_SUBTLE)?;
        theme::draw_panel_frame(canvas, plus_r, BG_INPUT, BORDER_SUBTLE)?;
        theme::draw_panel_frame(canvas, track_r, BG_INPUT, BORDER_SUBTLE)?;
    }

    let list_rect = library_list_rect(panel_rect);
    let query = state.search_query.trim();
    let filtering = !query.is_empty();
    let content_h = library_content_height(catalog, query, &state.collapsed_categories);
    let max_scroll = (content_h - list_rect.height() as i32 + 8).max(0);
    let scroll = state.library_scroll.clamp(0, max_scroll);
    let scrollbar = library_scrollbar_geometry(list_rect, content_h, scroll);
    let right_gutter = if scrollbar.is_some() { 12 } else { 0 };

    canvas.set_clip_rect(Some(list_rect));
    let mut y = list_rect.y() - scroll;

    for (cat_idx, &cat) in ComponentCategory::ALL.iter().enumerate() {
        let items = catalog.search(query, Some(cat));
        if items.is_empty() {
            continue;
        }

        let collapsed = !filtering && state.collapsed_categories.contains(&cat);
        let cat_rect = Rect::new(
            list_rect.x() + 8,
            y,
            list_rect.width().saturating_sub(16 + right_gutter),
            24,
        );
        let cat_id = WidgetId::CategoryHeader(cat_idx);
        let cat_hover = state.hovered_widget == Some(cat_id);
        if cat_rect.y() + 24 >= list_rect.y()
            && cat_rect.y() <= list_rect.y() + list_rect.height() as i32
        {
            theme::fill_rect_color(
                canvas,
                cat_rect,
                if cat_hover { BG_SURFACE } else { BG_PANEL_HEADER },
            )?;
            theme::draw_section_rule(
                canvas,
                cat_rect.x(),
                cat_rect.y() + cat_rect.height() as i32 - 1,
                cat_rect.width() as i32,
            )?;
            let chevron = if collapsed { "+" } else { "-" };
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoBold,
                11,
                if cat_hover { ACCENT_CYAN } else { TEXT_MUTED },
                chevron,
                cat_rect.x() + 6,
                cat_rect.y() + 5,
                frame,
            )?;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::UiBold,
                11,
                if cat_hover { TEXT_PRIMARY } else { TEXT_SECONDARY },
                cat.label(),
                cat_rect.x() + 20,
                cat_rect.y() + 5,
                frame,
            )?;
            let c_str = format!("{}", items.len());
            let (cw, _) = text_cache.measure(fonts, FontRole::MonoRegular, 10, &c_str)?;
            let pill_w = cw + 10;
            let pill_r = Rect::new(
                cat_rect.x() + cat_rect.width() as i32 - pill_w as i32 - 4,
                cat_rect.y() + 4,
                pill_w,
                16,
            );
            theme::draw_panel_frame(canvas, pill_r, BG_INPUT, BORDER_SUBTLE)?;
            text_cache.draw(
                canvas,
                fonts,
                FontRole::MonoRegular,
                10,
                TEXT_MUTED,
                &c_str,
                pill_r.x() + 5,
                pill_r.y() + 2,
                frame,
            )?;
            if let Some(clipped) = cat_rect.intersection(list_rect) {
                hit_map.push(clipped, cat_id, WidgetAction::ToggleCategory(cat_idx));
            }
        }
        y += 26;

        if collapsed {
            continue;
        }

        for def in items {
            let global_idx = catalog
                .all()
                .iter()
                .position(|d| d.id == def.id)
                .unwrap_or(0);
            let row_rect = Rect::new(
                list_rect.x() + 10,
                y,
                list_rect.width().saturating_sub(20 + right_gutter),
                50,
            );

            if row_rect.y() + 50 >= list_rect.y()
                && row_rect.y() <= list_rect.y() + list_rect.height() as i32
            {
                let item_id = WidgetId::CatalogItem(global_idx);
                let placing = state.placement_def_id == Some(def.id)
                    || state.catalog_drag == Some(def.id);
                let selected = placing || state.selected_catalog_id == def.id;
                let hovered = state.hovered_widget == Some(item_id);
                let bg = if placing {
                    BG_SELECTED
                } else if hovered {
                    BG_SURFACE_HOVER
                } else {
                    BG_SURFACE
                };
                let border = if placing {
                    ACCENT_CYAN
                } else if selected {
                    ACCENT_BLUE
                } else if hovered {
                    BORDER_STRONG
                } else {
                    BORDER_SUBTLE
                };
                theme::draw_panel_frame(canvas, row_rect, bg, border)?;
                if placing || selected {
                    theme::fill_rect_color(
                        canvas,
                        Rect::new(row_rect.x(), row_rect.y() + 1, 3, row_rect.height().saturating_sub(2)),
                        if placing { ACCENT_CYAN } else { ACCENT_BLUE },
                    )?;
                }

                // Isometric miniature illustration badge (enlarged for clear identification)
                let icon_box = Rect::new(row_rect.x() + 6, row_rect.y() + 5, 54, 40);
                theme::draw_panel_frame(
                    canvas,
                    icon_box,
                    BG_INPUT,
                    if placing {
                        ACCENT_CYAN
                    } else if hovered {
                        BORDER_STRONG
                    } else {
                        BORDER_SUBTLE
                    },
                )?;
                sprites.draw_catalog_icon(canvas, def, icon_box)?;

                text_cache.draw(
                    canvas,
                    fonts,
                    if placing {
                        FontRole::UiBold
                    } else {
                        FontRole::UiRegular
                    },
                    12,
                    TEXT_PRIMARY,
                    def.name,
                    row_rect.x() + 66,
                    row_rect.y() + 8,
                    frame,
                )?;

                let (tag, tag_col) = if def.category == ComponentCategory::Breadboards {
                    ("BOARD", ACCENT_CYAN)
                } else {
                    match def.electrical.model.support_level() {
                        SimSupportLevel::Full => ("SIM", ACCENT_GREEN),
                        SimSupportLevel::Simplified => ("SIMPL", ACCENT_AMBER),
                        SimSupportLevel::Unsupported => ("UNSUP", TEXT_MUTED),
                    }
                };
                let meta = format!(
                    "{}  |  {}P  |  {}",
                    def.short_code,
                    def.footprint.pins.len(),
                    tag
                );
                text_cache.draw(
                    canvas,
                    fonts,
                    FontRole::MonoRegular,
                    10,
                    if placing { ACCENT_CYAN } else { tag_col },
                    &meta,
                    row_rect.x() + 66,
                    row_rect.y() + 26,
                    frame,
                )?;

                if let Some(clipped) = row_rect.intersection(list_rect) {
                    hit_map.push(clipped, item_id, WidgetAction::StartCatalogDrag(global_idx));
                }
            }
            y += 54;
        }
        y += 4;
    }

    if let Some((track_rect, thumb_rect)) = scrollbar {
        theme::draw_panel_frame(canvas, track_rect, BG_INPUT, BORDER_SUBTLE)?;
        let sb_active = state.dragging_library_scroll.is_some()
            || state.hovered_widget == Some(WidgetId::LibraryScrollbar);
        theme::fill_rect_color(
            canvas,
            thumb_rect,
            if sb_active { ACCENT_CYAN } else { BORDER_STRONG },
        )?;
        hit_map.push(
            track_rect,
            WidgetId::LibraryScrollbar,
            WidgetAction::StartLibraryScrollDrag,
        );
    }

    canvas.set_clip_rect(None);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_scroll_reaches_bottom_when_all_categories_expanded() {
        let catalog = ComponentCatalog::new();
        let collapsed = HashSet::new();
        let panel_rect = Rect::new(0, 70, 268, 700);
        let list_rect = library_list_rect(panel_rect);

        let content_h = library_content_height(&catalog, "", &collapsed);
        // Expanded catalog exceeds the old hardcoded 1400px cap.
        assert!(
            content_h > 1400,
            "Expected content height > 1400, got {content_h}"
        );

        let max_scroll = library_max_scroll(panel_rect, &catalog, "", &collapsed);
        assert!(max_scroll > 0);

        // At max_scroll, the bottom of the final component row lands inside the viewport.
        let final_row_bottom = list_rect.y() - max_scroll + content_h - 4;
        assert!(
            final_row_bottom <= list_rect.y() + list_rect.height() as i32,
            "Last catalog item clipped at bottom: {final_row_bottom} > {}",
            list_rect.y() + list_rect.height() as i32
        );

        let (track, thumb) =
            library_scrollbar_geometry(list_rect, content_h, max_scroll).expect("scrollbar shown");
        assert_eq!(
            thumb.y() + thumb.height() as i32,
            track.y() + track.height() as i32
        );
    }
}
