use crate::core::coord::{CardinalDir, GridPos, GridRect, GridSize, Rotation};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PinId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinGeometry {
    pub id: PinId,
    pub name: &'static str,
    pub local_pos: GridPos,
    pub exit_dir: CardinalDir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldPin {
    pub id: PinId,
    pub name: &'static str,
    pub pos: GridPos,
    pub exit_dir: CardinalDir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalFootprint {
    pub size: GridSize,
    pub body_height_px: u16,
    pub pins: &'static [PinGeometry],
}

impl PhysicalFootprint {
    pub const fn rotated_size(&self, rotation: Rotation) -> GridSize {
        rotation.rotated_size(self.size)
    }

    pub const fn world_bounds(&self, origin: GridPos, rotation: Rotation) -> GridRect {
        let rsize = self.rotated_size(rotation);
        GridRect::new(
            origin.x,
            origin.y,
            origin.x + rsize.width - 1,
            origin.y + rsize.height - 1,
        )
    }

    pub fn world_pin_pos(
        &self,
        origin: GridPos,
        rotation: Rotation,
        pin_id: PinId,
    ) -> Option<GridPos> {
        self.pins.iter().find(|p| p.id == pin_id).map(|pin| {
            let rotated = rotation.rotate_local(pin.local_pos, self.size);
            origin.offset(rotated.x, rotated.y)
        })
    }

    pub fn world_pin_dir(&self, rotation: Rotation, pin_id: PinId) -> Option<CardinalDir> {
        self.pins
            .iter()
            .find(|p| p.id == pin_id)
            .map(|pin| pin.exit_dir.rotate(rotation))
    }

    pub fn world_pins(&self, origin: GridPos, rotation: Rotation) -> Vec<WorldPin> {
        self.world_pins_scaled(origin, rotation, 1.0)
    }

    pub fn scaled_pin_local(&self, local_pos: GridPos, scale: f32) -> GridPos {
        if (scale - 1.0).abs() < 1e-4 {
            return local_pos;
        }
        let s = scale.max(0.25);
        GridPos::new(
            (local_pos.x as f32 * s).round() as i32,
            (local_pos.y as f32 * s).round() as i32,
        )
    }

    pub fn scaled_size(&self, scale: f32) -> GridSize {
        if (scale - 1.0).abs() < 1e-4 {
            return self.size;
        }
        let s = scale.max(0.25);
        let mut max_x = ((self.size.width - 1).max(0) as f32 * s).round() as i32;
        let mut max_y = ((self.size.height - 1).max(0) as f32 * s).round() as i32;
        for pin in self.pins {
            let sp = self.scaled_pin_local(pin.local_pos, s);
            max_x = max_x.max(sp.x);
            max_y = max_y.max(sp.y);
        }
        GridSize::new((max_x + 1).max(1), (max_y + 1).max(1))
    }

    pub fn rotated_size_scaled(&self, rotation: Rotation, scale: f32) -> GridSize {
        rotation.rotated_size(self.scaled_size(scale))
    }

    pub fn world_bounds_scaled(&self, origin: GridPos, rotation: Rotation, scale: f32) -> GridRect {
        let rsize = self.rotated_size_scaled(rotation, scale);
        GridRect::new(
            origin.x,
            origin.y,
            origin.x + rsize.width - 1,
            origin.y + rsize.height - 1,
        )
    }

    pub fn world_pin_pos_scaled(
        &self,
        origin: GridPos,
        rotation: Rotation,
        scale: f32,
        pin_id: PinId,
    ) -> Option<GridPos> {
        let sz = self.scaled_size(scale);
        self.pins.iter().find(|p| p.id == pin_id).map(|pin| {
            let local = self.scaled_pin_local(pin.local_pos, scale);
            let rotated = rotation.rotate_local(local, sz);
            origin.offset(rotated.x, rotated.y)
        })
    }

    pub fn world_pins_scaled(
        &self,
        origin: GridPos,
        rotation: Rotation,
        scale: f32,
    ) -> Vec<WorldPin> {
        let sz = self.scaled_size(scale);
        self.pins
            .iter()
            .map(|pin| {
                let local = self.scaled_pin_local(pin.local_pos, scale);
                let rotated = rotation.rotate_local(local, sz);
                WorldPin {
                    id: pin.id,
                    name: pin.name,
                    pos: origin.offset(rotated.x, rotated.y),
                    exit_dir: pin.exit_dir.rotate(rotation),
                }
            })
            .collect()
    }
}

/// Real-world breadboard hole pitch: 0.1 inches = 2.54 mm.
pub const GRID_PITCH_MM: f32 = 2.54;

/// Mechanical rotating shaft dimensions in millimetres (applicable to motors & rotary pots).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShaftDimensionsMm {
    pub diameter_mm: f32,
    pub length_mm: f32,
}

impl ShaftDimensionsMm {
    pub const fn new(diameter_mm: f32, length_mm: f32) -> Self {
        Self {
            diameter_mm,
            length_mm,
        }
    }
}

/// Physical package envelope in real-world millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalDimensionsMm {
    /// Longest housing dimension along local X (Deg0) or diameter for vertical round cans.
    pub body_length_mm: f32,
    /// Width / depth / diameter perpendicular to length along local Y (Deg0).
    pub body_width_mm: f32,
    /// Standing height above PCB/breadboard plane along +Z.
    pub body_height_mm: f32,
    /// Primary breadboard / PCB terminal lead pitch in millimetres (2.54 mm = 1 hole).
    pub pin_pitch_mm: f32,
    /// Vertical standoff clearance beneath body when seated on formed leads (mm).
    /// Non-zero for elevated radial LEDs, disc ceramics, and LDR cells that can clear flat 1/4W resistors.
    pub lead_clearance_mm: f32,
    /// Optional mechanical shaft geometry (e.g. DC motors).
    pub shaft: Option<ShaftDimensionsMm>,
}

