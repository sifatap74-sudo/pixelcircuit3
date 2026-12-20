use std::collections::{hash_map::Entry, HashMap};

use pixelcircuit::core::breadboard::{BreadboardKind, BreadboardLayout, RailPolarity};
use pixelcircuit::core::catalog::ComponentDef;
use pixelcircuit::core::coord::{GridPos, GridSize, Rotation};
use pixelcircuit::core::electrical::{ElectricalModelKind, GateKind, TransducerKind};
use pixelcircuit::core::geometry::{GridBoundsF, PinId, GRID_PITCH_MM};
use pixelcircuit::core::variants::{
    default_variant_index, resolve_component_footprint, resolve_variant, resolve_variant_index,
    SemiconductorPackage,
};
use pixelcircuit::sim::dc::ComponentDcReading;
use sdl2::pixels::PixelFormatEnum;
use sdl2::rect::Rect;
use sdl2::render::{Texture, TextureCreator, TextureQuery, WindowCanvas};
use sdl2::surface::Surface;
use sdl2::video::WindowContext;

use crate::render::iso::IsoCamera;

const SPRITE_HALF_W: i32 = 20;
const SPRITE_HALF_H: i32 = 10;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpriteKey {
    pub def_id: &'static str,
    pub rotation: Rotation,
    pub pkg_idx: u8,
    pub variant: u32,
    pub scale_q: u16,
    pub fault_state: u8,
}

pub struct CachedSprite<'tex> {
    pub texture: Texture<'tex>,
    pub width: u32,
    pub height: u32,
    pub anchor_x: i32,
    pub anchor_y: i32,
}

pub struct SpriteCache<'tex> {
    creator: &'tex TextureCreator<WindowContext>,
    sprites: HashMap<SpriteKey, CachedSprite<'tex>>,
}

impl<'tex> SpriteCache<'tex> {
    pub fn new(creator: &'tex TextureCreator<WindowContext>) -> Self {
        Self {
            creator,
            sprites: HashMap::with_capacity(96),
        }
    }

    pub fn draw_breadboard(
        &mut self,
        canvas: &mut WindowCanvas,
        kind: BreadboardKind,
        origin: GridPos,
        rotation: Rotation,
        viewport: Rect,
        camera: &IsoCamera,
        alpha: u8,
    ) -> Result<(), String> {
        let key = SpriteKey {
            def_id: kind.def_id(),
            rotation,
            pkg_idx: 0,
            variant: 0,
            scale_q: 100,
            fault_state: 0,
        };
        let sprite = match self.sprites.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let built = build_breadboard_sprite(self.creator, kind, rotation)?;
                entry.insert(built)
            }
        };
        sprite.texture.set_alpha_mod(alpha);
        blit_sprite_at(canvas, sprite, origin, viewport, camera)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_component(
        &mut self,
        canvas: &mut WindowCanvas,
        def: &ComponentDef,
        origin: GridPos,
        rotation: Rotation,
        variant_index: Option<usize>,
        size_scale: f32,
        variant: u32,
        fault_state: u8,
        viewport: Rect,
        camera: &IsoCamera,
        alpha: u8,
    ) -> Result<(), String> {
        let scale_q = ((size_scale * 100.0).round() as i32).clamp(25, 300) as u16;
        let pkg_idx = resolve_variant_index(def.id, variant_index, size_scale).unwrap_or(0) as u8;
        let key = SpriteKey {
            def_id: def.id,
            rotation,
            pkg_idx,
            variant,
            scale_q,
            fault_state,
        };
        let sprite = match self.sprites.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let built = build_component_sprite(
                    self.creator,
                    def,
                    rotation,
                    variant_index,
                    size_scale,
                    variant,
                    fault_state,
                )?;
                entry.insert(built)
            }
        };
        sprite.texture.set_alpha_mod(alpha);
        blit_sprite_at(canvas, sprite, origin, viewport, camera)
    }

    /// Renders a scaled miniature isometric preview of any catalog part or breadboard inside `dst_rect`.
    pub fn draw_catalog_icon(
        &mut self,
        canvas: &mut WindowCanvas,
        def: &ComponentDef,
        dst_rect: Rect,
    ) -> Result<(), String> {
        let def_vi = default_variant_index(def.id);
        let key = SpriteKey {
            def_id: def.id,
            rotation: Rotation::Deg0,
            pkg_idx: def_vi.unwrap_or(0) as u8,
            variant: match def.electrical.model {
                ElectricalModelKind::Resistor => encode_resistor_bands(330.0),
                ElectricalModelKind::Led(_) => 3,
                ElectricalModelKind::Potentiometer => 8,
                ElectricalModelKind::Switch { .. } => 0,
                _ => 0,
            },
            scale_q: 100,
            fault_state: 0,
        };
        let sprite = match self.sprites.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let icon_variant = entry.key().variant;
                let built = if let Some(bb_kind) = BreadboardKind::from_def_id(def.id) {
                    build_breadboard_sprite(self.creator, bb_kind, Rotation::Deg0)?
                } else {
                    build_component_sprite(
                        self.creator,
                        def,
                        Rotation::Deg0,
                        def_vi,
                        1.0,
                        icon_variant,
                        0,
                    )?
                };
                entry.insert(built)
            }
        };
        sprite.texture.set_alpha_mod(255);
        let pad = 2i32;
        let max_w = (dst_rect.width() as i32 - pad * 2).max(4) as f32;
        let max_h = (dst_rect.height() as i32 - pad * 2).max(4) as f32;
        let sw = sprite.width.max(1) as f32;
        let sh = sprite.height.max(1) as f32;
        let scale = (max_w / sw).min(max_h / sh).min(2.2);
        let draw_w = (sw * scale).round().max(4.0) as u32;
        let draw_h = (sh * scale).round().max(4.0) as u32;
        let dx = dst_rect.x() + (dst_rect.width() as i32 - draw_w as i32) / 2;
        let dy = dst_rect.y() + (dst_rect.height() as i32 - draw_h as i32) / 2;
        canvas.copy(&sprite.texture, None, Rect::new(dx, dy, draw_w, draw_h))
    }
}

