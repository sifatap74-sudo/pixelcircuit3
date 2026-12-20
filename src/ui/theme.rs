use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::WindowCanvas;

pub const BG_CANVAS: Color = Color::RGBA(13, 17, 27, 255);
pub const BG_PANEL: Color = Color::RGBA(17, 24, 39, 255);
pub const BG_PANEL_HEADER: Color = Color::RGBA(13, 20, 34, 255);
pub const BG_SURFACE: Color = Color::RGBA(22, 31, 49, 255);
pub const BG_SURFACE_HOVER: Color = Color::RGBA(30, 42, 66, 255);
pub const BG_SURFACE_ACTIVE: Color = Color::RGBA(38, 54, 84, 255);
pub const BG_INPUT: Color = Color::RGBA(11, 16, 26, 255);
pub const BG_SELECTED: Color = Color::RGBA(20, 48, 82, 255);
pub const BG_SELECTED_HOVER: Color = Color::RGBA(28, 62, 105, 255);
pub const BG_DROPDOWN: Color = Color::RGBA(17, 24, 39, 252);

pub const BORDER_SUBTLE: Color = Color::RGBA(38, 50, 68, 255);
pub const BORDER_STRONG: Color = Color::RGBA(56, 74, 98, 255);
pub const BORDER_FOCUS: Color = Color::RGBA(57, 139, 255, 255);
pub const SPLITTER_HOVER: Color = Color::RGBA(0, 200, 232, 190);

pub const ACCENT_BLUE: Color = Color::RGBA(57, 139, 255, 255);
pub const ACCENT_CYAN: Color = Color::RGBA(0, 200, 232, 255);
pub const ACCENT_GREEN: Color = Color::RGBA(0, 201, 141, 255);
pub const ACCENT_AMBER: Color = Color::RGBA(245, 158, 11, 255);
pub const ACCENT_RED: Color = Color::RGBA(255, 80, 88, 255);

pub const TEXT_PRIMARY: Color = Color::RGBA(220, 229, 242, 255);
pub const TEXT_SECONDARY: Color = Color::RGBA(135, 150, 170, 255);
pub const TEXT_MUTED: Color = Color::RGBA(91, 107, 130, 255);

pub const GRID_MINOR: Color = Color::RGBA(21, 29, 45, 255);
pub const GRID_MAJOR: Color = Color::RGBA(33, 45, 68, 255);
pub const GRID_AXIS_X: Color = Color::RGBA(57, 139, 255, 110);
pub const GRID_AXIS_Y: Color = Color::RGBA(0, 201, 141, 110);

pub const TITLE_BAR_HEIGHT: i32 = 32;
pub const TOOLBAR_HEIGHT: i32 = 38;
pub const STATUS_BAR_HEIGHT: i32 = 24;
pub const PANEL_HEADER_HEIGHT: i32 = 30;
pub const SPLITTER_SIZE: i32 = 5;

pub fn fill_rect_color(canvas: &mut WindowCanvas, rect: Rect, color: Color) -> Result<(), String> {
    canvas.set_draw_color(color);
    canvas.fill_rect(rect)
}

pub fn draw_rect_color(canvas: &mut WindowCanvas, rect: Rect, color: Color) -> Result<(), String> {
    canvas.set_draw_color(color);
    canvas.draw_rect(rect)
}

pub fn draw_panel_frame(
    canvas: &mut WindowCanvas,
    rect: Rect,
    bg: Color,
    border: Color,
) -> Result<(), String> {
    fill_rect_color(canvas, rect, bg)?;
    draw_rect_color(canvas, rect, border)
}

pub fn draw_soft_shadow(
    canvas: &mut WindowCanvas,
    rect: Rect,
    dx: i32,
    dy: i32,
    alpha: u8,
) -> Result<(), String> {
    fill_rect_color(
        canvas,
        Rect::new(rect.x() + dx + 1, rect.y() + dy + 1, rect.width(), rect.height()),
        Color::RGBA(2, 5, 12, alpha / 2),
    )?;
    fill_rect_color(
        canvas,
        Rect::new(rect.x() + dx, rect.y() + dy, rect.width(), rect.height()),
        Color::RGBA(2, 5, 12, alpha),
    )
}

pub fn draw_group_well(canvas: &mut WindowCanvas, rect: Rect) -> Result<(), String> {
    draw_panel_frame(canvas, rect, BG_INPUT, BORDER_SUBTLE)
}

pub fn draw_section_rule(
    canvas: &mut WindowCanvas,
    x: i32,
    y: i32,
    width: i32,
) -> Result<(), String> {
    if width <= 0 {
        return Ok(());
    }
    canvas.set_draw_color(BORDER_SUBTLE);
    canvas.draw_line((x, y), (x + width, y))
}

pub fn draw_accent_button(
    canvas: &mut WindowCanvas,
    rect: Rect,
    hovered: bool,
    active: bool,
    accent: Color,
    solid_tint: bool,
) -> Result<(), String> {
    let bg = if solid_tint {
        let a = if active {
            115
        } else if hovered {
            88
        } else {
            60
        };
        Color::RGBA(accent.r, accent.g, accent.b, a)
    } else if active {
        Color::RGBA(accent.r, accent.g, accent.b, 56)
    } else if hovered {
        Color::RGBA(accent.r, accent.g, accent.b, 34)
    } else {
        BG_SURFACE
    };
    let border = if active || hovered || solid_tint {
        accent
    } else {
        Color::RGBA(accent.r, accent.g, accent.b, 145)
    };
    fill_rect_color(canvas, rect, bg)?;
    draw_rect_color(canvas, rect, border)?;
    if rect.width() > 4 && rect.height() > 4 {
        canvas.set_draw_color(Color::RGBA(255, 255, 255, if hovered { 34 } else { 20 }));
        canvas.draw_line(
            (rect.x() + 1, rect.y() + 1),
            (rect.x() + rect.width() as i32 - 2, rect.y() + 1),
        )?;
    }
    Ok(())
}

pub fn draw_control_box(
    canvas: &mut WindowCanvas,
    rect: Rect,
    hovered: bool,
    active: bool,
    selected: bool,
) -> Result<(), String> {
    let bg = if selected {
        if hovered {
            BG_SELECTED_HOVER
        } else {
            BG_SELECTED
        }
    } else if active {
        BG_SURFACE_ACTIVE
    } else if hovered {
        BG_SURFACE_HOVER
    } else {
        BG_SURFACE
    };

    let border = if selected {
        ACCENT_BLUE
    } else if hovered || active {
        BORDER_STRONG
    } else {
        BORDER_SUBTLE
    };

    fill_rect_color(canvas, rect, bg)?;
    draw_rect_color(canvas, rect, border)?;

    // Subtle 1px top inner highlight gives controls depth without visual noise.
    if rect.width() > 4 && rect.height() > 4 {
        let highlight = if selected {
            Color::RGBA(125, 211, 252, 65)
        } else {
            Color::RGBA(255, 255, 255, 18)
        };
        canvas.set_draw_color(highlight);
        canvas.draw_line(
            (rect.x() + 1, rect.y() + 1),
            (rect.x() + rect.width() as i32 - 2, rect.y() + 1),
        )?;
        canvas.set_draw_color(Color::RGBA(0, 0, 0, 42));
        canvas.draw_line(
            (rect.x() + 1, rect.y() + rect.height() as i32 - 2),
            (rect.x() + rect.width() as i32 - 2, rect.y() + rect.height() as i32 - 2),
        )?;
    }

    Ok(())
}