impl PhysicalDimensionsMm {
    pub const fn new(
        body_length_mm: f32,
        body_width_mm: f32,
        body_height_mm: f32,
        pin_pitch_mm: f32,
    ) -> Self {
        Self {
            body_length_mm,
            body_width_mm,
            body_height_mm,
            pin_pitch_mm,
            lead_clearance_mm: 0.0,
            shaft: None,
        }
    }

    pub const fn elevated(
        body_length_mm: f32,
        body_width_mm: f32,
        body_height_mm: f32,
        pin_pitch_mm: f32,
        lead_clearance_mm: f32,
    ) -> Self {
        Self {
            body_length_mm,
            body_width_mm,
            body_height_mm,
            pin_pitch_mm,
            lead_clearance_mm,
            shaft: None,
        }
    }

    pub const fn with_shaft(mut self, diameter_mm: f32, length_mm: f32) -> Self {
        self.shaft = Some(ShaftDimensionsMm::new(diameter_mm, length_mm));
        self
    }

    pub fn summary_mm(&self) -> String {
        if let Some(sh) = self.shaft {
            format!(
                "{:.1}x{:.1}x{:.1}mm (Shaft Ø{:.1}x{:.1}mm)",
                self.body_length_mm,
                self.body_width_mm,
                self.body_height_mm,
                sh.diameter_mm,
                sh.length_mm
            )
        } else {
            format!(
                "{:.1}x{:.1}x{:.1}mm | Pitch {:.2}mm",
                self.body_length_mm, self.body_width_mm, self.body_height_mm, self.pin_pitch_mm
            )
        }
    }
}