pub fn component_sprite_variant(
    def: &ComponentDef,
    params: &[(&'static str, f64)],
    led_brightness: f32,
) -> u32 {
    component_sprite_variant_live(def, params, None, led_brightness, 0)
}

pub fn component_sprite_variant_live(
    def: &ComponentDef,
    params: &[(&'static str, f64)],
    reading: Option<&ComponentDcReading>,
    led_brightness_override: f32,
    frame: u64,
) -> u32 {
    let led_brightness = reading.map_or(led_brightness_override, |r| r.led_brightness);
    let over_current = reading.is_some_and(|r| r.over_current_limit);
    let current_limited = reading.is_some_and(|r| r.current_limited);
    let logic_high = reading.is_some_and(|r| r.logic_high);
    let motor_speed = reading.map_or(0.0, |r| r.motor_speed);
    let motor_rpm = reading.map_or(0.0, |r| r.motor_rpm);

    match def.electrical.model {
        ElectricalModelKind::Resistor => {
            let r = params
                .iter()
                .find(|(k, _)| *k == "resistance")
                .map(|(_, v)| *v)
                .unwrap_or(330.0);
            let base = encode_resistor_bands(r);
            base | (u32::from(over_current) << 12)
        }
        ElectricalModelKind::Switch { .. } => {
            let closed = params
                .iter()
                .find(|(k, _)| *k == "closed")
                .map(|(_, v)| *v >= 0.5)
                .unwrap_or(false);
            u32::from(closed)
        }
        ElectricalModelKind::SpdtSwitch => {
            let pos = params
                .iter()
                .find(|(k, _)| *k == "position")
                .map(|(_, v)| *v >= 0.5)
                .unwrap_or(false);
            u32::from(pos)
        }
        ElectricalModelKind::DipSwitch4 => {
            let mut mask = 0u32;
            for (idx, k) in ["sw1", "sw2", "sw3", "sw4"].iter().enumerate() {
                let on = params
                    .iter()
                    .find(|(pk, _)| pk == k)
                    .map(|(_, v)| *v >= 0.5)
                    .unwrap_or(false);
                if on {
                    mask |= 1 << idx;
                }
            }
            mask
        }
        ElectricalModelKind::Led(_) => {
            if led_brightness <= 0.02 {
                0
            } else if led_brightness < 0.25 {
                1
            } else if led_brightness < 0.55 {
                2
            } else if led_brightness < 0.85 {
                3
            } else if led_brightness < 1.15 {
                4
            } else {
                5
            }
        }
        ElectricalModelKind::BenchPowerSupply => {
            let enabled = params
                .iter()
                .find(|(k, _)| *k == "enabled")
                .map(|(_, v)| *v >= 0.5)
                .unwrap_or(true);
            if !enabled {
                0
            } else if current_limited {
                2
            } else {
                1
            }
        }
        ElectricalModelKind::DcMotor => {
            let effective_rpm = if motor_rpm.abs() >= 1.0 {
                motor_rpm
            } else {
                (motor_speed as f64) * 6000.0
            };
            if effective_rpm.abs() < 1.0 || motor_speed.abs() <= 0.01 {
                0
            } else {
                let step_div = (18_000.0 / effective_rpm.abs().max(150.0))
                    .round()
                    .clamp(1.0, 24.0) as u64;
                let phase = ((frame / step_div) % 8) as u32;
                let dir_phase = if effective_rpm >= 0.0 {
                    phase
                } else {
                    (8 - phase) % 8
                };
                1 + dir_phase
            }
        }
        ElectricalModelKind::VoltageRegulator(_) | ElectricalModelKind::SwitchingRegulator(_) => {
            if let Some(rs) = reading.and_then(|r| r.reg_status) {
                if rs.thermal_shutdown {
                    3
                } else if rs.current_limited || !rs.out_cap_stable || rs.in_dropout {
                    2
                } else if logic_high {
                    1
                } else {
                    0
                }
            } else {
                0
            }
        }
        ElectricalModelKind::ArduinoUnoR3 => {
            let power_on = reading
                .is_some_and(|r| r.voltage_drop >= 1.8 && r.power_watts > 1e-4);
            let l_led_on = reading.is_some_and(|r| r.logic_high || r.led_brightness > 0.2);
            u32::from(power_on) | (u32::from(l_led_on) << 1)
        }
        ElectricalModelKind::Potentiometer => {
            let wiper = params
                .iter()
                .find(|(k, _)| *k == "wiper")
                .map(|(_, v)| *v)
                .unwrap_or(50.0);
            ((wiper.clamp(0.0, 100.0) / 100.0) * 16.0).round() as u32
        }
        ElectricalModelKind::SensorActuator(TransducerKind::Photoresistor) => {
            let lux = params
                .iter()
                .find(|(k, _)| *k == "lux")
                .map(|(_, v)| *v)
                .unwrap_or(40.0);
            if lux >= 75.0 {
                2
            } else if lux >= 35.0 {
                1
            } else {
                0
            }
        }
        ElectricalModelKind::Voltmeter
        | ElectricalModelKind::Ammeter
        | ElectricalModelKind::Multimeter
        | ElectricalModelKind::OscilloscopeProbe
        | ElectricalModelKind::DcVoltageSource
        | ElectricalModelKind::AcVoltageSource
        | ElectricalModelKind::Timer555
        | ElectricalModelKind::OpAmp
        | ElectricalModelKind::DigitalGate(_)
        | ElectricalModelKind::SensorActuator(
            TransducerKind::OpticalMotion | TransducerKind::PirMotion,
        )
        | ElectricalModelKind::Transformer => u32::from(logic_high),
        _ => 0,
    }
}

pub fn is_positive_leg_pin(model: ElectricalModelKind, pin_id: PinId) -> bool {
    pixelcircuit::core::electrical::is_positive_terminal(model, pin_id)
}

fn encode_resistor_bands(ohms: f64) -> u32 {
    let val = ohms.clamp(0.1, 99_000_000.0);
    let exp = val.log10().floor() as i32;
    let scaled = (val / 10f64.powi(exp - 1)).round() as u32;
    let d1 = (scaled / 10).min(9);
    let d2 = (scaled % 10).min(9);
    let mult = (exp - 1).clamp(-1, 7) + 1;
    (d1 << 8) | (d2 << 4) | (mult as u32)
}

fn band_color(digit: u32) -> [u8; 4] {
    match digit {
        0 => [24, 24, 28, 255],
        1 => [124, 72, 38, 255],
        2 => [216, 48, 44, 255],
        3 => [238, 128, 32, 255],
        4 => [242, 206, 46, 255],
        5 => [42, 168, 76, 255],
        6 => [48, 112, 224, 255],
        7 => [156, 78, 208, 255],
        8 => [136, 144, 156, 255],
        9 => [240, 242, 246, 255],
        _ => [212, 172, 68, 255],
    }
}

fn blit_sprite_at(
    canvas: &mut WindowCanvas,
    sprite: &CachedSprite<'_>,
    origin: GridPos,
    viewport: Rect,
    camera: &IsoCamera,
) -> Result<(), String> {
    let (sx, sy) = camera.world_to_screen(origin.x as f32, origin.y as f32, viewport);
    let scale = (camera.base_tile_w * camera.zoom) / (SPRITE_HALF_W as f32 * 2.0);
    let dst_x = sx - (sprite.anchor_x as f32 * scale).round() as i32;
    let dst_y = sy - (sprite.anchor_y as f32 * scale).round() as i32;
    let dst_w = (sprite.width as f32 * scale).round().max(1.0) as u32;
    let dst_h = (sprite.height as f32 * scale).round().max(1.0) as u32;
    canvas.copy(&sprite.texture, None, Rect::new(dst_x, dst_y, dst_w, dst_h))
}

struct PixelBuffer {
    w: usize,
    h: usize,
    anchor_x: i32,
    anchor_y: i32,
    iso_sx: f32,
    iso_sy: f32,
    iso_sz: f32,
    data: Vec<u8>,
}

impl PixelBuffer {
    fn new(w: usize, h: usize, anchor_x: i32, anchor_y: i32) -> Self {
        Self {
            w,
            h,
            anchor_x,
            anchor_y,
            iso_sx: 1.0,
            iso_sy: 1.0,
            iso_sz: 1.0,
            data: vec![0; w * h * 4],
        }
    }

    fn apply_overload_tint(&mut self) {
        for chunk in self.data.chunks_exact_mut(4) {
            if chunk[3] > 20 {
                chunk[0] = chunk[0].saturating_add(58);
                chunk[1] = chunk[1].saturating_sub(14);
                chunk[2] = chunk[2].saturating_sub(28);
            }
        }
    }

    fn apply_damaged_scorch(&mut self) {
        let w = self.w;
        let h = self.h;
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) * 4;
                if self.data[idx + 3] > 20 {
                    let avg = (self.data[idx] as u16 + self.data[idx + 1] as u16 + self.data[idx + 2] as u16) / 3;
                    let charred = (avg / 3).min(72) as u8;
                    self.data[idx] = charred.saturating_add(10);
                    self.data[idx + 1] = charred;
                    self.data[idx + 2] = charred;
                    // Diagonal crack lines across charred surface
                    if ((x + y) % 9 == 0) || ((x as i32 - y as i32).rem_euclid(11) == 0) {
                        self.data[idx] = 24;
                        self.data[idx + 1] = 14;
                        self.data[idx + 2] = 14;
                    }
                }
            }
        }
        let cx = self.anchor_x;
        let cy = self.anchor_y - 8;
        self.fill_circle(cx, cy, 3, [239, 68, 68, 240]);
    }

    #[inline]
    fn iso(&self, gx: f32, gy: f32, gz: f32) -> (i32, i32) {
        let sx = gx * self.iso_sx;
        let sy = gy * self.iso_sy;
        let sz = gz * self.iso_sz;
        let px = self.anchor_x + ((sx - sy) * SPRITE_HALF_W as f32).round() as i32;
        let py = self.anchor_y + ((sx + sy) * SPRITE_HALF_H as f32).round() as i32 - sz.round() as i32;
        (px, py)
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || rgba[3] == 0 {
            return;
        }
        let idx = ((y as usize) * self.w + (x as usize)) * 4;
        let a = rgba[3] as f32 / 255.0;
        let inv = 1.0 - a;
        let dst_a = self.data[idx + 3] as f32 / 255.0;
        if rgba[3] == 255 || dst_a == 0.0 {
            self.data[idx] = rgba[0];
            self.data[idx + 1] = rgba[1];
            self.data[idx + 2] = rgba[2];
            self.data[idx + 3] = rgba[3];
        } else {
            let out_a = a + dst_a * inv;
            self.data[idx] = ((rgba[0] as f32 * a + self.data[idx] as f32 * dst_a * inv) / out_a)
                .clamp(0.0, 255.0) as u8;
            self.data[idx + 1] = ((rgba[1] as f32 * a + self.data[idx + 1] as f32 * dst_a * inv) / out_a)
                .clamp(0.0, 255.0) as u8;
            self.data[idx + 2] = ((rgba[2] as f32 * a + self.data[idx + 2] as f32 * dst_a * inv) / out_a)
                .clamp(0.0, 255.0) as u8;
            self.data[idx + 3] = (out_a * 255.0).clamp(0.0, 255.0) as u8;
        }
    }

    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, rgba: [u8; 4]) {
        let mut x = x0;
        let mut y = y0;
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.blend_px(x, y, rgba);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    fn thick_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, rgba: [u8; 4]) {
        self.line(x0, y0, x1, y1, rgba);
        self.line(x0 + 1, y0, x1 + 1, y1, rgba);
        self.line(x0, y0 + 1, x1, y1 + 1, rgba);
    }

    fn fill_quad(&mut self, p0: (i32, i32), p1: (i32, i32), p2: (i32, i32), p3: (i32, i32), rgba: [u8; 4]) {
        let pts = [p0, p1, p2, p3];
        let min_y = pts.iter().map(|p| p.1).min().unwrap_or(0).max(0);
        let max_y = pts.iter().map(|p| p.1).max().unwrap_or(0).min(self.h as i32 - 1);
        for y in min_y..=max_y {
            let mut xs = [0i32; 4];
            let mut count = 0usize;
            for i in 0..4 {
                let a = pts[i];
                let b = pts[(i + 1) % 4];
                if (a.1 <= y && b.1 > y) || (b.1 <= y && a.1 > y) {
                    let t = (y - a.1) as f32 / (b.1 - a.1) as f32;
                    xs[count] = (a.0 as f32 + t * (b.0 - a.0) as f32).round() as i32;
                    count += 1;
                }
            }
            if count >= 2 {
                xs[..count].sort_unstable();
                for x in xs[0]..=xs[count - 1] {
                    self.blend_px(x, y, rgba);
                }
            }
        }
    }

    fn fill_circle(&mut self, cx: i32, cy: i32, r: i32, rgba: [u8; 4]) {
        let r2 = r * r;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r2 {
                    self.blend_px(cx + dx, cy + dy, rgba);
                }
            }
        }
    }

    fn fill_iso_ellipse(
        &mut self,
        cx: i32,
        cy: i32,
        rx: i32,
        ry: i32,
        rgba: [u8; 4],
        rim: Option<[u8; 4]>,
    ) {
        let rx_f = rx.max(1) as f32;
        let ry_f = ry.max(1) as f32;
        for dy in -ry..=ry {
            for dx in -rx..=rx {
                let d2 = (dx as f32 / rx_f).powi(2) + (dy as f32 / ry_f).powi(2);
                if d2 <= 1.0 {
                    if let Some(rim_col) = rim {
                        if d2 >= 0.72 {
                            self.blend_px(cx + dx, cy + dy, rim_col);
                            continue;
                        }
                    }
                    self.blend_px(cx + dx, cy + dy, rgba);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_shaded_cylinder(
        &mut self,
        cx: i32,
        cy_bot: i32,
        cy_top: i32,
        rx: i32,
        ry: i32,
        base_rgb: [u8; 3],
        spec_boost: f32,
        outline: [u8; 4],
    ) {
        let rx_i = rx.max(1);
        let ry_f = ry.max(1) as f32;
        let col_arc = |dx: i32| -> i32 {
            let nx = (dx as f32 / rx_i as f32).clamp(-1.0, 1.0);
            ((1.0 - nx * nx).max(0.0).sqrt() * ry_f).round() as i32
        };

        for dx in -rx_i..=rx_i {
            let nx = dx as f32 / rx_i as f32;
            let arc = col_arc(dx);
            let arc_l = if dx > -rx_i { col_arc(dx - 1) } else { 0 };
            let arc_r = if dx < rx_i { col_arc(dx + 1) } else { 0 };
            let min_neighbor_arc = arc_l.min(arc_r);

            let diff = (0.68 - 0.34 * nx).clamp(0.28, 1.04);
            let spec = (-((nx + 0.40) / 0.20).powi(2)).exp() * spec_boost;
            let rim = (-((nx - 0.80) / 0.16).powi(2)).exp() * 0.14;
            let shade = [
                ((base_rgb[0] as f32 * (diff + rim)) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                ((base_rgb[1] as f32 * (diff + rim)) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                ((base_rgb[2] as f32 * (diff + rim)) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                255,
            ];

            let y0 = cy_top + arc;
            let y1 = cy_bot + arc;
            for y in y0..=y1 {
                let is_side = dx == -rx_i || dx == rx_i;
                let is_bottom_rim = y >= cy_bot + min_neighbor_arc.min(arc) && y >= cy_bot + arc - 1;
                let rgba = if is_side || is_bottom_rim {
                    outline
                } else {
                    shade
                };
                self.blend_px(cx + dx, y, rgba);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_horizontal_cylinder(
        &mut self,
        p0: (i32, i32),
        p1: (i32, i32),
        r_px: i32,
        base_rgb: [u8; 3],
        alpha: u8,
        spec_boost: f32,
        bands: &[(f32, f32, [u8; 3])],
        outline: [u8; 4],
    ) {
        let dx = (p1.0 - p0.0) as f32;
        let dy = (p1.1 - p0.1) as f32;
        let len = (dx * dx + dy * dy).sqrt().max(1.0);
        let ux = dx / len;
        let uy = dy / len;
        // Normal oriented upward in screen space so n = +1.0 is the lit top ridge
        let (mut nx_u, mut ny_u) = (-uy, ux);
        if ny_u > 0.0 || (ny_u.abs() < 1e-4 && nx_u > 0.0) {
            nx_u = -nx_u;
            ny_u = -ny_u;
        }
        let r = r_px.max(2) as f32;
        let steps = (len * 2.2).ceil() as i32;
        let cap_steps = (r * 1.4).ceil() as i32;

        for s in -cap_steps..=(steps + cap_steps) {
            let t = s as f32 / steps as f32;
            let (cx, cy, local_r) = if t < 0.0 {
                let u = (-t * len / r).clamp(0.0, 1.0);
                let lr = r * (1.0 - u * u).max(0.0).sqrt();
                (p0.0 as f32 + ux * t * len, p0.1 as f32 + uy * t * len, lr)
            } else if t > 1.0 {
                let u = ((t - 1.0) * len / r).clamp(0.0, 1.0);
                let lr = r * (1.0 - u * u).max(0.0).sqrt();
                (p0.0 as f32 + ux * t * len, p0.1 as f32 + uy * t * len, lr)
            } else {
                (p0.0 as f32 + dx * t, p0.1 as f32 + dy * t, r)
            };
            if local_r < 0.7 {
                continue;
            }
            let rad_i = local_r.round() as i32;
            let mut rgb = base_rgb;
            if t >= 0.0 && t <= 1.0 {
                for &(b0, b1, bcol) in bands {
                    if t >= b0 && t <= b1 {
                        rgb = bcol;
                        break;
                    }
                }
            }
            for off in -rad_i..=rad_i {
                let n = off as f32 / local_r.max(1.0);
                let px = (cx + nx_u * off as f32).round() as i32;
                let py = (cy + ny_u * off as f32).round() as i32;
                let is_edge = off == -rad_i || off == rad_i;
                if is_edge {
                    self.blend_px(px, py, outline);
                } else {
                    let diff = (0.72 + 0.34 * n).clamp(0.32, 1.06);
                    let spec = (-((n - 0.42) / 0.24).powi(2)).exp() * spec_boost;
                    let col = [
                        ((rgb[0] as f32 * diff) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                        ((rgb[1] as f32 * diff) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                        ((rgb[2] as f32 * diff) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                        alpha,
                    ];
                    self.blend_px(px, py, col);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_shaded_dome(
        &mut self,
        cx: i32,
        cy_base: i32,
        rx: i32,
        ry: i32,
        h_px: i32,
        rgb: [u8; 3],
        alpha: u8,
        spec_boost: f32,
        outline: [u8; 4],
    ) {
        let rx_i = rx.max(2);
        let ry_f = ry.max(1) as f32;
        let h_f = h_px.max(2) as f32;
        for dx in -rx_i..=rx_i {
            let nx = dx as f32 / rx_i as f32;
            let base_arc = ((1.0 - nx * nx).max(0.0).sqrt() * ry_f).round() as i32;
            let dome_top = (cy_base as f32 - (1.0 - nx * nx).max(0.0).sqrt() * h_f).round() as i32;
            let y_bot = cy_base + base_arc;
            for y in dome_top..=y_bot {
                let is_border = dx == -rx_i || dx == rx_i || y == dome_top || y == y_bot;
                if is_border {
                    self.blend_px(cx + dx, y, outline);
                } else {
                    let ny = ((y - cy_base) as f32 / h_f).clamp(-1.0, 1.0);
                    let diff = (0.70 - 0.28 * nx - 0.24 * ny).clamp(0.32, 1.05);
                    let spec_dist = (nx + 0.34).powi(2) + (ny + 0.42).powi(2);
                    let spec = (-spec_dist / 0.09).exp() * spec_boost;
                    let col = [
                        ((rgb[0] as f32 * diff) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                        ((rgb[1] as f32 * diff) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                        ((rgb[2] as f32 * diff) + 255.0 * spec).clamp(0.0, 255.0) as u8,
                        alpha,
                    ];
                    self.blend_px(cx + dx, y, col);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_toroid(
        &mut self,
        cx: i32,
        cy: i32,
        r_outer: i32,
        r_inner: i32,
        core_rgb: [u8; 3],
        wire_rgb: [u8; 3],
        turns: u32,
    ) {
        let rx_o = r_outer.max(5);
        let ry_o = ((rx_o as f32) * 0.56).round().max(3.0) as i32;
        let rx_i = r_inner.max(2).min(rx_o - 2);
        let ry_i = ((rx_i as f32) * 0.56).round().max(1.0) as i32;
        // Core thickness skirt
        self.draw_shaded_cylinder(
            cx,
            cy + 4,
            cy,
            rx_o,
            ry_o,
            core_rgb,
            0.22,
            [24, 28, 36, 255],
        );
        // Core top annulus with copper turns
        for dy in -ry_o..=ry_o {
            for dx in -rx_o..=rx_o {
                let d_out = (dx as f32 / rx_o as f32).powi(2) + (dy as f32 / ry_o as f32).powi(2);
                let d_in = (dx as f32 / rx_i as f32).powi(2) + (dy as f32 / ry_i as f32).powi(2);
                if d_out <= 1.0 && d_in >= 1.0 {
                    let angle = (dy as f32 / 0.56).atan2(dx as f32);
                    let turn_phase = ((angle + std::f32::consts::PI) / std::f32::consts::TAU
                        * turns as f32)
                        .fract();
                    let border = d_out >= 0.86 || d_in <= 1.18;
                    let col = if border {
                        [34, 26, 20, 255]
                    } else if turn_phase < 0.62 {
                        let highlight = if turn_phase < 0.25 { 1.15 } else { 0.88 };
                        [
                            (wire_rgb[0] as f32 * highlight).min(255.0) as u8,
                            (wire_rgb[1] as f32 * highlight).min(255.0) as u8,
                            (wire_rgb[2] as f32 * highlight).min(255.0) as u8,
                            255,
                        ]
                    } else {
                        [
                            (core_rgb[0] as f32 * 0.85) as u8,
                            (core_rgb[1] as f32 * 0.85) as u8,
                            (core_rgb[2] as f32 * 0.85) as u8,
                            255,
                        ]
                    };
                    self.blend_px(cx + dx, cy + dy, col);
                } else if d_in < 1.0 && d_in > 0.65 && dy < 0 {
                    self.blend_px(cx + dx, cy + dy, [46, 52, 64, 210]);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn iso_box(
        &mut self,
        gx0: f32,
        gy0: f32,
        gx1: f32,
        gy1: f32,
        gz0: f32,
        gz1: f32,
        top: [u8; 4],
        left: [u8; 4],
        right: [u8; 4],
        outline: [u8; 4],
    ) {
        let bt = self.iso(gx0, gy0, gz0);
        let br = self.iso(gx1, gy0, gz0);
        let bb = self.iso(gx1, gy1, gz0);
        let bl = self.iso(gx0, gy1, gz0);

        let tt = self.iso(gx0, gy0, gz1);
        let tr = self.iso(gx1, gy0, gz1);
        let tb = self.iso(gx1, gy1, gz1);
        let tl = self.iso(gx0, gy1, gz1);

        if gz0 <= 1.0 {
            self.fill_quad(
                (bt.0 + 2, bt.1 + 2),
                (br.0 + 3, br.1 + 3),
                (bb.0 + 3, bb.1 + 3),
                (bl.0 + 2, bl.1 + 2),
                [0, 0, 0, 95],
            );
        }

        self.fill_quad(tl, tb, bb, bl, left);
        self.fill_quad(tb, tr, br, bb, right);
        self.fill_quad(tt, tr, tb, tl, top);

        let highlight = [
            top[0].saturating_add(28),
            top[1].saturating_add(28),
            top[2].saturating_add(28),
            220,
        ];
        self.line(tt.0, tt.1, tr.0, tr.1, outline);
        self.line(tr.0, tr.1, tb.0, tb.1, highlight);
        self.line(tb.0, tb.1, tl.0, tl.1, highlight);
        self.line(tl.0, tl.1, tt.0, tt.1, outline);
        self.line(tl.0, tl.1, bl.0, bl.1, outline);
        self.line(tb.0, tb.1, bb.0, bb.1, outline);
        self.line(tr.0, tr.1, br.0, br.1, outline);
        self.line(bl.0, bl.1, bb.0, bb.1, outline);
        self.line(bb.0, bb.1, br.0, br.1, outline);
    }

    fn draw_pin_lead(
        &mut self,
        gx: f32,
        gy: f32,
        top_x: f32,
        top_y: f32,
        top_z: f32,
        positive_tip: bool,
    ) {
        let p_pad = self.iso(gx, gy, 0.0);
        let p_knee = self.iso(gx, gy, top_z);
        let p_body = self.iso(top_x, top_y, top_z);

        // Entire metal shaft remains metallic steel-colored.
        self.thick_line(p_pad.0, p_pad.1, p_knee.0, p_knee.1, [160, 174, 192, 255]);
        self.line(p_pad.0, p_pad.1, p_knee.0, p_knee.1, [224, 232, 242, 255]);
        self.thick_line(p_knee.0, p_knee.1, p_body.0, p_body.1, [160, 174, 192, 255]);
        self.line(p_knee.0, p_knee.1, p_body.0, p_body.1, [224, 232, 242, 255]);

        if positive_tip {
            // Only the final ~2-3px tip at the bottom end of the positive metal leg is painted red.
            let dx = p_knee.0 - p_pad.0;
            let dy = p_knee.1 - p_pad.1;
            let len = ((dx * dx + dy * dy) as f32).sqrt().max(1.0);
            let tip_px = (len * 0.28).clamp(2.0, 3.0);
            let tip_x = p_pad.0 + ((dx as f32 / len) * tip_px).round() as i32;
            let tip_y = p_pad.1 + ((dy as f32 / len) * tip_px).round() as i32;
            self.fill_circle(p_pad.0, p_pad.1, 2, [196, 36, 36, 255]);
            self.thick_line(p_pad.0, p_pad.1, tip_x, tip_y, [226, 44, 44, 255]);
            self.line(p_pad.0, p_pad.1, tip_x, tip_y, [242, 72, 72, 255]);
        } else {
            self.fill_circle(p_pad.0, p_pad.1, 3, [96, 108, 126, 230]);
            self.fill_circle(p_pad.0, p_pad.1, 2, [212, 222, 235, 255]);
        }
    }

    fn into_sprite(self, creator: &TextureCreator<WindowContext>) -> Result<CachedSprite<'_>, String> {
        let mut surface = Surface::new(self.w as u32, self.h as u32, PixelFormatEnum::RGBA32)
            .map_err(|e| e.to_string())?;
        let pitch = surface.pitch() as usize;
        let row_bytes = self.w * 4;
        surface.with_lock_mut(|dst| {
            for y in 0..self.h {
                let src_off = y * row_bytes;
                let dst_off = y * pitch;
                dst[dst_off..dst_off + row_bytes]
                    .copy_from_slice(&self.data[src_off..src_off + row_bytes]);
            }
        });
        let texture = creator
            .create_texture_from_surface(&surface)
            .map_err(|e| e.to_string())?;
        let TextureQuery { width, height, .. } = texture.query();
        Ok(CachedSprite {
            texture,
            width,
            height,
            anchor_x: self.anchor_x,
            anchor_y: self.anchor_y,
        })
    }
}

fn allocate_iso_canvas(size: GridSize, rotation: Rotation, max_height_px: i32, pad: i32) -> PixelBuffer {
    let rsize = rotation.rotated_size(size);
    allocate_iso_canvas_for_bounds(
        GridBoundsF::new(0.0, 0.0, rsize.width as f32, rsize.height as f32),
        max_height_px,
        pad,
    )
}

fn allocate_iso_canvas_for_bounds(
    bounds: GridBoundsF,
    max_height_px: i32,
    pad: i32,
) -> PixelBuffer {
    let min_x = (bounds.min_x - bounds.max_y) * SPRITE_HALF_W as f32;
    let max_x = (bounds.max_x - bounds.min_y) * SPRITE_HALF_W as f32;
    let min_y = (bounds.min_x + bounds.min_y) * SPRITE_HALF_H as f32 - (max_height_px as f32);
    let max_y = (bounds.max_x + bounds.max_y) * SPRITE_HALF_H as f32;

    let width = ((max_x - min_x).ceil().max(1.0) as usize) + (pad as usize) * 2;
    let height = ((max_y - min_y).ceil().max(1.0) as usize) + (pad as usize) * 2;
    let anchor_x = (-min_x).ceil() as i32 + pad;
    let anchor_y = (-min_y).ceil() as i32 + pad;
    PixelBuffer::new(width.max(32), height.max(32), anchor_x, anchor_y)
}

#[inline]
fn rot_f(gx: f32, gy: f32, size: GridSize, rotation: Rotation) -> (f32, f32) {
    let w = (size.width - 1) as f32;
    let h = (size.height - 1) as f32;
    match rotation {
        Rotation::Deg0 => (gx, gy),
        Rotation::Deg90 => (h - gy, gx),
        Rotation::Deg180 => (w - gx, h - gy),
        Rotation::Deg270 => (gy, w - gx),
    }
}

#[allow(clippy::too_many_arguments)]
fn rot_box(
    pb: &mut PixelBuffer,
    size: GridSize,
    rotation: Rotation,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    z0: f32,
    z1: f32,
    top: [u8; 4],
    left: [u8; 4],
    right: [u8; 4],
    outline: [u8; 4],
) {
    let (ax, ay) = rot_f(x0, y0, size, rotation);
    let (bx, by) = rot_f(x1, y1, size, rotation);
    pb.iso_box(
        ax.min(bx),
        ay.min(by),
        ax.max(bx),
        ay.max(by),
        z0,
        z1,
        top,
        left,
        right,
        outline,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_rot_d_package(
    pb: &mut PixelBuffer,
    size: GridSize,
    rotation: Rotation,
    bcx: f32,
    bcy: f32,
    hx: f32,
    hy: f32,
    z0: f32,
    z1: f32,
    base_rgb: [u8; 3],
    stripe_rgba: [u8; 4],
    outline: [u8; 4],
) {
    // True D-shaped TO-92 cross-section: flat marked face at +y (front), curved epoxy back at -y.
    let y_flat = hy * 0.50;
    let arc_ry = hy * 1.50;
    const ARC_SEGS: usize = 10;
    let mut local_pts: Vec<(f32, f32)> = Vec::with_capacity(ARC_SEGS + 2);
    local_pts.push((bcx - hx, bcy + y_flat));
    for i in 0..=ARC_SEGS {
        // Angle from PI (-hx, y_flat) over the top/back (-y) to 0 (+hx, y_flat)
        let theta = std::f32::consts::PI * (1.0 - (i as f32 / ARC_SEGS as f32));
        let lx = bcx + hx * theta.cos();
        let ly = bcy + y_flat - arc_ry * theta.sin();
        local_pts.push((lx, ly));
    }

    let n = local_pts.len();
    let rot_pts: Vec<(f32, f32)> = local_pts
        .iter()
        .map(|&(lx, ly)| rot_f(lx, ly, size, rotation))
        .collect();
    let (rcx, rcy) = rot_f(bcx, bcy - hy * 0.15, size, rotation);

    // Build vertical wall segments sorted back-to-front by isometric depth (rx + ry)
    let mut segs: Vec<(f32, usize, usize)> = (0..n)
        .map(|i| {
            let j = (i + 1) % n;
            let depth = rot_pts[i].0 + rot_pts[i].1 + rot_pts[j].0 + rot_pts[j].1;
            (depth, i, j)
        })
        .collect();
    segs.sort_by(|a, b| a.0.total_cmp(&b.0));

    let shade_col = |k: f32| -> [u8; 4] {
        [
            ((base_rgb[0] as f32) * k).clamp(0.0, 255.0) as u8,
            ((base_rgb[1] as f32) * k).clamp(0.0, 255.0) as u8,
            ((base_rgb[2] as f32) * k).clamp(0.0, 255.0) as u8,
            255,
        ]
    };

    for &(_, i, j) in &segs {
        let p0 = rot_pts[i];
        let p1 = rot_pts[j];
        let b0 = pb.iso(p0.0, p0.1, z0);
        let b1 = pb.iso(p1.0, p1.1, z0);
        let t1 = pb.iso(p1.0, p1.1, z1);
        let t0 = pb.iso(p0.0, p0.1, z1);

        // Outward segment tangent in rotated grid space
        let dx = p1.0 - p0.0;
        let dy = p1.1 - p0.1;
        let len = (dx * dx + dy * dy).sqrt().max(1e-4);
        // Right-hand/left-hand normal estimate relative to center
        let mx = 0.5 * (p0.0 + p1.0) - rcx;
        let my = 0.5 * (p0.1 + p1.1) - rcy;
        let mut nx = dy / len;
        let mut ny = -dx / len;
        if nx * mx + ny * my < 0.0 {
            nx = -nx;
            ny = -ny;
        }
        // Brighter on +y face (left iso face), medium on +x face (right iso face), darker behind
        let factor = (0.58 + 0.24 * ny - 0.14 * nx).clamp(0.36, 0.92);
        let is_flat_face = (i == 0 && j == 1) || (i == n - 1 && j == 0);
        let col = if is_flat_face {
            shade_col((factor + 0.14).min(1.05))
        } else {
            shade_col(factor)
        };
        pb.fill_quad(t0, t1, b1, b0, col);
        pb.line(b0.0, b0.1, b1.0, b1.1, outline);
        if is_flat_face {
            let sz = z0 + (z1 - z0) * 0.62;
            let s0 = pb.iso(p0.0 + dx * 0.16, p0.1 + dy * 0.16, sz);
            let s1 = pb.iso(p1.0 - dx * 0.16, p1.1 - dy * 0.16, sz);
            pb.thick_line(s0.0, s0.1, s1.0, s1.1, stripe_rgba);
        }
    }

    // Top D-cap surface
    let top_col = shade_col(1.16);
    let tc = pb.iso(rcx, rcy, z1);
    for i in 0..n {
        let j = (i + 1) % n;
        let t0 = pb.iso(rot_pts[i].0, rot_pts[i].1, z1);
        let t1 = pb.iso(rot_pts[j].0, rot_pts[j].1, z1);
        pb.fill_quad(tc, t0, t1, t1, top_col);
        pb.line(t0.0, t0.1, t1.0, t1.1, outline);
    }
    // Crisp flat-edge crease on top cap
    let f0 = pb.iso(rot_pts[0].0, rot_pts[0].1, z1);
    let f1 = pb.iso(rot_pts[1].0, rot_pts[1].1, z1);
    pb.line(f0.0, f0.1, f1.0, f1.1, [196, 204, 218, 175]);
}

fn build_breadboard_sprite<'tex>(
    creator: &'tex TextureCreator<WindowContext>,
    kind: BreadboardKind,
    rotation: Rotation,
) -> Result<CachedSprite<'tex>, String> {
    let size = kind.grid_size();
    let mut pb = allocate_iso_canvas(size, rotation, 24, 18);
    let layout = BreadboardLayout::build(kind);

    // Molded ABS baseplate with subtle stepped plinth and crisp edges
    rot_box(
        &mut pb,
        size,
        rotation,
        -0.45,
        -0.45,
        size.width as f32 - 0.55,
        size.height as f32 - 0.55,
        0.0,
        9.0,
        [226, 229, 232, 255],
        [176, 182, 192, 255],
        [146, 152, 164, 255],
        [44, 54, 72, 255],
    );

    // Subtle recessed center DIP channels (one per terminal bank)
    for &(ty0, ty1) in &layout.trenches {
        rot_box(
            &mut pb,
            size,
            rotation,
            0.6,
            ty0 as f32 - 0.4,
            size.width as f32 - 1.6,
            ty1 as f32 + 0.4,
            7.5,
            9.1,
            [176, 181, 190, 255],
            [138, 144, 154, 255],
            [124, 130, 140, 255],
            [110, 118, 130, 255],
        );
    }

    // Interlocking side dovetail tabs on molded ABS edges
    for &tab_y in &[4.5_f32, size.height as f32 - 5.5] {
        if tab_y > 2.0 && tab_y < size.height as f32 - 2.0 {
            rot_box(
                &mut pb,
                size,
                rotation,
                -0.85,
                tab_y - 0.4,
                -0.45,
                tab_y + 0.4,
                1.0,
                7.2,
                [202, 207, 214, 255],
                [158, 164, 174, 255],
                [132, 138, 150, 255],
                [48, 58, 76, 255],
            );
        }
    }

    let draw_rail_stripe = |pb: &mut PixelBuffer, x_start: f32, x_end: f32, y_line: f32, col: [u8; 4]| {
        let (ax, ay) = rot_f(x_start, y_line, size, rotation);
        let (bx, by) = rot_f(x_end, y_line, size, rotation);
        let p0 = pb.iso(ax, ay, 9.5);
        let p1 = pb.iso(bx, by, 9.5);
        pb.thick_line(p0.0, p0.1, p1.0, p1.1, col);
    };

    let red_line = [226, 66, 76, 235];
    let blue_line = [46, 134, 238, 235];
    for seg in &layout.rail_stripes {
        let col = match seg.polarity {
            RailPolarity::Positive => red_line,
            RailPolarity::Negative => blue_line,
        };
        draw_rail_stripe(&mut pb, seg.x_start, seg.x_end, seg.y_line, col);
    }

    for hole in &layout.holes {
        let lp = rotation.rotate_local(hole.local_pos, size);
        let (hx, hy) = pb.iso(lp.x as f32, lp.y as f32, 9.2);

        pb.fill_quad(
            (hx, hy - 3),
            (hx + 5, hy),
            (hx, hy + 3),
            (hx - 5, hy),
            [132, 138, 148, 255],
        );
        pb.fill_quad(
            (hx, hy - 2),
            (hx + 3, hy),
            (hx, hy + 2),
            (hx - 3, hy),
            [18, 23, 33, 255],
        );
        let contact_col = match hole.rail_polarity {
            Some(RailPolarity::Positive) => [186, 118, 124, 225],
            Some(RailPolarity::Negative) => [108, 142, 192, 225],
            None => [120, 132, 148, 210],
        };
        pb.blend_px(hx, hy, contact_col);
    }

    pb.into_sprite(creator)
}

fn build_component_sprite<'tex>(
    creator: &'tex TextureCreator<WindowContext>,
    def: &ComponentDef,
    rotation: Rotation,
    variant_index: Option<usize>,
    size_scale: f32,
    variant: u32,
    fault_state: u8,
) -> Result<CachedSprite<'tex>, String> {
    let resolved = resolve_component_footprint(def.id, def.footprint, variant_index, size_scale);
    let v_spec = resolve_variant(def.id, variant_index, size_scale);
    let v_code = v_spec.map(|v| v.code).unwrap_or("");
    let size = resolved.size;
    let dims = resolved.dimensions_mm;
    let b = resolved.local_body_bounds;
    let (bcx, bcy) = b.center();

    let mut total_local = resolved.world_total_bounds_f(GridPos::ZERO, rotation);
    total_local = GridBoundsF::new(
        total_local.min_x - 0.5,
        total_local.min_y - 0.5,
        total_local.max_x + 0.5,
        total_local.max_y + 0.5,
    );
    let max_h = match def.electrical.model {
        ElectricalModelKind::BenchPowerSupply => 64,
        _ => (resolved.body_height_px as i32).max(20) + 22,
    };
    let mut pb = allocate_iso_canvas_for_bounds(total_local, max_h, 16);

    // Draw tinned leads anchored directly at resolved 2.54 mm breadboard coordinates.
    if !matches!(def.electrical.model, ElectricalModelKind::BenchPowerSupply) {
        let (rcx, rcy) = rot_f(bcx, bcy, size, rotation);
        let r_axial_px = (17.89 * 0.5 * (dims.body_width_mm / GRID_PITCH_MM))
            .round()
            .clamp(4.0, 18.0);
        for pin in &resolved.pins {
            let rp = rotation.rotate_local(pin.local_pos, size);
            let dx = (rcx - rp.x as f32).clamp(-0.65, 0.65);
            let dy = (rcy - rp.y as f32).clamp(-0.65, 0.65);
            let lead_z = match def.electrical.model {
                ElectricalModelKind::GroundRef => 2.5,
                ElectricalModelKind::Led(_) => (dims.lead_clearance_mm * 1.15 + 1.5).clamp(4.0, 7.0),
                ElectricalModelKind::DcMotor => 4.2,
                ElectricalModelKind::Resistor
                | ElectricalModelKind::Diode
                | ElectricalModelKind::SchottkyDiode
                | ElectricalModelKind::ZenerDiode => {
                    if v_code == "R-5W" || v_code == "R-10W" || v_code == "TO-220-MBR10100" {
                        5.2
                    } else {
                        3.5 + r_axial_px
                    }
                }
                ElectricalModelKind::Inductor => {
                    if v_code == "IND-EC24" {
                        3.5 + r_axial_px
                    } else {
                        5.2
                    }
                }
                ElectricalModelKind::Capacitor { .. }
                | ElectricalModelKind::SensorActuator(_) => 5.0,
                ElectricalModelKind::Switch { momentary: true }
                | ElectricalModelKind::DigitalGate(GateKind::Not) => 4.5,
                ElectricalModelKind::VoltageRegulator(_)
                | ElectricalModelKind::SwitchingRegulator(_) => 5.2,
                ElectricalModelKind::Bjt { .. } | ElectricalModelKind::Mosfet { .. } => {
                    match v_spec.and_then(|v| v.semi_pkg) {
                        Some(SemiconductorPackage::Sot23) => 2.6,
                        Some(SemiconductorPackage::To18) => 4.5,
                        Some(SemiconductorPackage::To92) => 5.0,
                        _ => 5.2,
                    }
                }
                _ => 5.5,
            };
            let pos_tip = is_positive_leg_pin(def.electrical.model, pin.id);
            pb.draw_pin_lead(
                rp.x as f32,
                rp.y as f32,
                rp.x as f32 + dx,
                rp.y as f32 + dy,
                lead_z,
                pos_tip,
            );
        }
    }

    pb.iso_sx = 1.0;
    pb.iso_sy = 1.0;
    pb.iso_sz = 1.0;

    match def.electrical.model {
        ElectricalModelKind::BenchPowerSupply => {
            // Laboratory Bench PSU chassis (5x3): brushed dark steel housing + sloped front bezel
            let is_on = variant >= 1;
            let is_cc = variant == 2;
            rot_box(
                &mut pb,
                size,
                rotation,
                -0.25,
                -0.30,
                3.72,
                2.30,
                0.0,
                30.0,
                [64, 74, 92, 255],
                [42, 50, 64, 255],
                [30, 36, 48, 255],
                [14, 18, 26, 255],
            );
            // Front instrumentation deck bezel
            rot_box(
                &mut pb,
                size,
                rotation,
                0.05,
                -0.12,
                3.48,
                2.12,
                30.0,
                33.0,
                [36, 42, 54, 255],
                [26, 32, 42, 255],
                [22, 26, 34, 255],
                [16, 20, 28, 255],
            );
            // Dual-line V/I LCD display panel
            let lcd_top = if !is_on {
                [18, 24, 30, 255]
            } else if is_cc {
                [56, 36, 14, 255]
            } else {
                [14, 48, 66, 255]
            };
            let lcd_border = if !is_on {
                [44, 52, 66, 255]
            } else if is_cc {
                [245, 158, 11, 255]
            } else {
                [34, 211, 238, 255]
            };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.35,
                0.15,
                2.15,
                1.45,
                33.0,
                35.0,
                lcd_top,
                [20, 26, 34, 255],
                [16, 20, 28, 255],
                lcd_border,
            );
            if is_on {
                // Bright 7-segment simulated digit bars inside LCD
                let seg_col = if is_cc {
                    [251, 191, 36, 255]
                } else {
                    [103, 232, 249, 255]
                };
                for row_y in [0.52_f32, 1.02_f32] {
                    let (ax, ay) = rot_f(0.55, row_y, size, rotation);
                    let (bx, by) = rot_f(1.85, row_y, size, rotation);
                    let p0 = pb.iso(ax, ay, 35.5);
                    let p1 = pb.iso(bx, by, 35.5);
                    pb.thick_line(p0.0, p0.1, p1.0, p1.1, seg_col);
                }
            }
            // Rotary V & I control knobs
            for ky in [0.35_f32, 1.35_f32] {
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    2.45,
                    ky,
                    3.15,
                    ky + 0.55,
                    33.0,
                    39.5,
                    [172, 182, 198, 255],
                    [116, 126, 144, 255],
                    [92, 102, 118, 255],
                    [24, 28, 36, 255],
                );
            }
            // Power switch & CV/CC status LED
            let led_col = if !is_on {
                [72, 82, 96, 255]
            } else if is_cc {
                [239, 68, 68, 255]
            } else {
                [34, 197, 94, 255]
            };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.40,
                1.65,
                1.10,
                1.98,
                33.0,
                36.0,
                led_col,
                [34, 40, 50, 255],
                [26, 30, 40, 255],
                [14, 16, 22, 255],
            );
            // Physical Banana Binding Posts at exact rotated terminal pins:
            // Pin 2 = (+) Red at local (4,0), Pin 1 = (-) Black at local (4,2)
            for pin in def.footprint.pins {
                let is_pos = pin.id.0 == 2;
                let lx = pin.local_pos.x as f32;
                let ly = pin.local_pos.y as f32;
                let (rp_x, rp_y) = rot_f(lx, ly, size, rotation);
                let (cx, cy) = rot_f(3.65, ly, size, rotation);
                let p_pad = pb.iso(rp_x, rp_y, 0.0);
                let p_post = pb.iso(rp_x, rp_y, 7.0);
                let p_chassis = pb.iso(cx, cy, 7.0);
                pb.thick_line(p_pad.0, p_pad.1, p_post.0, p_post.1, [202, 212, 226, 255]);
                pb.thick_line(p_post.0, p_post.1, p_chassis.0, p_chassis.1, [164, 174, 192, 255]);
                if is_pos {
                    let dx = p_post.0 - p_pad.0;
                    let dy = p_post.1 - p_pad.1;
                    let len = ((dx * dx + dy * dy) as f32).sqrt().max(1.0);
                    let tip_px = (len * 0.30).clamp(2.0, 3.0);
                    let tip_x = p_pad.0 + ((dx as f32 / len) * tip_px).round() as i32;
                    let tip_y = p_pad.1 + ((dy as f32 / len) * tip_px).round() as i32;
                    pb.fill_circle(p_pad.0, p_pad.1, 2, [196, 36, 36, 255]);
                    pb.thick_line(p_pad.0, p_pad.1, tip_x, tip_y, [232, 52, 52, 255]);
                } else {
                    pb.fill_circle(p_pad.0, p_pad.1, 4, [72, 82, 98, 240]);
                    pb.fill_circle(p_pad.0, p_pad.1, 2, [218, 226, 238, 255]);
                }
                let (top_c, left_c, right_c) = if is_pos {
                    ([232, 62, 62, 255], [184, 42, 42, 255], [148, 32, 32, 255])
                } else {
                    ([46, 52, 62, 255], [30, 34, 42, 255], [22, 26, 32, 255])
                };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    lx - 0.25,
                    ly - 0.25,
                    lx + 0.25,
                    ly + 0.25,
                    6.0,
                    14.0,
                    top_c,
                    left_c,
                    right_c,
                    [16, 18, 24, 255],
                );
            }
        }
        ElectricalModelKind::Resistor => {
            let overloaded = ((variant >> 12) & 1) == 1;
            let d1 = (variant >> 8) & 0xF;
            let d2 = (variant >> 4) & 0xF;
            let mult = variant & 0xF;
            let b1 = [band_color(d1)[0], band_color(d1)[1], band_color(d1)[2]];
            let b2 = [band_color(d2)[0], band_color(d2)[1], band_color(d2)[2]];
            let b3 = [band_color(mult)[0], band_color(mult)[1], band_color(mult)[2]];
            let tol = [212, 172, 68];

            if v_code == "R-5W" || v_code == "R-10W" {
                let block_top = if overloaded {
                    [248, 172, 146, 255]
                } else {
                    [236, 236, 230, 255]
                };
                let bz1 = (3.5 + resolved.body_height_px as f32).max(11.0);
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    b.min_x,
                    b.min_y,
                    b.max_x,
                    b.max_y,
                    3.5,
                    bz1,
                    block_top,
                    [198, 198, 192, 255],
                    [168, 168, 162, 255],
                    if overloaded {
                        [239, 68, 68, 255]
                    } else {
                        [72, 74, 80, 255]
                    },
                );
                let bw = b.width();
                for (frac, col) in [(0.34, b1), (0.48, b2), (0.62, b3)] {
                    let bx = b.min_x + bw * frac;
                    let (ax, ay) = rot_f(bx, b.min_y + 0.15, size, rotation);
                    let (cx, cy) = rot_f(bx, b.max_y - 0.15, size, rotation);
                    let p0 = pb.iso(ax, ay, bz1 + 0.2);
                    let p1 = pb.iso(cx, cy, bz1 + 0.2);
                    pb.thick_line(p0.0, p0.1, p1.0, p1.1, [col[0], col[1], col[2], 240]);
                }
            } else {
                let body_rgb = if overloaded {
                    [242, 132, 86]
                } else if v_code == "R-1W" || v_code == "R-2W" {
                    [114, 154, 186]
                } else {
                    [218, 188, 138]
                };
                let r_px = (17.89 * 0.5 * (dims.body_width_mm / GRID_PITCH_MM))
                    .round()
                    .clamp(4.0, 18.0) as i32;
                let cap_inset = (r_px as f32 / 22.36).min(0.42 * b.width());
                let (ax, ay) = rot_f(b.min_x + cap_inset, bcy, size, rotation);
                let (bx, by) = rot_f(b.max_x - cap_inset, bcy, size, rotation);
                let z_c = 3.5 + r_px as f32;
                let p0 = pb.iso(ax, ay, z_c);
                let p1 = pb.iso(bx, by, z_c);
                let outline = if overloaded {
                    [239, 68, 68, 255]
                } else {
                    [62, 50, 34, 255]
                };
                pb.draw_horizontal_cylinder(
                    p0,
                    p1,
                    r_px,
                    body_rgb,
                    255,
                    0.34,
                    &[
                        (0.14, 0.24, b1),
                        (0.32, 0.42, b2),
                        (0.50, 0.60, b3),
                        (0.78, 0.87, tol),
                    ],
                    outline,
                );
            }
            if overloaded {
                let (cx, cy) = rot_f(bcx, bcy, size, rotation);
                let (px, py) = pb.iso(cx, cy, 8.5);
                for dy in -7..=7 {
                    for dx in -7..=7 {
                        if dx * dx + dy * dy <= 49 {
                            pb.blend_px(px + dx, py + dy, [249, 115, 22, 65]);
                        }
                    }
                }
            }
        }
        ElectricalModelKind::Battery => {
            // Realistic 9V PP3 rectangular prism battery with metallic copper-black casing & + / - snap terminals
            rot_box(
                &mut pb,
                size,
                rotation,
                0.20,
                -0.46,
                1.80,
                0.46,
                4.2,
                22.8,
                [36, 40, 48, 255],
                [24, 28, 34, 255],
                [18, 20, 26, 255],
                [10, 12, 16, 255],
            );
            // Copper/gold alkaline top collar wrap on (+) end (x=2 side)
            rot_box(
                &mut pb,
                size,
                rotation,
                1.18,
                -0.46,
                1.80,
                0.46,
                14.0,
                23.2,
                [214, 152, 56, 255],
                [172, 116, 38, 255],
                [138, 92, 30, 255],
                [56, 38, 14, 255],
            );
            // Red (+) & silver (-) snap top bezel plate
            rot_box(
                &mut pb,
                size,
                rotation,
                0.32,
                -0.38,
                1.68,
                0.38,
                22.8,
                24.0,
                [56, 48, 44, 255],
                [40, 34, 32, 255],
                [30, 26, 24, 255],
                [18, 16, 16, 255],
            );
            // (-) Female hexagonal crown snap socket near Pin 1 (West, x=0.55)
            let (nx, ny) = rot_f(0.58, 0.0, size, rotation);
            let (npx, npy) = pb.iso(nx, ny, 26.5);
            pb.draw_shaded_cylinder(
                npx,
                npy + 2,
                npy - 1,
                5,
                3,
                [188, 196, 210],
                0.35,
                [42, 48, 58, 255],
            );
            pb.fill_iso_ellipse(
                npx,
                npy - 1,
                5,
                3,
                [212, 220, 232, 255],
                Some([48, 54, 66, 255]),
            );
            pb.fill_iso_ellipse(npx, npy - 1, 2, 1, [32, 38, 48, 255], None);
            // (+) Male flared circular stud + red polarity dot near Pin 2 (East, x=1.42)
            let (px_w, py_w) = rot_f(1.42, 0.0, size, rotation);
            let (ppx, ppy) = pb.iso(px_w, py_w, 26.8);
            pb.draw_shaded_cylinder(
                ppx,
                ppy + 3,
                ppy - 2,
                4,
                2,
                [206, 214, 228],
                0.40,
                [42, 48, 58, 255],
            );
            pb.fill_iso_ellipse(
                ppx,
                ppy - 2,
                4,
                2,
                [232, 238, 248, 255],
                Some([54, 60, 72, 255]),
            );
            // Subtle crisp + red paint dot beside positive terminal
            let (rx_w, ry_w) = rot_f(1.56, 0.24, size, rotation);
            let (rpx, rpy) = pb.iso(rx_w, ry_w, 24.4);
            pb.fill_circle(rpx, rpy, 2, [226, 56, 56, 255]);
        }
        ElectricalModelKind::DcVoltageSource | ElectricalModelKind::AcVoltageSource => {
            let active = variant >= 1;
            if def.id == "usb_5v_source" {
                // Realistic USB-A 5V VBUS adapter plug + brushed steel shroud + green/cyan status bar
                let accent = if active {
                    [34, 197, 94, 255]
                } else {
                    [34, 178, 196, 255]
                };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.42,
                    -0.38,
                    1.78,
                    0.38,
                    4.0,
                    18.5,
                    [44, 52, 66, 255],
                    [30, 36, 46, 255],
                    [22, 27, 36, 255],
                    [12, 15, 22, 255],
                );
                // Ribbed strain-relief grooves on molded plug body
                for rx_g in [1.35, 1.52] {
                    let (ax, ay) = rot_f(rx_g, -0.34, size, rotation);
                    let (bx, by) = rot_f(rx_g, 0.34, size, rotation);
                    let p0 = pb.iso(ax, ay, 18.7);
                    let p1 = pb.iso(bx, by, 18.7);
                    pb.line(p0.0, p0.1, p1.0, p1.1, [24, 28, 36, 230]);
                }
                // Brushed aluminum USB-A shield nose
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.06,
                    -0.28,
                    0.44,
                    0.28,
                    5.5,
                    15.5,
                    [206, 214, 228, 255],
                    [158, 168, 184, 255],
                    [128, 138, 154, 255],
                    [38, 44, 54, 255],
                );
                // USB emblem & power indicator lens
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.66,
                    -0.20,
                    1.18,
                    0.20,
                    18.5,
                    20.0,
                    accent,
                    accent,
                    accent,
                    [18, 24, 34, 255],
                );
            } else {
                let is_ac = matches!(def.electrical.model, ElectricalModelKind::AcVoltageSource);
                let accent = if is_ac {
                    if active { [192, 132, 252, 255] } else { [108, 66, 156, 255] }
                } else if active {
                    [56, 189, 248, 255]
                } else {
                    [44, 86, 142, 255]
                };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.25,
                    -0.42,
                    1.75,
                    0.42,
                    4.0,
                    19.5,
                    [54, 64, 82, 255],
                    [38, 46, 60, 255],
                    [28, 34, 46, 255],
                    [14, 18, 26, 255],
                );
                // Recessed bezel screen
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.44,
                    -0.28,
                    1.56,
                    0.28,
                    19.5,
                    21.2,
                    [20, 26, 36, 255],
                    [16, 20, 28, 255],
                    [14, 18, 24, 255],
                    accent,
                );
                // Waveform / polarity glyph on top face
                if is_ac {
                    for i in 0..8 {
                        let t0 = i as f32 / 8.0;
                        let t1 = (i + 1) as f32 / 8.0;
                        let s0 = (t0 * std::f32::consts::TAU).sin() * 0.14;
                        let s1 = (t1 * std::f32::consts::TAU).sin() * 0.14;
                        let (ax, ay) = rot_f(0.56 + t0 * 0.88, s0, size, rotation);
                        let (bx, by) = rot_f(0.56 + t1 * 0.88, s1, size, rotation);
                        let p0 = pb.iso(ax, ay, 21.6);
                        let p1 = pb.iso(bx, by, 21.6);
                        pb.thick_line(p0.0, p0.1, p1.0, p1.1, accent);
                    }
                } else {
                    let (ax, ay) = rot_f(0.62, 0.0, size, rotation);
                    let (bx, by) = rot_f(1.38, 0.0, size, rotation);
                    let p0 = pb.iso(ax, ay, 21.6);
                    let p1 = pb.iso(bx, by, 21.6);
                    pb.thick_line(p0.0, p0.1, p1.0, p1.1, accent);
                }
            }
        }
        ElectricalModelKind::GroundRef => {
            // Molded green earth turret collar + brass lug ring + GND triple-bar symbol
            let (gx, gy) = rot_f(0.0, 0.0, size, rotation);
            let (cx, cy_bot) = pb.iso(gx, gy, 2.0);
            let (_, cy_top) = pb.iso(gx, gy, 8.2);
            pb.draw_shaded_cylinder(
                cx,
                cy_bot,
                cy_top,
                7,
                4,
                [46, 158, 96],
                0.22,
                [16, 48, 30, 255],
            );
            pb.fill_iso_ellipse(
                cx,
                cy_top,
                7,
                4,
                [68, 196, 122, 255],
                Some([22, 62, 38, 255]),
            );
            // Crisp GND symbol bars on top
            pb.line(cx - 3, cy_top - 1, cx + 3, cy_top - 1, [236, 252, 240, 240]);
            pb.line(cx - 2, cy_top + 1, cx + 2, cy_top + 1, [236, 252, 240, 240]);
            pb.blend_px(cx, cy_top + 2, [236, 252, 240, 240]);
        }
        ElectricalModelKind::Led(led_color) => {
            let (lr, lg, lb) = led_color.rgba();
            let lit_level = variant.min(5);
            let factor = match lit_level {
                0 => 0.40,
                1 => 0.64,
                2 => 0.78,
                3 => 0.90,
                4 => 0.98,
                _ => 1.0,
            };
            let dome_rgb = [
                ((lr as f32) * factor).min(255.0) as u8,
                ((lg as f32) * factor).min(255.0) as u8,
                ((lb as f32) * factor).min(255.0) as u8,
            ];
            let dome_alpha = if lit_level == 0 { 210 } else { 244 };
            let (lcx, lcy) = rot_f(bcx, bcy, size, rotation);
            let lead_z = (dims.lead_clearance_mm * 1.15 + 1.5).clamp(4.0, 7.0);
            let (cx, cy_base) = pb.iso(lcx, lcy, lead_z);
            let r_grid = 0.5 * (dims.body_length_mm / GRID_PITCH_MM);
            let base_rx = (28.284 * r_grid).round().max(6.0) as i32;
            let base_ry = (14.142 * r_grid).round().max(3.0) as i32;

            if v_code == "LED-1W-PWR" {
                pb.draw_shaded_cylinder(
                    cx,
                    cy_base + 2,
                    cy_base - 2,
                    base_rx,
                    base_ry,
                    [188, 198, 212],
                    0.32,
                    [44, 52, 66, 255],
                );
                pb.fill_iso_ellipse(
                    cx,
                    cy_base - 2,
                    base_rx,
                    base_ry,
                    [214, 222, 234, 255],
                    Some([52, 60, 74, 255]),
                );
                let emit_rx = (base_rx / 2).max(8);
                let emit_ry = (base_ry / 2).max(4);
                pb.fill_iso_ellipse(
                    cx,
                    cy_base - 3,
                    emit_rx,
                    emit_ry,
                    [242, 244, 248, 255],
                    Some([96, 104, 118, 255]),
                );
                pb.draw_shaded_dome(
                    cx,
                    cy_base - 4,
                    (emit_rx - 2).max(6),
                    (emit_ry - 1).max(3),
                    10,
                    dome_rgb,
                    dome_alpha,
                    0.50,
                    [120, 130, 146, 230],
                );
            } else {
                let dome_rx = (base_rx * 4 / 5).max(5);
                let dome_ry = (base_ry * 4 / 5).max(3);
                let dome_h = (dims.body_height_mm * 1.45).round().max(7.0) as i32;

                pb.draw_shaded_cylinder(
                    cx,
                    cy_base + 1,
                    cy_base - 1,
                    base_rx,
                    base_ry,
                    [
                        (dome_rgb[0] as f32 * 0.62) as u8,
                        (dome_rgb[1] as f32 * 0.62) as u8,
                        (dome_rgb[2] as f32 * 0.62) as u8,
                    ],
                    0.18,
                    [34, 38, 48, 255],
                );
                let (kx, ky) = rot_f(b.max_x - 0.15, bcy, size, rotation);
                let (kpx, kpy) = pb.iso(kx, ky, lead_z + 0.5);
                pb.fill_circle(kpx, kpy, 2, [28, 32, 42, 235]);

                pb.draw_shaded_dome(
                    cx,
                    cy_base - 1,
                    dome_rx,
                    dome_ry,
                    dome_h,
                    dome_rgb,
                    dome_alpha,
                    0.46,
                    if lit_level > 0 {
                        [248, 250, 255, 195]
                    } else {
                        [130, 140, 156, 175]
                    },
                );
                if lit_level == 0 {
                    pb.line(cx - 1, cy_base - 2, cx - 1, cy_base - 5, [190, 200, 214, 120]);
                    pb.line(cx + 1, cy_base - 2, cx + 1, cy_base - 4, [170, 180, 194, 120]);
                }
            }

            if lit_level > 0 {
                let (_, py_glow) = pb.iso(lcx, lcy, lead_z + 6.0);
                let rad = 5 + lit_level as i32 * 2;
                for dy in -rad..=rad {
                    for dx in -rad..=rad {
                        let d2 = dx * dx + dy * dy;
                        if d2 <= rad * rad {
                            let falloff = 1.0 - (d2 as f32).sqrt() / rad as f32;
                            let alpha = (falloff * falloff * (58.0 + lit_level as f32 * 36.0))
                                .min(235.0) as u8;
                            pb.blend_px(cx + dx, py_glow + dy, [lr, lg, lb, alpha]);
                        }
                    }
                }
                let core_r = if lit_level >= 4 { 3 } else { 2 };
                pb.fill_circle(
                    cx,
                    py_glow,
                    core_r,
                    [255, 255, 255, 170 + lit_level as u8 * 17],
                );
            }
        }
        ElectricalModelKind::Diode
        | ElectricalModelKind::SchottkyDiode
        | ElectricalModelKind::ZenerDiode => {
            let is_zener = matches!(def.electrical.model, ElectricalModelKind::ZenerDiode);
            let is_schottky = matches!(def.electrical.model, ElectricalModelKind::SchottkyDiode);

            if v_code == "TO-220-MBR10100" {
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    b.min_x,
                    b.min_y,
                    b.max_x,
                    b.max_y,
                    5.0,
                    16.5,
                    [42, 46, 56, 255],
                    [26, 30, 36, 255],
                    [18, 20, 26, 255],
                    [10, 12, 16, 255],
                );
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    b.min_x + 0.1,
                    b.min_y,
                    b.max_x - 0.1,
                    b.min_y + b.height() * 0.4,
                    16.5,
                    23.5,
                    [202, 210, 224, 255],
                    [156, 164, 178, 255],
                    [128, 136, 150, 255],
                    [44, 48, 58, 255],
                );
                let (hx, hy) = rot_f(bcx, b.min_y + b.height() * 0.2, size, rotation);
                let (hpx, hpy) = pb.iso(hx, hy, 20.5);
                pb.fill_circle(hpx, hpy, 2, [28, 32, 40, 255]);
            } else {
                let is_glass = is_zener || v_code.starts_with("DO-35");
                let (body_rgb, band_rgb, spec, outline) = if is_glass {
                    ([224, 108, 40], [22, 24, 30], 0.45, [92, 42, 16, 255])
                } else if is_schottky {
                    ([36, 40, 48], [238, 184, 58], 0.25, [12, 14, 18, 255])
                } else {
                    ([42, 46, 54], [220, 226, 236], 0.25, [14, 16, 20, 255])
                };
                let r_px = (17.89 * 0.5 * (dims.body_width_mm / GRID_PITCH_MM))
                    .round()
                    .clamp(4.0, 18.0) as i32;
                let cap_inset = (r_px as f32 / 22.36).min(0.42 * b.width());
                let (ax, ay) = rot_f(b.min_x + cap_inset, bcy, size, rotation);
                let (bx, by) = rot_f(b.max_x - cap_inset, bcy, size, rotation);
                let z_c = 3.5 + r_px as f32;
                let p0 = pb.iso(ax, ay, z_c);
                let p1 = pb.iso(bx, by, z_c);
                pb.draw_horizontal_cylinder(
                    p0,
                    p1,
                    r_px,
                    body_rgb,
                    255,
                    spec,
                    &[(0.74, 0.90, band_rgb)],
                    outline,
                );
            }
        }
        ElectricalModelKind::Capacitor { polarized } => {
            if polarized {
                let is_low_esr = def.id == "cap_elec_low_esr";
                let sleeve_rgb = if is_low_esr {
                    [20, 96, 128]
                } else {
                    [34, 68, 134]
                };
                let (ccx, ccy) = rot_f(bcx, bcy, size, rotation);
                let (cx, cy_bot) = pb.iso(ccx, ccy, 4.5);
                let top_z = (4.5 + resolved.body_height_px as f32 * 0.85).max(14.5);
                let (_, cy_top) = pb.iso(ccx, ccy, top_z);
                let r_grid = 0.5 * (dims.body_length_mm / GRID_PITCH_MM);
                let rx = (28.284 * r_grid).round().max(8.0) as i32;
                let ry = (14.142 * r_grid).round().max(4.0) as i32;

                pb.draw_shaded_cylinder(
                    cx,
                    cy_bot,
                    cy_top,
                    rx,
                    ry,
                    sleeve_rgb,
                    0.26,
                    [16, 22, 36, 255],
                );
                let k_lx = resolved
                    .pins
                    .get(1)
                    .map_or(b.max_x - 0.1, |p| p.local_pos.x as f32);
                let (kx, ky) = rot_f(0.5 * (bcx + k_lx), bcy, size, rotation);
                let (kpx, kpy_bot) = pb.iso(kx, ky, 5.0);
                let (_, kpy_top) = pb.iso(kx, ky, top_z - 0.8);
                let stripe_x = kpx.clamp(cx - rx + 2, cx + rx - 2);
                for sy in kpy_top..=kpy_bot {
                    let stripe_col = if (sy - kpy_top) % 4 == 1 {
                        [62, 72, 88, 255]
                    } else {
                        [224, 230, 240, 245]
                    };
                    pb.blend_px(stripe_x - 1, sy, stripe_col);
                    pb.blend_px(stripe_x, sy, stripe_col);
                }
                pb.fill_iso_ellipse(
                    cx,
                    cy_top,
                    rx,
                    ry,
                    [
                        (sleeve_rgb[0] as f32 * 0.85) as u8,
                        (sleeve_rgb[1] as f32 * 0.85) as u8,
                        (sleeve_rgb[2] as f32 * 0.85) as u8,
                        255,
                    ],
                    Some([20, 26, 40, 255]),
                );
                pb.fill_iso_ellipse(
                    cx,
                    cy_top,
                    (rx - 3).max(4),
                    (ry - 2).max(2),
                    [208, 214, 224, 255],
                    Some([74, 82, 96, 255]),
                );
                pb.line(cx - (rx / 2), cy_top, cx + (rx / 2), cy_top, [120, 128, 142, 230]);
                pb.line(
                    cx,
                    cy_top - (ry / 2).max(1),
                    cx,
                    cy_top + (ry / 2).max(1),
                    [120, 128, 142, 230],
                );
            } else if v_code == "CC-250V-MKP" {
                let top_z = (4.5 + resolved.body_height_px as f32).max(12.5);
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    b.min_x,
                    b.min_y,
                    b.max_x,
                    b.max_y,
                    4.5,
                    top_z,
                    [222, 62, 54, 255],
                    [182, 46, 40, 255],
                    [150, 38, 34, 255],
                    [68, 18, 16, 255],
                );
                let (ax, ay) = rot_f(b.min_x + b.width() * 0.15, bcy, size, rotation);
                let (bx, by) = rot_f(b.max_x - b.width() * 0.15, bcy, size, rotation);
                let p0 = pb.iso(ax, ay, top_z + 0.3);
                let p1 = pb.iso(bx, by, top_z + 0.3);
                pb.line(p0.0, p0.1, p1.0, p1.1, [248, 240, 228, 210]);
            } else {
                let (ccx, ccy) = rot_f(bcx, bcy, size, rotation);
                let (cx, cy_disc) = pb.iso(ccx, ccy, 9.0);
                let disc_rgb = if v_code == "CC-1KV-DISC" {
                    [44, 108, 206]
                } else {
                    [228, 164, 68]
                };
                let rx = (28.284 * 0.5 * (dims.body_length_mm / GRID_PITCH_MM))
                    .round()
                    .max(6.0) as i32;
                let ry = (14.142 * 0.5 * (dims.body_width_mm / GRID_PITCH_MM))
                    .round()
                    .max(3.0) as i32;
                let h_px = (dims.body_height_mm * 1.4).round().clamp(5.0, 14.0) as i32;
                pb.draw_shaded_dome(
                    cx,
                    cy_disc + 2,
                    rx,
                    ry,
                    h_px,
                    disc_rgb,
                    255,
                    0.26,
                    [68, 44, 18, 255],
                );
                pb.line(
                    cx - rx / 2,
                    cy_disc - 1,
                    cx + rx / 2,
                    cy_disc - 1,
                    [252, 232, 188, 140],
                );
            }
        }
        ElectricalModelKind::Inductor => {
            if v_code.starts_with("IND-TOR") {
                let (tcx, tcy) = rot_f(bcx, bcy, size, rotation);
                let (cx, cy) = pb.iso(tcx, tcy, 11.5);
                let r_out = (28.284 * 0.5 * (dims.body_length_mm / GRID_PITCH_MM))
                    .round()
                    .max(12.0) as i32;
                let r_in = (r_out / 2).max(5);
                let turns = if v_code == "IND-TOR-10A" { 20 } else { 15 };
                pb.draw_toroid(cx, cy, r_out, r_in, [84, 92, 106], [218, 128, 58], turns);
            } else if v_code == "IND-DRUM-2A" {
                let (dcx, dcy) = rot_f(bcx, bcy, size, rotation);
                let (cx, cy_bot) = pb.iso(dcx, dcy, 4.8);
                let (_, cy_top) = pb.iso(dcx, dcy, 4.8 + resolved.body_height_px as f32 * 0.9);
                let r_grid = 0.5 * (dims.body_length_mm / GRID_PITCH_MM);
                let rx = (28.284 * r_grid).round().max(9.0) as i32;
                let ry = (14.142 * r_grid).round().max(5.0) as i32;
                pb.draw_shaded_cylinder(
                    cx,
                    cy_bot,
                    cy_top,
                    rx,
                    ry,
                    [44, 48, 56],
                    0.20,
                    [16, 18, 24, 255],
                );
                pb.draw_shaded_cylinder(
                    cx,
                    cy_bot - 3,
                    cy_top + 3,
                    (rx - 2).max(6),
                    (ry - 1).max(3),
                    [196, 114, 52],
                    0.30,
                    [48, 28, 14, 255],
                );
                pb.fill_iso_ellipse(
                    cx,
                    cy_top,
                    rx,
                    ry,
                    [72, 78, 90, 255],
                    Some([22, 24, 30, 255]),
                );
            } else {
                let r_px = (17.89 * 0.5 * (dims.body_width_mm / GRID_PITCH_MM))
                    .round()
                    .clamp(5.0, 14.0) as i32;
                let cap_inset = (r_px as f32 / 22.36).min(0.42 * b.width());
                let (ax, ay) = rot_f(b.min_x + cap_inset, bcy, size, rotation);
                let (bx, by) = rot_f(b.max_x - cap_inset, bcy, size, rotation);
                let p0 = pb.iso(ax, ay, 3.5 + r_px as f32);
                let p1 = pb.iso(bx, by, 3.5 + r_px as f32);
                pb.draw_horizontal_cylinder(
                    p0,
                    p1,
                    r_px,
                    [96, 168, 134],
                    255,
                    0.28,
                    &[
                        (0.16, 0.26, [124, 72, 38]),
                        (0.36, 0.46, [24, 24, 28]),
                        (0.56, 0.66, [216, 48, 44]),
                        (0.76, 0.85, [196, 204, 216]),
                    ],
                    [28, 54, 42, 255],
                );
            }
        }
        ElectricalModelKind::Potentiometer => {
            let body_top_z = if v_code == "POT-9MM" { 12.2 } else { 14.5 };
            if v_code == "POT-9MM" {
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    b.min_x,
                    b.min_y,
                    b.max_x,
                    b.max_y,
                    4.2,
                    body_top_z,
                    [42, 108, 204, 255],
                    [28, 80, 158, 255],
                    [22, 64, 128, 255],
                    [14, 26, 48, 255],
                );
            } else {
                let (pcx, pcy) = rot_f(bcx, bcy, size, rotation);
                let (cx, cy_bot) = pb.iso(pcx, pcy, 4.5);
                let (_, cy_top) = pb.iso(pcx, pcy, body_top_z);
                let r_grid = 0.5 * (dims.body_length_mm / GRID_PITCH_MM);
                let body_rx = (28.284 * r_grid).round().max(12.0) as i32;
                let body_ry = (14.142 * r_grid).round().max(6.0) as i32;
                let base_rgb = if v_code == "POT-2W-WW" {
                    [144, 62, 48]
                } else {
                    [62, 70, 86]
                };
                pb.draw_shaded_cylinder(
                    cx,
                    cy_bot,
                    cy_top,
                    body_rx,
                    body_ry,
                    base_rgb,
                    0.24,
                    [20, 24, 34, 255],
                );
                pb.fill_iso_ellipse(
                    cx,
                    cy_top,
                    body_rx,
                    body_ry,
                    [
                        base_rgb[0].saturating_add(24),
                        base_rgb[1].saturating_add(24),
                        base_rgb[2].saturating_add(24),
                        255,
                    ],
                    Some([24, 28, 38, 255]),
                );
            }
            let (pcx, pcy) = rot_f(bcx, bcy, size, rotation);
            let shaft_d_mm = dims.shaft.map_or(4.5, |s| s.diameter_mm);
            let shaft_l_px = dims.shaft.map_or(8.0, |s| (s.length_mm * 0.95).clamp(5.0, 16.0));
            let (cx, cy_collar) = pb.iso(pcx, pcy, body_top_z);
            let (_, cy_knob_bot) = pb.iso(pcx, pcy, body_top_z + 2.4);
            let (_, cy_knob_top) = pb.iso(pcx, pcy, body_top_z + 2.4 + shaft_l_px);
            let s_grid = 0.5 * (shaft_d_mm / GRID_PITCH_MM);
            let shaft_r = (28.284 * s_grid).round().max(5.0) as i32;
            let shaft_ry = (14.142 * s_grid).round().max(3.0) as i32;
            let collar_r = (shaft_r + 3).max(8);
            let collar_ry = (shaft_ry + 2).max(4);
            pb.draw_shaded_cylinder(
                cx,
                cy_collar,
                cy_knob_bot,
                collar_r,
                collar_ry,
                [172, 180, 194],
                0.35,
                [38, 44, 56, 255],
            );
            pb.fill_iso_ellipse(
                cx,
                cy_knob_bot,
                collar_r,
                collar_ry,
                [204, 212, 224, 255],
                Some([48, 54, 68, 255]),
            );
            pb.draw_shaded_cylinder(
                cx,
                cy_knob_bot,
                cy_knob_top,
                shaft_r,
                shaft_ry,
                [198, 206, 220],
                0.42,
                [36, 42, 54, 255],
            );
            pb.fill_iso_ellipse(
                cx,
                cy_knob_top,
                shaft_r,
                shaft_ry,
                [226, 232, 242, 255],
                Some([44, 52, 66, 255]),
            );
            let frac = (variant.min(16) as f32) / 16.0;
            let theta = (-0.75 + frac * 1.5) * std::f32::consts::PI;
            let ix = (theta.sin() * (shaft_r as f32 * 0.85)).round() as i32;
            let iy = (-theta.cos() * (shaft_ry as f32 * 0.85)).round() as i32;
            pb.thick_line(cx, cy_knob_top, cx + ix, cy_knob_top + iy, [34, 42, 56, 255]);
            pb.blend_px(cx + ix, cy_knob_top + iy, [56, 189, 248, 255]);
        }
        ElectricalModelKind::Bjt { is_npn } => {
            let pkg = v_spec
                .and_then(|v| v.semi_pkg)
                .unwrap_or(SemiconductorPackage::To92);
            let is_darlington = v_spec
                .and_then(|v| v.bjt_profile)
                .is_some_and(|bp| bp.is_darlington);
            match pkg {
                SemiconductorPackage::To220 | SemiconductorPackage::To247 => {
                    let top_col = if is_darlington {
                        if is_npn { [48, 44, 38, 255] } else { [54, 40, 52, 255] }
                    } else if is_npn {
                        [38, 42, 50, 255]
                    } else {
                        [48, 42, 58, 255]
                    };
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        b.min_x,
                        b.min_y,
                        b.max_x,
                        b.max_y,
                        5.0,
                        17.5,
                        top_col,
                        [24, 28, 34, 255],
                        [18, 20, 26, 255],
                        [10, 12, 16, 255],
                    );
                    // Metallic mounting tab behind mold
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        b.min_x + 0.15,
                        b.min_y,
                        b.max_x - 0.15,
                        b.min_y + b.height() * 0.40,
                        17.5,
                        25.0,
                        [204, 212, 226, 255],
                        [158, 166, 180, 255],
                        [130, 138, 152, 255],
                        [44, 48, 58, 255],
                    );
                    let (hx, hy) = rot_f(bcx, b.min_y + b.height() * 0.2, size, rotation);
                    let (hpx, hpy) = pb.iso(hx, hy, 21.8);
                    pb.fill_circle(hpx, hpy, 2, [28, 32, 40, 255]);
                    // Laser face band (copper/amber dual band for TIP120/TIP125 Darlington)
                    let (sx0, sy0) = rot_f(b.min_x + b.width() * 0.18, bcy + 0.12, size, rotation);
                    let (sx1, sy1) = rot_f(b.max_x - b.width() * 0.18, bcy + 0.12, size, rotation);
                    let p0 = pb.iso(sx0, sy0, 17.7);
                    let p1 = pb.iso(sx1, sy1, 17.7);
                    let band_col = if is_darlington {
                        [238, 168, 58, 225]
                    } else if is_npn {
                        [196, 204, 218, 185]
                    } else {
                        [192, 154, 232, 205]
                    };
                    pb.thick_line(p0.0, p0.1, p1.0, p1.1, band_col);
                }
                SemiconductorPackage::To126 => {
                    // Slender TO-126 slab with exposed metallic heat-spreader back + central bore
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        b.min_x,
                        b.min_y,
                        b.max_x,
                        b.max_y,
                        5.0,
                        19.0,
                        if is_npn { [42, 46, 54, 255] } else { [56, 46, 64, 255] },
                        [28, 32, 38, 255],
                        [20, 22, 28, 255],
                        [12, 14, 18, 255],
                    );
                    // Rear brushed aluminum thermal pad flush on back edge
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        b.min_x + 0.12,
                        b.min_y,
                        b.max_x - 0.12,
                        b.min_y + b.height() * 0.24,
                        5.4,
                        19.2,
                        [196, 204, 218, 255],
                        [150, 158, 172, 255],
                        [124, 132, 146, 255],
                        [44, 48, 58, 255],
                    );
                    let (hx, hy) = rot_f(bcx, bcy, size, rotation);
                    let (hpx, hpy) = pb.iso(hx, hy, 15.5);
                    pb.fill_circle(hpx, hpy, 2, [28, 32, 40, 255]);
                    pb.fill_circle(hpx, hpy - 1, 1, [196, 204, 216, 180]);
                }
                SemiconductorPackage::To18 => {
                    // Hermetic TO-18 brushed metallic cylindrical can + bottom brim + Emitter alignment tab
                    let (tcx, tcy) = rot_f(bcx, bcy, size, rotation);
                    let (cx, cy_bot) = pb.iso(tcx, tcy, 4.5);
                    let (_, cy_brim) = pb.iso(tcx, tcy, 6.2);
                    let (_, cy_top) = pb.iso(tcx, tcy, 15.0);
                    let can_rgb = if is_npn { [192, 200, 214] } else { [176, 174, 198] };
                    let rim_col = if is_npn { [212, 178, 76, 255] } else { [134, 142, 158, 255] };
                    // Radial alignment tab pointing toward Pin 1 Emitter at (0, 1)
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        0.08,
                        0.56,
                        0.58,
                        0.96,
                        4.5,
                        6.4,
                        [212, 220, 232, 255],
                        [158, 166, 180, 255],
                        [128, 136, 150, 255],
                        [38, 44, 54, 255],
                    );
                    pb.draw_shaded_cylinder(cx, cy_bot, cy_brim, 14, 7, can_rgb, 0.34, [42, 48, 58, 255]);
                    pb.draw_shaded_cylinder(cx, cy_brim, cy_top, 12, 6, can_rgb, 0.42, [38, 44, 54, 255]);
                    pb.fill_iso_ellipse(
                        cx,
                        cy_top,
                        12,
                        6,
                        [
                            can_rgb[0].saturating_add(24),
                            can_rgb[1].saturating_add(24),
                            can_rgb[2].saturating_add(24),
                            255,
                        ],
                        Some(rim_col),
                    );
                }
                SemiconductorPackage::Sot23 => {
                    // Compact SMD SOT-23 body centered on 3x2 breakout pads
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        0.36,
                        0.26,
                        1.64,
                        0.82,
                        2.6,
                        7.4,
                        if is_npn { [40, 44, 52, 255] } else { [52, 44, 60, 255] },
                        [24, 28, 36, 255],
                        [18, 20, 26, 255],
                        [10, 12, 16, 255],
                    );
                    // Gull-wing silver SMD tabs toward (0,1), (2,1), (1,0)
                    for &(gx0, gy0, gx1, gy1) in &[
                        (0.18, 0.72, 0.56, 0.98),
                        (1.44, 0.72, 1.82, 0.98),
                        (0.82, 0.04, 1.18, 0.30),
                    ] {
                        rot_box(
                            &mut pb,
                            size,
                            rotation,
                            gx0,
                            gy0,
                            gx1,
                            gy1,
                            2.5,
                            4.0,
                            [212, 220, 232, 255],
                            [164, 172, 186, 255],
                            [138, 146, 160, 255],
                            [48, 54, 66, 255],
                        );
                    }
                    // Pin-1 laser dot near (0,1) corner
                    let (dx, dy) = rot_f(0.52, 0.66, size, rotation);
                    let (px, py) = pb.iso(dx, dy, 7.6);
                    pb.fill_circle(px, py, 2, [214, 222, 234, 230]);
                }
                SemiconductorPackage::To92 => {
                    let hx = (0.5 * dims.body_length_mm / GRID_PITCH_MM).clamp(0.45, 0.95);
                    let hy = (0.5 * dims.body_width_mm / GRID_PITCH_MM).clamp(0.35, 0.78);
                    let base_rgb = if is_npn { [44, 48, 56] } else { [58, 46, 68] };
                    let stripe = if is_npn {
                        [186, 198, 214, 200]
                    } else {
                        [196, 152, 236, 210]
                    };
                    draw_rot_d_package(
                        &mut pb,
                        size,
                        rotation,
                        bcx,
                        bcy,
                        hx,
                        hy,
                        5.0,
                        14.8,
                        base_rgb,
                        stripe,
                        [12, 14, 18, 255],
                    );
                }
            }
        }
        ElectricalModelKind::Mosfet { is_n_channel } => {
            let pkg = v_spec
                .and_then(|v| v.semi_pkg)
                .unwrap_or(SemiconductorPackage::To220);
            let is_logic_level = v_spec
                .and_then(|v| v.mosfet_profile)
                .is_some_and(|mp| mp.v_gs_test_v <= 5.5);
            match pkg {
                SemiconductorPackage::To92 => {
                    let hx = (0.5 * dims.body_length_mm / GRID_PITCH_MM).clamp(0.45, 0.95);
                    let hy = (0.5 * dims.body_width_mm / GRID_PITCH_MM).clamp(0.35, 0.78);
                    let base_rgb = if is_n_channel { [38, 46, 56] } else { [54, 42, 62] };
                    let stripe = if is_n_channel {
                        [72, 196, 228, 220]
                    } else {
                        [216, 140, 240, 220]
                    };
                    draw_rot_d_package(
                        &mut pb,
                        size,
                        rotation,
                        bcx,
                        bcy,
                        hx,
                        hy,
                        5.0,
                        14.8,
                        base_rgb,
                        stripe,
                        [12, 14, 18, 255],
                    );
                }
                SemiconductorPackage::Sot23 => {
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        0.36,
                        0.26,
                        1.64,
                        0.82,
                        2.6,
                        7.4,
                        if is_n_channel { [36, 44, 56, 255] } else { [50, 40, 58, 255] },
                        [22, 28, 38, 255],
                        [16, 20, 28, 255],
                        [10, 12, 16, 255],
                    );
                    for &(gx0, gy0, gx1, gy1) in &[
                        (0.18, 0.72, 0.56, 0.98),
                        (1.44, 0.72, 1.82, 0.98),
                        (0.82, 0.04, 1.18, 0.30),
                    ] {
                        rot_box(
                            &mut pb,
                            size,
                            rotation,
                            gx0,
                            gy0,
                            gx1,
                            gy1,
                            2.5,
                            4.0,
                            [212, 220, 232, 255],
                            [164, 172, 186, 255],
                            [138, 146, 160, 255],
                            [48, 54, 66, 255],
                        );
                    }
                    let (dx, dy) = rot_f(0.52, 0.66, size, rotation);
                    let (px, py) = pb.iso(dx, dy, 7.6);
                    pb.fill_circle(px, py, 2, [56, 189, 248, 235]);
                }
                _ => {
                    // TO-220AB or wide TO-247AC power MOSFET package
                    let is_to247 = pkg == SemiconductorPackage::To247;
                    let body_top_z = if is_to247 { 21.5 } else { 17.5 };
                    let tab_top_z = (resolved.body_height_px as f32).max(body_top_z + 6.5);
                    let top_col = if is_n_channel {
                        [34, 40, 50, 255]
                    } else {
                        [48, 38, 58, 255]
                    };
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        b.min_x,
                        b.min_y,
                        b.max_x,
                        b.max_y,
                        5.0,
                        body_top_z,
                        top_col,
                        [24, 28, 34, 255],
                        [18, 20, 26, 255],
                        [10, 12, 16, 255],
                    );
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        b.min_x + 0.15,
                        b.min_y,
                        b.max_x - 0.15,
                        b.min_y + b.height() * 0.42,
                        body_top_z,
                        tab_top_z,
                        [204, 212, 226, 255],
                        [158, 166, 180, 255],
                        [130, 138, 152, 255],
                        [44, 48, 58, 255],
                    );
                    let (hx, hy) = rot_f(bcx, b.min_y + b.height() * 0.21, size, rotation);
                    let (hpx, hpy) = pb.iso(hx, hy, tab_top_z - 3.0);
                    pb.fill_circle(hpx, hpy, if is_to247 { 3 } else { 2 }, [28, 32, 40, 255]);

                    let (sx0, sy0) = rot_f(b.min_x + b.width() * 0.18, bcy + 0.08, size, rotation);
                    let (sx1, sy1) = rot_f(b.max_x - b.width() * 0.18, bcy + 0.08, size, rotation);
                    let p0 = pb.iso(sx0, sy0, body_top_z + 0.2);
                    let p1 = pb.iso(sx1, sy1, body_top_z + 0.2);
                    let stripe_col = if !is_n_channel {
                        [216, 140, 240, 215]
                    } else if is_logic_level {
                        [56, 214, 232, 225]
                    } else {
                        [206, 214, 228, 195]
                    };
                    pb.thick_line(p0.0, p0.1, p1.0, p1.1, stripe_col);
                }
            }
        }
        ElectricalModelKind::VoltageRegulator(reg) => {
            use pixelcircuit::core::electrical::LinearRegulatorModel;
            match reg {
                LinearRegulatorModel::Lm7805 | LinearRegulatorModel::Lm317 => {
                    // TO-220 inline 3-pin package on 3x1 grid (pins at x=0, 1, 2; y=0)
                    let top_col = if matches!(reg, LinearRegulatorModel::Lm7805) {
                        [38, 44, 56, 255]
                    } else {
                        [46, 40, 62, 255]
                    };
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        0.08,
                        -0.21,
                        1.92,
                        0.21,
                        5.0,
                        17.0,
                        top_col,
                        [24, 28, 36, 255],
                        [18, 20, 28, 255],
                        [10, 12, 16, 255],
                    );
                    // Brushed metallic TO-220 heatsink tab with circular bolt bore
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        0.12,
                        -0.23,
                        1.88,
                        -0.02,
                        17.0,
                        24.2,
                        [206, 214, 228, 255],
                        [158, 166, 182, 255],
                        [130, 138, 152, 255],
                        [46, 52, 62, 255],
                    );
                    let (hx, hy) = rot_f(1.0, -0.12, size, rotation);
                    let (hpx, hpy) = pb.iso(hx, hy, 21.0);
                    pb.fill_circle(hpx, hpy, 2, [28, 32, 40, 255]);
                }
                LinearRegulatorModel::Ams1117_3v3 => {
                    // Compact SOT-223 inline package with wide middle OUT heatsink tab
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        0.38,
                        -0.30,
                        1.62,
                        -0.12,
                        4.8,
                        8.2,
                        [206, 212, 222, 255],
                        [162, 170, 184, 255],
                        [134, 142, 156, 255],
                        [48, 54, 66, 255],
                    );
                    rot_box(
                        &mut pb,
                        size,
                        rotation,
                        0.12,
                        -0.18,
                        1.88,
                        0.20,
                        5.0,
                        11.0,
                        [44, 48, 58, 255],
                        [28, 32, 40, 255],
                        [20, 24, 30, 255],
                        [12, 14, 18, 255],
                    );
                }
            }
            if variant >= 2 {
                let badge = if variant == 3 {
                    [239, 68, 68, 255]
                } else {
                    [245, 158, 11, 255]
                };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.84,
                    -0.06,
                    1.16,
                    0.12,
                    17.1,
                    17.6,
                    badge,
                    badge,
                    badge,
                    badge,
                );
            }
        }
        ElectricalModelKind::SwitchingRegulator(_) => {
            // Wide 5-pin TO-220-5 buck converter package on 5x1 grid (pins x=0..4, y=0)
            rot_box(
                &mut pb,
                size,
                rotation,
                0.15,
                -0.23,
                3.85,
                0.23,
                5.0,
                18.0,
                [36, 48, 64, 255],
                [22, 30, 42, 255],
                [16, 22, 32, 255],
                [10, 12, 18, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                0.22,
                -0.25,
                3.78,
                -0.02,
                18.0,
                25.5,
                [206, 214, 228, 255],
                [158, 166, 182, 255],
                [130, 138, 152, 255],
                [46, 52, 62, 255],
            );
            let (hx, hy) = rot_f(2.0, -0.14, size, rotation);
            let (hpx, hpy) = pb.iso(hx, hy, 22.0);
            pb.fill_circle(hpx, hpy, 2, [28, 32, 40, 255]);
            if variant >= 1 {
                let badge = if variant == 3 {
                    [239, 68, 68, 255]
                } else if variant == 2 {
                    [245, 158, 11, 255]
                } else {
                    [56, 189, 248, 255]
                };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    1.75,
                    -0.06,
                    2.25,
                    0.14,
                    18.1,
                    18.6,
                    badge,
                    badge,
                    badge,
                    badge,
                );
            }
        }
        ElectricalModelKind::Switch { momentary } => {
            let closed = variant >= 1;
            if momentary {
                // 6x6mm tactile pushbutton: dark phenolic body + brushed steel top bezel + 4 corner rivets + round plunger
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.14,
                    -0.28,
                    0.86,
                    0.28,
                    3.2,
                    8.2,
                    [44, 48, 58, 255],
                    [28, 32, 40, 255],
                    [22, 25, 32, 255],
                    [12, 14, 18, 255],
                );
                // Crimped stainless-steel top bezel plate
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.16,
                    -0.26,
                    0.84,
                    0.26,
                    8.2,
                    9.4,
                    [196, 204, 218, 255],
                    [146, 154, 168, 255],
                    [122, 130, 144, 255],
                    [44, 48, 58, 255],
                );
                // 4 dark corner stake pins on metal bezel
                for &(rx_c, ry_c) in &[
                    (0.22, -0.20),
                    (0.78, -0.20),
                    (0.22, 0.20),
                    (0.78, 0.20),
                ] {
                    let (ax, ay) = rot_f(rx_c, ry_c, size, rotation);
                    let (px, py) = pb.iso(ax, ay, 9.6);
                    pb.blend_px(px, py, [38, 42, 52, 255]);
                }
                // Cylindrical tactile plunger button (depresses cleanly when closed)
                let (bcx, bcy) = rot_f(0.5, 0.0, size, rotation);
                let (cx, cy_bot) = pb.iso(bcx, bcy, 9.4);
                let (_, cy_top) = pb.iso(bcx, bcy, if closed { 11.4 } else { 14.4 });
                let btn_rgb = if closed { [46, 204, 142] } else { [186, 48, 48] };
                pb.draw_shaded_cylinder(cx, cy_bot, cy_top, 5, 3, btn_rgb, 0.30, [38, 16, 16, 255]);
                pb.fill_iso_ellipse(
                    cx,
                    cy_top,
                    5,
                    3,
                    if closed {
                        [74, 222, 168, 255]
                    } else {
                        [216, 68, 68, 255]
                    },
                    Some([44, 18, 18, 255]),
                );
            } else {
                // Panel SPST Toggle Switch: phenolic base + threaded hex steel bushing + chrome bat handle
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    0.48,
                    -0.24,
                    1.52,
                    0.24,
                    3.2,
                    9.0,
                    [46, 52, 66, 255],
                    [30, 35, 46, 255],
                    [24, 28, 36, 255],
                    [14, 16, 22, 255],
                );
                let (cx_w, cy_w) = rot_f(1.0, 0.0, size, rotation);
                let (cx, cy_b) = pb.iso(cx_w, cy_w, 9.0);
                let (_, cy_nut) = pb.iso(cx_w, cy_w, 12.0);
                pb.draw_shaded_cylinder(cx, cy_b, cy_nut, 5, 3, [176, 184, 198], 0.35, [38, 44, 56, 255]);
                pb.fill_iso_ellipse(cx, cy_nut, 5, 3, [208, 216, 228, 255], Some([48, 54, 66, 255]));
                let (lx, ly) = rot_f(if closed { 1.44 } else { 0.56 }, 0.0, size, rotation);
                let p_tip = pb.iso(lx, ly, 20.5);
                pb.thick_line(cx, cy_nut, p_tip.0, p_tip.1, [164, 174, 192, 255]);
                pb.line(cx, cy_nut, p_tip.0, p_tip.1, [236, 242, 250, 255]);
                pb.fill_circle(
                    p_tip.0,
                    p_tip.1,
                    3,
                    if closed {
                        [52, 211, 153, 255]
                    } else {
                        [224, 232, 244, 255]
                    },
                );
            }
        }
        ElectricalModelKind::SpdtSwitch => {
            // Crimped steel SPDT slide-switch housing + recessed slot + serrated actuator knob
            let to_no = variant >= 1;
            rot_box(
                &mut pb,
                size,
                rotation,
                0.45,
                0.45,
                1.55,
                1.55,
                4.0,
                10.5,
                [172, 180, 194, 255],
                [124, 132, 146, 255],
                [98, 106, 118, 255],
                [28, 32, 40, 255],
            );
            // Dark track recess
            rot_box(
                &mut pb,
                size,
                rotation,
                0.76,
                0.55,
                1.24,
                1.45,
                10.5,
                11.0,
                [24, 28, 36, 255],
                [18, 20, 26, 255],
                [16, 18, 22, 255],
                [42, 48, 58, 255],
            );
            let sy0 = if to_no { 1.05 } else { 0.55 };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.76,
                sy0,
                1.24,
                sy0 + 0.40,
                11.0,
                16.2,
                if to_no { [52, 211, 153, 255] } else { [54, 62, 76, 255] },
                [36, 42, 54, 255],
                [28, 32, 42, 255],
                [14, 16, 22, 255],
            );
        }
        ElectricalModelKind::DipSwitch4 => {
            // Classic Red 4-way CTS DIP-8 Rocker Switch with white recessed index strip & toggles
            rot_box(
                &mut pb,
                size,
                rotation,
                0.35,
                -0.25,
                2.65,
                3.25,
                3.0,
                13.0,
                [206, 46, 52, 255],
                [164, 34, 40, 255],
                [136, 28, 32, 255],
                [56, 14, 18, 255],
            );
            // Dark recessed switch channels
            rot_box(
                &mut pb,
                size,
                rotation,
                0.72,
                -0.15,
                2.28,
                3.15,
                12.6,
                13.2,
                [88, 18, 22, 255],
                [64, 14, 16, 255],
                [52, 12, 14, 255],
                [52, 12, 14, 255],
            );
            for i in 0..4 {
                let on = (variant >> i) & 1 == 1;
                let y_mid = i as f32;
                let x_slide = if on { 1.65 } else { 0.85 };
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    x_slide,
                    y_mid - 0.14,
                    x_slide + 0.55,
                    y_mid + 0.14,
                    13.2,
                    15.8,
                    if on {
                        [134, 239, 172, 255]
                    } else {
                        [242, 244, 248, 255]
                    },
                    [184, 190, 200, 255],
                    [156, 162, 174, 255],
                    [62, 24, 26, 255],
                );
            }
        }
        ElectricalModelKind::Voltmeter
        | ElectricalModelKind::Ammeter
        | ElectricalModelKind::Multimeter
        | ElectricalModelKind::OscilloscopeProbe => {
            let active = variant >= 1;
            let (body_top, holster_l, holster_r, screen_col) = match def.electrical.model {
                ElectricalModelKind::Voltmeter => (
                    [224, 172, 38, 255],
                    [174, 128, 26, 255],
                    [142, 104, 20, 255],
                    [34, 211, 238, 255],
                ),
                ElectricalModelKind::Ammeter => (
                    [224, 172, 38, 255],
                    [174, 128, 26, 255],
                    [142, 104, 20, 255],
                    [251, 146, 60, 255],
                ),
                ElectricalModelKind::Multimeter => (
                    [234, 179, 8, 255],
                    [180, 134, 8, 255],
                    [148, 110, 6, 255],
                    [163, 230, 53, 255],
                ),
                _ => (
                    [72, 86, 108, 255],
                    [50, 60, 76, 255],
                    [38, 46, 60, 255],
                    [56, 189, 248, 255],
                ),
            };
            // Rubberized shock holster outer frame
            rot_box(
                &mut pb,
                size,
                rotation,
                0.28,
                -0.40,
                1.72,
                0.40,
                4.0,
                18.2,
                body_top,
                holster_l,
                holster_r,
                [26, 30, 38, 255],
            );
            // Backlit digital readout glass
            let lcd_fill = if active {
                [
                    (screen_col[0] as f32 * 0.28) as u8,
                    (screen_col[1] as f32 * 0.28) as u8,
                    (screen_col[2] as f32 * 0.28) as u8,
                    255,
                ]
            } else {
                [22, 28, 34, 255]
            };
            rot_box(
                &mut pb,
                size,
                rotation,
                0.42,
                -0.26,
                1.18,
                0.26,
                18.2,
                19.6,
                lcd_fill,
                [18, 26, 32, 255],
                [16, 22, 28, 255],
                if active { screen_col } else { [64, 72, 84, 255] },
            );
            // Rotary range dial / BNC collar on instrument face
            let (dx_w, dy_w) = rot_f(1.44, 0.0, size, rotation);
            let (dcx, dcy) = pb.iso(dx_w, dy_w, 19.6);
            pb.draw_shaded_cylinder(
                dcx,
                dcy + 2,
                dcy,
                4,
                2,
                [46, 52, 64],
                0.20,
                [14, 18, 24, 255],
            );
            pb.fill_iso_ellipse(dcx, dcy, 4, 2, [68, 76, 92, 255], Some([18, 22, 30, 255]));
            if active {
                let (ax, ay) = rot_f(0.56, 0.0, size, rotation);
                let (bx, by) = rot_f(1.04, 0.0, size, rotation);
                let p0 = pb.iso(ax, ay, 20.0);
                let p1 = pb.iso(bx, by, 20.0);
                pb.thick_line(p0.0, p0.1, p1.0, p1.1, screen_col);
            }
        }
        ElectricalModelKind::Timer555 | ElectricalModelKind::Microcontroller => {
            // Matte black DIP IC package with chamfered Pin-1 semicircular notch & laser stripe
            rot_box(
                &mut pb,
                size,
                rotation,
                0.35,
                -0.25,
                2.65,
                3.25,
                3.5,
                13.5,
                [44, 48, 56, 255],
                [28, 31, 38, 255],
                [22, 24, 30, 255],
                [12, 14, 18, 255],
            );
            // Pin-1 notch on West side + silver Pin-1 circular dimple
            let (nx_u, ny_u) = rot_f(0.45, 1.5, size, rotation);
            let (npx, npy) = pb.iso(nx_u, ny_u, 13.8);
            pb.fill_circle(npx, npy, 2, [22, 24, 30, 255]);
            let (dx, dy) = rot_f(0.68, 0.25, size, rotation);
            let (px, py) = pb.iso(dx, dy, 13.8);
            pb.fill_circle(px, py, 2, [196, 204, 218, 230]);
            // Etched laser IC marking band
            let (mx0, my0) = rot_f(0.85, 1.5, size, rotation);
            let (mx1, my1) = rot_f(2.25, 1.5, size, rotation);
            let mp0 = pb.iso(mx0, my0, 13.8);
            let mp1 = pb.iso(mx1, my1, 13.8);
            pb.line(mp0.0, mp0.1, mp1.0, mp1.1, [168, 178, 194, 160]);
            if matches!(def.electrical.model, ElectricalModelKind::Timer555) && variant >= 1 {
                let (lx, ly) = rot_f(1.5, 1.5, size, rotation);
                let (ipx, ipy) = pb.iso(lx, ly, 14.0);
                pb.fill_circle(ipx, ipy, 3, [34, 197, 94, 240]);
            }
        }
        ElectricalModelKind::ArduinoUnoR3 => {
            let pwr_on = (variant & 1) != 0;
            let l_on = (variant & 2) != 0;
            let w_end = size.width as f32 - 0.65;
            let h_end = size.height as f32 - 0.65;
            // Teal-blue Arduino Uno R3 PCB
            rot_box(
                &mut pb,
                size,
                rotation,
                -0.35,
                -0.35,
                w_end,
                h_end,
                1.5,
                5.5,
                [16, 128, 142, 255],
                [11, 92, 104, 255],
                [8, 70, 80, 255],
                [6, 38, 44, 255],
            );
            // White UNO silkscreen outline strip on center right
            let (sa, sb) = rot_f(11.8, 5.8, size, rotation);
            let (sc, sd) = rot_f(15.2, 5.8, size, rotation);
            let sp0 = pb.iso(sa, sb, 5.8);
            let sp1 = pb.iso(sc, sd, 5.8);
            pb.thick_line(sp0.0, sp0.1, sp1.0, sp1.1, [236, 244, 248, 200]);
            // Metallic USB-B port (West upper) + dark recessed USB cavity
            rot_box(
                &mut pb,
                size,
                rotation,
                -0.55,
                1.5,
                1.7,
                4.1,
                5.5,
                17.5,
                [210, 218, 230, 255],
                [160, 170, 184, 255],
                [132, 142, 156, 255],
                [38, 44, 54, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                -0.58,
                2.0,
                -0.25,
                3.6,
                7.2,
                15.0,
                [22, 26, 34, 255],
                [18, 22, 28, 255],
                [16, 18, 24, 255],
                [48, 56, 68, 255],
            );
            // Black 2.1mm DC Barrel Jack (West lower, VIN)
            rot_box(
                &mut pb,
                size,
                rotation,
                -0.45,
                5.4,
                2.1,
                7.6,
                5.5,
                16.0,
                [34, 38, 46, 255],
                [22, 24, 30, 255],
                [16, 18, 24, 255],
                [8, 10, 14, 255],
            );
            // Top & bottom black female pin headers aligned to D0..AREF and RESET..A5
            rot_box(
                &mut pb,
                size,
                rotation,
                0.70,
                -0.28,
                16.30,
                0.28,
                5.5,
                11.5,
                [38, 42, 50, 255],
                [24, 26, 32, 255],
                [18, 20, 26, 255],
                [10, 12, 16, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                2.70,
                7.72,
                14.30,
                8.28,
                5.5,
                11.5,
                [38, 42, 50, 255],
                [24, 26, 32, 255],
                [18, 20, 26, 255],
                [10, 12, 16, 255],
            );
            // Dual silver power-filtering SMD electrolytic cans behind DC barrel jack
            for cx_cap in [2.9_f32, 4.1_f32] {
                let (cx, cy) = rot_f(cx_cap, 6.2, size, rotation);
                let (cpx, cpy_b) = pb.iso(cx, cy, 5.6);
                let (_, cpy_t) = pb.iso(cx, cy, 11.2);
                pb.draw_shaded_cylinder(cpx, cpy_b, cpy_t, 5, 3, [196, 204, 216], 0.35, [34, 40, 50, 255]);
                pb.fill_iso_ellipse(cpx, cpy_t, 5, 3, [224, 230, 240, 255], Some([48, 54, 66, 255]));
            }
            // Centered 28-pin ATmega328P PDIP microcontroller package
            rot_box(
                &mut pb,
                size,
                rotation,
                6.4,
                3.0,
                13.6,
                5.2,
                5.5,
                11.0,
                [46, 50, 58, 255],
                [30, 34, 42, 255],
                [22, 24, 30, 255],
                [12, 14, 18, 255],
            );
            let (n_x, n_y) = rot_f(6.8, 3.4, size, rotation);
            let (nx, ny) = pb.iso(n_x, n_y, 11.4);
            pb.fill_circle(nx, ny, 2, [190, 198, 212, 220]);
            // 6-pin ICSP gold header cluster on East edge
            rot_box(
                &mut pb,
                size,
                rotation,
                15.0,
                2.8,
                16.2,
                4.8,
                5.5,
                9.8,
                [214, 178, 68, 255],
                [164, 134, 46, 255],
                [134, 108, 38, 255],
                [44, 34, 14, 255],
            );
            // 16 MHz HC-49S crystal resonator
            rot_box(
                &mut pb,
                size,
                rotation,
                3.7,
                3.5,
                5.1,
                4.7,
                5.5,
                9.5,
                [214, 222, 232, 255],
                [168, 178, 192, 255],
                [142, 152, 166, 255],
                [54, 62, 74, 255],
            );
            // Tactile Reset button (top-left corner)
            rot_box(
                &mut pb,
                size,
                rotation,
                0.7,
                0.55,
                1.6,
                1.35,
                5.5,
                9.0,
                [184, 52, 52, 255],
                [134, 38, 38, 255],
                [106, 30, 30, 255],
                [32, 14, 14, 255],
            );
            // Onboard green ON LED
            let (ox, oy) = rot_f(14.5, 4.4, size, rotation);
            let (opx, opy) = pb.iso(ox, oy, 6.2);
            pb.fill_circle(
                opx,
                opy,
                3,
                if pwr_on {
                    [34, 197, 94, 255]
                } else {
                    [28, 66, 40, 255]
                },
            );
            // Onboard yellow/amber L LED (D13 / PB5)
            let (lx, ly) = rot_f(11.6, 1.35, size, rotation);
            let (lpx, lpy) = pb.iso(lx, ly, 6.2);
            if l_on {
                pb.fill_circle(lpx, lpy, 5, [250, 204, 21, 95]);
                pb.fill_circle(lpx, lpy, 3, [253, 224, 71, 255]);
            } else {
                pb.fill_circle(lpx, lpy, 3, [92, 76, 24, 255]);
            }
        }
        ElectricalModelKind::SensorActuator(TransducerKind::Photoresistor) => {
            let (lcx, lcy) = rot_f(bcx, bcy, size, rotation);
            let (cx, cy_bot) = pb.iso(lcx, lcy, 4.5);
            let (_, cy_top) = pb.iso(lcx, lcy, 4.5 + resolved.body_height_px as f32 * 0.55);
            let r_grid = 0.5 * (dims.body_length_mm / GRID_PITCH_MM);
            let rx = (28.284 * r_grid).round().max(8.0) as i32;
            let ry = (14.142 * r_grid).round().max(4.0) as i32;
            pb.draw_shaded_cylinder(
                cx,
                cy_bot,
                cy_top,
                rx,
                ry,
                [214, 218, 226],
                0.22,
                [56, 62, 74, 255],
            );
            let face_col = match variant {
                2 => [246, 226, 186, 255],
                1 => [234, 206, 166, 255],
                _ => [226, 196, 158, 255],
            };
            pb.fill_iso_ellipse(cx, cy_top, rx, ry, face_col, Some([72, 78, 90, 255]));
            let cds_col = [184, 72, 34, 240];
            for step in -2..=2 {
                let x_off = step * (rx / 4).max(2);
                let y_span = (ry - 2).max(1);
                pb.line(
                    cx + x_off,
                    cy_top - y_span,
                    cx + x_off + 1,
                    cy_top + y_span,
                    cds_col,
                );
            }
            pb.line(cx - (rx / 2), cy_top, cx + (rx / 2), cy_top, [255, 244, 224, 120]);
        }
        ElectricalModelKind::SensorActuator(TransducerKind::OpticalMotion) => {
            rot_box(
                &mut pb,
                size,
                rotation,
                b.min_x,
                b.min_y,
                b.max_x,
                b.max_y,
                3.0,
                6.2,
                [24, 78, 152, 255],
                [18, 56, 118, 255],
                [14, 44, 96, 255],
                [10, 24, 54, 255],
            );
            let bw = b.width();
            let bh = b.height();
            rot_box(
                &mut pb,
                size,
                rotation,
                b.min_x + bw * 0.20,
                b.min_y + bh * 0.16,
                b.min_x + bw * 0.50,
                b.min_y + bh * 0.48,
                6.2,
                9.8,
                [38, 120, 214, 255],
                [28, 92, 174, 255],
                [20, 72, 144, 255],
                [12, 34, 72, 255],
            );
            rot_box(
                &mut pb,
                size,
                rotation,
                b.min_x + bw * 0.25,
                b.min_y + bh * 0.56,
                b.min_x + bw * 0.55,
                b.min_y + bh * 0.84,
                6.2,
                8.5,
                [34, 38, 48, 255],
                [24, 28, 36, 255],
                [18, 20, 28, 255],
                [8, 10, 14, 255],
            );
            for (ly, top_c, side_c) in [
                (b.min_y + bh * 0.28, [215, 228, 255, 255], [140, 168, 218, 255]),
                (b.min_y + bh * 0.72, [48, 52, 72, 255], [26, 28, 42, 255]),
            ] {
                let (cx, cy) = rot_f(b.max_x - 0.12, ly, size, rotation);
                let (px, py) = pb.iso(cx, cy, 7.0);
                pb.fill_circle(px, py, 4, side_c);
                pb.fill_circle(px, py - 1, 2, top_c);
            }
            let (sx, sy) = rot_f(b.min_x + bw * 0.12, b.max_y - bh * 0.20, size, rotation);
            let (spx, spy) = pb.iso(sx, sy, 6.4);
            if (variant & 1) == 1 {
                pb.fill_circle(spx, spy, 4, [74, 222, 128, 120]);
                pb.fill_circle(spx, spy, 2, [134, 239, 172, 255]);
            } else {
                pb.fill_circle(spx, spy, 2, [44, 92, 62, 255]);
            }
        }
        ElectricalModelKind::SensorActuator(TransducerKind::PirMotion) => {
            rot_box(
                &mut pb,
                size,
                rotation,
                b.min_x,
                b.min_y,
                b.max_x,
                b.max_y,
                3.2,
                6.5,
                [24, 114, 62, 255],
                [18, 88, 46, 255],
                [14, 70, 36, 255],
                [8, 34, 18, 255],
            );
            let (dcx, dcy) = rot_f(bcx, bcy, size, rotation);
            let (px, py_base) = pb.iso(dcx, dcy, 6.5);
            let dome_r_grid = 0.36 * (dims.body_length_mm.min(dims.body_width_mm) / GRID_PITCH_MM);
            let rx = (28.284 * dome_r_grid).round().max(12.0) as i32;
            let ry = (14.142 * dome_r_grid).round().max(6.0) as i32;
            let dome_h = (resolved.body_height_px as i32 - 6).clamp(10, 22);
            pb.draw_shaded_dome(
                px,
                py_base,
                rx,
                ry,
                dome_h,
                [238, 242, 248],
                255,
                0.28,
                [112, 124, 140, 255],
            );
            pb.line(px - rx / 2, py_base - 4, px + rx / 2, py_base - 4, [186, 198, 214, 165]);
            pb.line(px, py_base - dome_h, px, py_base + ry / 2, [186, 198, 214, 165]);
            if (variant & 1) == 1 {
                pb.fill_iso_ellipse(px, py_base - 5, rx, ry, [251, 146, 60, 82], None);
            }
        }
        ElectricalModelKind::DcMotor => {
            let (mcx, mcy) = rot_f(bcx, bcy, size, rotation);
            let (cx, cy_ground) = pb.iso(mcx, mcy, 0.0);

            let rx_grid = 0.5 * (dims.body_length_mm / GRID_PITCH_MM);
            let ry_grid = 0.5 * (dims.body_width_mm / GRID_PITCH_MM);
            let rx = (28.284 * rx_grid).round().max(10.0) as i32;
            let ry = (14.142 * ry_grid).round().max(5.0) as i32;

            pb.fill_iso_ellipse(
                cx + 1,
                cy_ground + 2,
                rx - 1,
                (ry - 1).max(3),
                [0, 0, 0, 82],
                None,
            );

            let body_h = resolved.body_height_px as f32;
            let shaft_l_px = dims.shaft.map_or(12.0, |s| (s.length_mm * 0.9).clamp(6.0, 20.0));
            let z_can_top = (body_h - shaft_l_px).max(16.0);
            let z_bell_top = (4.2 + (z_can_top - 4.2) * 0.18).max(7.0);
            let z_boss_top = z_can_top + (rx as f32 * 0.12).clamp(2.5, 5.5);
            let z_shaft_top = z_boss_top + shaft_l_px;

            let (_, cy_bell_bot) = pb.iso(mcx, mcy, 4.2);
            let (_, cy_bell_top) = pb.iso(mcx, mcy, z_bell_top);
            let (_, cy_can_top) = pb.iso(mcx, mcy, z_can_top);
            let (_, cy_boss_top) = pb.iso(mcx, mcy, z_boss_top);
            let (_, cy_shaft_top) = pb.iso(mcx, mcy, z_shaft_top);

            let bell_rx = (rx - 2).max(8);
            let bell_ry = (ry - 1).max(4);
            pb.draw_shaded_cylinder(
                cx,
                cy_bell_bot,
                cy_bell_top,
                bell_rx,
                bell_ry,
                [54, 60, 72],
                0.08,
                [18, 22, 30, 255],
            );
            pb.draw_shaded_cylinder(
                cx,
                cy_bell_bot - 1,
                cy_bell_bot - 2,
                bell_rx,
                bell_ry,
                [172, 110, 56],
                0.18,
                [36, 22, 12, 255],
            );

            pb.draw_shaded_cylinder(
                cx,
                cy_bell_top,
                cy_can_top,
                rx,
                ry,
                [152, 166, 184],
                0.36,
                [22, 28, 38, 255],
            );

            let band_bot = cy_bell_top - ((cy_bell_top - cy_can_top) as f32 * 0.34).round() as i32;
            let band_top = cy_bell_top - ((cy_bell_top - cy_can_top) as f32 * 0.62).round() as i32;
            pb.draw_shaded_cylinder(
                cx,
                band_bot,
                band_top,
                rx,
                ry,
                [98, 112, 130],
                0.22,
                [24, 30, 42, 255],
            );

            for groove_y in [cy_bell_top - 2, cy_can_top + 2] {
                for dx in -(rx - 1)..=(rx - 1) {
                    let nx = dx as f32 / rx.max(1) as f32;
                    let arc = ((1.0 - nx * nx).max(0.0).sqrt() * ry as f32).round() as i32;
                    pb.blend_px(cx + dx, groove_y + arc, [56, 66, 82, 210]);
                }
            }

            if rx >= 14 {
                let vent_y0 = cy_can_top + 4;
                let vent_y1 = (band_top - 1).max(vent_y0 + 1);
                for slot_nx in [-0.55_f32, 0.55_f32] {
                    let sx_c = cx + (slot_nx * rx as f32).round() as i32;
                    let arc = ((1.0 - slot_nx * slot_nx).max(0.0).sqrt() * ry as f32).round() as i32;
                    for vy in vent_y0..=vent_y1 {
                        pb.blend_px(sx_c, vy + arc, [30, 36, 48, 235]);
                        pb.blend_px(sx_c + 1, vy + arc, [42, 50, 66, 220]);
                    }
                }
            }

            pb.fill_iso_ellipse(
                cx,
                cy_can_top,
                rx,
                ry,
                [188, 198, 212, 255],
                Some([28, 34, 46, 255]),
            );
            for dx in -(rx - 1)..=(rx - 2) {
                let nx = dx as f32 / rx.max(1) as f32;
                let arc = ((1.0 - nx * nx).max(0.0).sqrt() * (ry - 1).max(1) as f32).round() as i32;
                if nx < 0.35 {
                    pb.blend_px(cx + dx, cy_can_top + arc, [236, 244, 252, 230]);
                }
            }
            if rx >= 14 {
                let screw_off = (rx as f32 * 0.58).round() as i32;
                pb.fill_circle(cx - screw_off, cy_can_top, 2, [54, 64, 80, 255]);
                pb.fill_circle(cx + screw_off, cy_can_top, 2, [54, 64, 80, 255]);
            }

            let boss_rx = ((rx as f32) * 0.32).round().max(5.0) as i32;
            let boss_ry = ((ry as f32) * 0.34).round().max(2.0) as i32;
            pb.draw_shaded_cylinder(
                cx,
                cy_can_top,
                cy_boss_top,
                boss_rx,
                boss_ry,
                [168, 180, 196],
                0.32,
                [26, 32, 44, 255],
            );
            pb.fill_iso_ellipse(
                cx,
                cy_boss_top,
                boss_rx,
                boss_ry,
                [198, 152, 74, 255],
                Some([58, 44, 24, 255]),
            );
            let bore_rx = (boss_rx - 1).max(2);
            let bore_ry = (boss_ry - 1).max(1);
            pb.fill_iso_ellipse(cx, cy_boss_top, bore_rx, bore_ry, [34, 40, 52, 255], None);

            let shaft_d_mm = dims.shaft.map_or(2.0, |s| s.diameter_mm);
            let s_grid = 0.5 * (shaft_d_mm / GRID_PITCH_MM);
            let shaft_rx = (28.284 * s_grid).round().max(2.0) as i32;
            let shaft_ry = (14.142 * s_grid).round().max(1.0) as i32;
            pb.draw_shaded_cylinder(
                cx,
                cy_boss_top,
                cy_shaft_top,
                shaft_rx,
                shaft_ry,
                [198, 208, 222],
                0.42,
                [30, 38, 50, 255],
            );
            pb.fill_iso_ellipse(
                cx,
                cy_shaft_top,
                shaft_rx,
                shaft_ry,
                [230, 238, 248, 255],
                Some([36, 44, 58, 255]),
            );

            let theta = if variant == 0 {
                0.65_f32
            } else {
                ((variant - 1) as f32) * (std::f32::consts::TAU / 8.0)
            };
            let rot_sin = theta.sin();
            let rot_cos = theta.cos();

            if rot_cos > -0.35 && shaft_rx >= 2 {
                let flat_dx = (rot_sin * (shaft_rx as f32 - 0.5)).round() as i32;
                let flat_y0 = cy_shaft_top + shaft_ry + 1;
                let flat_y1 = (cy_boss_top - 1).max(flat_y0 + 1);
                for fy in flat_y0..=flat_y1 {
                    pb.blend_px(cx + flat_dx, fy, [66, 78, 96, 255]);
                    if flat_dx + 1 < shaft_rx {
                        pb.blend_px(cx + flat_dx + 1, fy, [248, 252, 255, 245]);
                    }
                }
            }
            let tip_dx = (rot_sin * (shaft_rx as f32 * 0.65)).round() as i32;
            let tip_dy = (rot_cos * (shaft_ry as f32 * 0.65)).round() as i32;
            pb.blend_px(cx + tip_dx, cy_shaft_top + tip_dy, [44, 54, 70, 255]);
            if variant > 0 {
                let col_dx = (rot_sin * (boss_rx as f32 * 0.72)).round() as i32;
                let col_dy = (rot_cos * (boss_ry as f32 * 0.72)).round() as i32;
                pb.blend_px(cx + col_dx, cy_boss_top + col_dy, [250, 212, 128, 255]);
            }
        }
        ElectricalModelKind::Transformer => {
            let core_top_z = (resolved.body_height_px as f32 * 0.62).max(14.0);
            let bob_top_z = (resolved.body_height_px as f32 * 0.74).max(17.5);
            rot_box(
                &mut pb,
                size,
                rotation,
                b.min_x,
                b.min_y,
                b.max_x,
                b.max_y,
                4.0,
                core_top_z,
                [108, 118, 134, 255],
                [72, 80, 96, 255],
                [54, 62, 74, 255],
                [18, 22, 28, 255],
            );
            let bw = b.width();
            let bh = b.height();
            for step in 1..6 {
                let y_seam = b.min_y + bh * (step as f32 / 6.0);
                let (ax, ay) = rot_f(b.min_x + 0.1, y_seam, size, rotation);
                let (bx, by) = rot_f(b.max_x - 0.1, y_seam, size, rotation);
                let p0 = pb.iso(ax, ay, core_top_z + 0.2);
                let p1 = pb.iso(bx, by, core_top_z + 0.2);
                pb.line(p0.0, p0.1, p1.0, p1.1, [48, 54, 66, 210]);
            }
            for (bx0, bx1, wrap_col) in [
                (b.min_x + bw * 0.12, b.min_x + bw * 0.45, [218, 128, 58, 255]),
                (b.min_x + bw * 0.55, b.min_x + bw * 0.88, [226, 152, 54, 255]),
            ] {
                rot_box(
                    &mut pb,
                    size,
                    rotation,
                    bx0,
                    b.min_y + bh * 0.14,
                    bx1,
                    b.max_y - bh * 0.14,
                    6.0,
                    bob_top_z,
                    wrap_col,
                    [172, 96, 44, 255],
                    [142, 78, 34, 255],
                    [54, 30, 14, 255],
                );
                for w_step in 1..5 {
                    let wy = b.min_y + bh * (0.18 + 0.64 * (w_step as f32 / 5.0));
                    let (ax, ay) = rot_f(bx0 + 0.08, wy, size, rotation);
                    let (bx, by) = rot_f(bx1 - 0.08, wy, size, rotation);
                    let p0 = pb.iso(ax, ay, bob_top_z + 0.2);
                    let p1 = pb.iso(bx, by, bob_top_z + 0.2);
                    pb.line(p0.0, p0.1, p1.0, p1.1, [120, 62, 24, 210]);
                }
            }
            for &(dx, dy) in &[
                (b.min_x + bw * 0.22, b.min_y + bh * 0.22),
                (b.min_x + bw * 0.78, b.min_y + bh * 0.22),
            ] {
                let (wx, wy) = rot_f(dx, dy, size, rotation);
                let (px, py) = pb.iso(wx, wy, bob_top_z + 0.5);
                pb.fill_circle(px, py, 2, [242, 244, 248, 235]);
            }
            if variant >= 1 {
                let (cx, cy) = rot_f(bcx, bcy, size, rotation);
                let (px, py) = pb.iso(cx, cy, bob_top_z + 0.5);
                pb.fill_circle(px, py, 3, [56, 189, 248, 230]);
            }
        }
        ElectricalModelKind::OpAmp | ElectricalModelKind::DigitalGate(_) => {
            let is_not = matches!(def.electrical.model, ElectricalModelKind::DigitalGate(GateKind::Not));
            let ic_top = if is_not {
                [52, 62, 78, 255]
            } else {
                [48, 56, 72, 255]
            };
            let (bx0, by0, bx1, by1, bz1) = if is_not {
                (0.18, -0.24, 0.82, 0.24, 11.5)
            } else {
                (
                    0.35,
                    0.20,
                    (size.width as f32 - 1.35).max(0.8),
                    (size.height as f32 - 1.20).max(0.8),
                    13.5,
                )
            };
            rot_box(
                &mut pb,
                size,
                rotation,
                bx0,
                by0,
                bx1,
                by1,
                4.0,
                bz1,
                ic_top,
                [34, 40, 52, 255],
                [26, 30, 40, 255],
                [14, 16, 22, 255],
            );
            // Pin-1 circular index dimple + top laser marking line
            let (p1x, p1y) = rot_f(bx0 + 0.16, by0 + 0.16, size, rotation);
            let (p1sx, p1sy) = pb.iso(p1x, p1y, bz1 + 0.4);
            pb.fill_circle(p1sx, p1sy, 2, [196, 204, 218, 220]);

            let (cx, cy) = rot_f(
                (size.width as f32 - 1.0) * 0.5,
                (size.height as f32 - 1.0) * 0.5,
                size,
                rotation,
            );
            let (px, py) = pb.iso(cx, cy, bz1 + 0.5);
            let dot_col = if variant >= 1 {
                [34, 211, 238, 255]
            } else {
                [88, 98, 114, 220]
            };
            pb.fill_circle(px, py, 2, dot_col);
        }
        _ => {
            rot_box(
                &mut pb,
                size,
                rotation,
                0.35,
                0.20,
                (size.width as f32 - 1.35).max(0.8),
                (size.height as f32 - 1.20).max(0.8),
                4.0,
                15.0,
                [56, 64, 80, 255],
                [38, 44, 56, 255],
                [28, 34, 44, 255],
                [16, 18, 24, 255],
            );
        }
    }

    if fault_state == 1 {
        pb.apply_overload_tint();
    } else if fault_state == 2 {
        pb.apply_damaged_scorch();
    }

    pb.into_sprite(creator)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixelcircuit::core::catalog::ComponentCatalog;

    fn motor_reading(speed: f32, rpm: f64) -> ComponentDcReading {
        ComponentDcReading {
            voltage_drop: 6.0 * speed as f64,
            current_amps: 1.0 * speed as f64,
            power_watts: (6.0 * speed * speed) as f64,
            led_brightness: 0.0,
            over_current_limit: false,
            current_limited: false,
            motor_speed: speed,
            motor_rpm: rpm,
            logic_high: speed.abs() > 0.05,
            reg_status: None,
        }
    }

    #[test]
    fn motor_shaft_animation_tracks_rpm_and_stops_when_idle() {
        let catalog = ComponentCatalog::new();
        let def = catalog.by_id("dc_motor").unwrap();

        // Stopped at 0 RPM stays fixed at variant 0 across frames
        let idle = motor_reading(0.0, 0.0);
        for f in [0u64, 3, 12, 37] {
            assert_eq!(component_sprite_variant_live(def, &[], Some(&idle), 0.0, f), 0);
        }

        // Running CW cycles forward across variants 1..=8 proportional to RPM
        let fast = motor_reading(1.0, 6000.0);
        let slow = motor_reading(0.25, 1500.0);
        let f0 = component_sprite_variant_live(def, &[], Some(&fast), 0.0, 0);
        let f3 = component_sprite_variant_live(def, &[], Some(&fast), 0.0, 3);
        let f6 = component_sprite_variant_live(def, &[], Some(&fast), 0.0, 6);
        assert_eq!((f0, f3, f6), (1, 2, 3));

        // Slow motor advances fewer steps over the same frame window
        let s0 = component_sprite_variant_live(def, &[], Some(&slow), 0.0, 0);
        let s6 = component_sprite_variant_live(def, &[], Some(&slow), 0.0, 6);
        assert_eq!((s0, s6), (1, 1));
        assert_eq!(component_sprite_variant_live(def, &[], Some(&slow), 0.0, 12), 2);

        // Reverse polarity reverses rotational sequence
        let rev = motor_reading(-1.0, -6000.0);
        let r0 = component_sprite_variant_live(def, &[], Some(&rev), 0.0, 0);
        let r3 = component_sprite_variant_live(def, &[], Some(&rev), 0.0, 3);
        assert_eq!((r0, r3), (1, 8));
    }

    #[test]
    fn potentiometer_wiper_sprite_maps_zero_to_hundred_percent() {
        let catalog = ComponentCatalog::new();
        let def = catalog.by_id("potentiometer").unwrap();

        assert_eq!(component_sprite_variant_live(def, &[], None, 0.0, 0), 8);
        assert_eq!(component_sprite_variant_live(def, &[("wiper", 0.0)], None, 0.0, 0), 0);
        assert_eq!(component_sprite_variant_live(def, &[("wiper", 25.0)], None, 0.0, 0), 4);
        assert_eq!(component_sprite_variant_live(def, &[("wiper", 50.0)], None, 0.0, 0), 8);
        assert_eq!(component_sprite_variant_live(def, &[("wiper", 75.0)], None, 0.0, 0), 12);
        assert_eq!(component_sprite_variant_live(def, &[("wiper", 100.0)], None, 0.0, 0), 16);
    }
}