/// Continuous world-space or local-space bounding box in grid coordinates (`1.0 = 2.54 mm`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridBoundsF {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl GridBoundsF {
    pub const fn new(min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Self {
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub fn from_grid_rect(rect: GridRect, pad: f32) -> Self {
        Self {
            min_x: rect.min_x as f32 - pad,
            min_y: rect.min_y as f32 - pad,
            max_x: rect.max_x as f32 + pad,
            max_y: rect.max_y as f32 + pad,
        }
    }

    pub fn center(self) -> (f32, f32) {
        (0.5 * (self.min_x + self.max_x), 0.5 * (self.min_y + self.max_y))
    }

    pub fn width(self) -> f32 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(self) -> f32 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn contains_f(self, gx: f32, gy: f32) -> bool {
        gx >= self.min_x && gx <= self.max_x && gy >= self.min_y && gy <= self.max_y
    }

    pub fn overlaps_with_margin(self, other: Self, margin: f32) -> bool {
        (self.min_x + margin) < (other.max_x - margin)
            && (self.max_x - margin) > (other.min_x + margin)
            && (self.min_y + margin) < (other.max_y - margin)
            && (self.max_y - margin) > (other.min_y + margin)
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }
}

/// Rotates a continuous point `(lx, ly)` inside a footprint reference frame `size`,
/// matching `Rotation::rotate_local` at integer grid points.
pub fn rotate_local_f32(lx: f32, ly: f32, size: GridSize, rotation: Rotation) -> (f32, f32) {
    let w1 = (size.width - 1).max(0) as f32;
    let h1 = (size.height - 1).max(0) as f32;
    match rotation {
        Rotation::Deg0 => (lx, ly),
        Rotation::Deg90 => (h1 - ly, lx),
        Rotation::Deg180 => (w1 - lx, h1 - ly),
        Rotation::Deg270 => (ly, w1 - lx),
    }
}

/// Variant- and datasheet-resolved footprint separating electrical terminals, physical body box,
/// and real-world metric dimensions.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedFootprint {
    /// Grid span bounding the pin array in Deg0 orientation (anchor frame for `rotate_local`).
    pub size: GridSize,
    /// Visual/thermal Z height in pixels (`~ 1..1.2 px / mm` + lead lift).
    pub body_height_px: u16,
    /// Exact Deg0 local pin coordinates and exit directions (`2.54 mm` grid pitch).
    pub pins: Vec<PinGeometry>,
    /// Manufacturer-backed package envelope in millimetres.
    pub dimensions_mm: PhysicalDimensionsMm,
    /// Continuous local physical housing bounds in grid units (`2.54 mm = 1.0`), Deg0 frame.
    pub local_body_bounds: GridBoundsF,
}

impl ResolvedFootprint {
    pub fn rotated_size(&self, rotation: Rotation) -> GridSize {
        rotation.rotated_size(self.size)
    }

    pub fn world_pins(&self, origin: GridPos, rotation: Rotation) -> Vec<WorldPin> {
        self.pins
            .iter()
            .map(|pin| {
                let rotated = rotation.rotate_local(pin.local_pos, self.size);
                WorldPin {
                    id: pin.id,
                    name: pin.name,
                    pos: origin.offset(rotated.x, rotated.y),
                    exit_dir: pin.exit_dir.rotate(rotation),
                }
            })
            .collect()
    }

    pub fn world_pin_pos(
        &self,
        origin: GridPos,
        rotation: Rotation,
        pin_id: PinId,
    ) -> Option<GridPos> {
        self.pins.iter().find(|p| p.id == pin_id).map(|pin| {
            let rotated = rotation.rotate_local(pin.local_pos, self.size);
            origin.offset(rotated.x, rotated.y)
        })
    }

    pub fn world_pin_bounds(&self, origin: GridPos, rotation: Rotation) -> GridRect {
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for pin in &self.pins {
            let r = rotation.rotate_local(pin.local_pos, self.size);
            let wp = origin.offset(r.x, r.y);
            min_x = min_x.min(wp.x);
            min_y = min_y.min(wp.y);
            max_x = max_x.max(wp.x);
            max_y = max_y.max(wp.y);
        }
        if min_x > max_x {
            let rsz = self.rotated_size(rotation);
            return GridRect::new(
                origin.x,
                origin.y,
                origin.x + rsz.width - 1,
                origin.y + rsz.height - 1,
            );
        }
        GridRect::new(min_x, min_y, max_x, max_y)
    }

    pub fn world_body_bounds_f(&self, origin: GridPos, rotation: Rotation) -> GridBoundsF {
        let (x0, y0) = rotate_local_f32(
            self.local_body_bounds.min_x,
            self.local_body_bounds.min_y,
            self.size,
            rotation,
        );
        let (x1, y1) = rotate_local_f32(
            self.local_body_bounds.max_x,
            self.local_body_bounds.max_y,
            self.size,
            rotation,
        );
        GridBoundsF::new(
            origin.x as f32 + x0.min(x1),
            origin.y as f32 + y0.min(y1),
            origin.x as f32 + x0.max(x1),
            origin.y as f32 + y0.max(y1),
        )
    }

    /// Combined selection/hit bounds enclosing both physical housing and exposed lead tips.
    pub fn world_total_bounds_f(&self, origin: GridPos, rotation: Rotation) -> GridBoundsF {
        let body = self.world_body_bounds_f(origin, rotation);
        let pins = GridBoundsF::from_grid_rect(self.world_pin_bounds(origin, rotation), 0.35);
        body.union(pins)
    }

    /// Count of distinct breadboard / grid hole coordinates occupied by terminals.
    pub fn hole_count(&self) -> usize {
        self.pins.len()
    }
}
