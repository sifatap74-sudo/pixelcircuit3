use std::sync::Arc;

use crate::core::coord::{GridPos, GridRect, GridSize, Rotation};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BreadboardId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HoleId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RailPolarity {
    Positive,
    Negative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BreadboardKind {
    Board170,
    Board270,
    Board300,
    Board400,
    Board500,
    Board630,
    Board700,
    Board830,
    Board1660,
    Board2390,
    Board3220,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardSection {
    RailPair(&'static str),
    Bank(usize),
}

#[derive(Debug, Clone, Copy)]
pub struct BreadboardSpec {
    pub columns: i32,
    pub rail_groups: i32,
    pub split_rails: bool,
    pub grid_size: GridSize,
    pub sections: &'static [BoardSection],
}

const SEC_NO_RAILS_1: &[BoardSection] = &[BoardSection::Bank(0)];
const SEC_TOP_RAIL_1: &[BoardSection] = &[BoardSection::RailPair("TOP"), BoardSection::Bank(0)];
const SEC_DUAL_RAIL_1: &[BoardSection] = &[
    BoardSection::RailPair("TOP"),
    BoardSection::Bank(0),
    BoardSection::RailPair("BOT"),
];
const SEC_TWIN_1660: &[BoardSection] = &[
    BoardSection::RailPair("TOP"),
    BoardSection::Bank(0),
    BoardSection::RailPair("MID1"),
    BoardSection::RailPair("MID2"),
    BoardSection::Bank(1),
    BoardSection::RailPair("BOT"),
];
const SEC_TRIPLE_2390: &[BoardSection] = &[
    BoardSection::RailPair("TOP"),
    BoardSection::Bank(0),
    BoardSection::RailPair("MID1"),
    BoardSection::Bank(1),
    BoardSection::RailPair("MID2"),
    BoardSection::RailPair("MID3"),
    BoardSection::Bank(2),
    BoardSection::RailPair("BOT"),
];
const SEC_QUAD_3220: &[BoardSection] = &[
    BoardSection::RailPair("TOP"),
    BoardSection::Bank(0),
    BoardSection::RailPair("MID1"),
    BoardSection::RailPair("MID2"),
    BoardSection::Bank(1),
    BoardSection::RailPair("MID3"),
    BoardSection::RailPair("MID4"),
    BoardSection::Bank(2),
    BoardSection::RailPair("MID5"),
    BoardSection::Bank(3),
    BoardSection::RailPair("BOT"),
];

impl BreadboardKind {
    pub const ALL: [Self; 11] = [
        Self::Board170,
        Self::Board270,
        Self::Board300,
        Self::Board400,
        Self::Board500,
        Self::Board630,
        Self::Board700,
        Self::Board830,
        Self::Board1660,
        Self::Board2390,
        Self::Board3220,
    ];

    pub const fn def_id(self) -> &'static str {
        match self {
            Self::Board170 => "breadboard_170",
            Self::Board270 => "breadboard_270",
            Self::Board300 => "breadboard_300",
            Self::Board400 => "breadboard_400",
            Self::Board500 => "breadboard_500",
            Self::Board630 => "breadboard_630",
            Self::Board700 => "breadboard_700",
            Self::Board830 => "breadboard_830",
            Self::Board1660 => "breadboard_1660",
            Self::Board2390 => "breadboard_2390",
            Self::Board3220 => "breadboard_3220",
        }
    }

    pub fn from_def_id(def_id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.def_id() == def_id)
    }

    pub const fn persistence_id(self) -> &'static str {
        match self {
            Self::Board170 => "170",
            Self::Board270 => "270",
            Self::Board300 => "300",
            Self::Board400 => "400",
            Self::Board500 => "500",
            Self::Board630 => "630",
            Self::Board700 => "700",
            Self::Board830 => "830",
            Self::Board1660 => "1660",
            Self::Board2390 => "2390",
            Self::Board3220 => "3220",
        }
    }

    pub fn from_persistence_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.persistence_id() == id)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Board170 => "170-Point Mini Breadboard",
            Self::Board270 => "270-Point Compact Breadboard",
            Self::Board300 => "300-Point Single-Rail Breadboard",
            Self::Board400 => "400-Point Breadboard",
            Self::Board500 => "500-Point Mid Breadboard",
            Self::Board630 => "630-Point Terminal Strip",
            Self::Board700 => "700-Point Split-Rail Breadboard",
            Self::Board830 => "830-Point Breadboard",
            Self::Board1660 => "1660-Point Twin Lab Breadboard",
            Self::Board2390 => "2390-Point Triple Lab Breadboard",
            Self::Board3220 => "3220-Point Quad Master Breadboard",
        }
    }

    pub const fn spec(self) -> BreadboardSpec {
        match self {
            Self::Board170 => BreadboardSpec {
                columns: 17,
                rail_groups: 0,
                split_rails: false,
                grid_size: GridSize::new(21, 16),
                sections: SEC_NO_RAILS_1,
            },
            Self::Board270 => BreadboardSpec {
                columns: 27,
                rail_groups: 0,
                split_rails: false,
                grid_size: GridSize::new(31, 16),
                sections: SEC_NO_RAILS_1,
            },
            Self::Board300 => BreadboardSpec {
                columns: 25,
                rail_groups: 5,
                split_rails: false,
                grid_size: GridSize::new(34, 18),
                sections: SEC_TOP_RAIL_1,
            },
            Self::Board400 => BreadboardSpec {
                columns: 30,
                rail_groups: 5,
                split_rails: false,
                grid_size: GridSize::new(34, 20),
                sections: SEC_DUAL_RAIL_1,
            },
            Self::Board500 => BreadboardSpec {
                columns: 42,
                rail_groups: 8,
                split_rails: false,
                grid_size: GridSize::new(52, 18),
                sections: SEC_TOP_RAIL_1,
            },
            Self::Board630 => BreadboardSpec {
                columns: 63,
                rail_groups: 0,
                split_rails: false,
                grid_size: GridSize::new(67, 16),
                sections: SEC_NO_RAILS_1,
            },
            Self::Board700 => BreadboardSpec {
                columns: 54,
                rail_groups: 8,
                split_rails: true,
                grid_size: GridSize::new(58, 20),
                sections: SEC_DUAL_RAIL_1,
            },
            Self::Board830 => BreadboardSpec {
                columns: 63,
                rail_groups: 10,
                split_rails: true,
                grid_size: GridSize::new(67, 20),
                sections: SEC_DUAL_RAIL_1,
            },
            Self::Board1660 => BreadboardSpec {
                columns: 63,
                rail_groups: 10,
                split_rails: true,
                grid_size: GridSize::new(67, 39),
                sections: SEC_TWIN_1660,
            },
            Self::Board2390 => BreadboardSpec {
                columns: 63,
                rail_groups: 10,
                split_rails: true,
                grid_size: GridSize::new(67, 55),
                sections: SEC_TRIPLE_2390,
            },
            Self::Board3220 => BreadboardSpec {
                columns: 63,
                rail_groups: 10,
                split_rails: true,
                grid_size: GridSize::new(67, 74),
                sections: SEC_QUAD_3220,
            },
        }
    }

    pub const fn columns(self) -> i32 {
        self.spec().columns
    }

    pub const fn grid_size(self) -> GridSize {
        self.spec().grid_size
    }

    pub const fn has_split_rails(self) -> bool {
        self.spec().split_rails
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreadboardHole {
    pub id: HoleId,
    pub label: String,
    pub local_pos: GridPos,
    pub internal_net_group: u16,
    pub rail_polarity: Option<RailPolarity>,
}

#[derive(Debug, Clone, Copy)]
pub struct RailStripeSegment {
    pub polarity: RailPolarity,
    pub y_line: f32,
    pub x_start: f32,
    pub x_end: f32,
}

#[derive(Debug, Clone)]
pub struct BreadboardLayout {
    pub kind: BreadboardKind,
    pub holes: Vec<BreadboardHole>,
    pub trenches: Vec<(i32, i32)>,
    pub rail_stripes: Vec<RailStripeSegment>,
    flat_grid: Vec<Option<HoleId>>,
    grid_w: i32,
}

impl BreadboardLayout {
    pub fn build(kind: BreadboardKind) -> Self {
        let spec = kind.spec();
        let size = spec.grid_size;
        let mut flat_grid = vec![None; (size.width * size.height) as usize];

        let mut rail_pair_count = 0usize;
        let mut bank_count = 0usize;
        for sec in spec.sections {
            match sec {
                BoardSection::RailPair(_) => rail_pair_count += 1,
                BoardSection::Bank(_) => bank_count += 1,
            }
        }
        let est_holes =
            bank_count * (spec.columns as usize) * 10 + rail_pair_count * (spec.rail_groups as usize) * 10;
        let mut holes = Vec::with_capacity(est_holes);
        let mut trenches = Vec::with_capacity(bank_count);
        let mut rail_stripes = Vec::with_capacity(rail_pair_count * 4);

        let mut next_id: u16 = 0;
        let mut next_group: u16 = 0;
        let mut cursor_y = if rail_pair_count == 0 { 2 } else { 1 };

        for (sec_idx, &sec) in spec.sections.iter().enumerate() {
            if sec_idx > 0 {
                cursor_y += 1; // 1-row separator between sections
            }
            match sec {
                BoardSection::RailPair(prefix) => {
                    let y_pos = cursor_y;
                    let y_neg = cursor_y + 1;
                    let num_groups = spec.rail_groups;
                    let split_at = num_groups / 2;

                    for &(suffix, y, polarity) in
                        &[("+", y_pos, RailPolarity::Positive), ("-", y_neg, RailPolarity::Negative)]
                    {
                        let left_group = next_group;
                        next_group += 1;
                        let right_group = if spec.split_rails {
                            let g = next_group;
                            next_group += 1;
                            g
                        } else {
                            left_group
                        };

                        let mut rail_idx = 1usize;
                        let mut left_max_x = 2.0_f32;
                        let mut right_min_x = f32::MAX;
                        let mut right_max_x = 2.0_f32;

                        for g in 0..num_groups {
                            let extra_split = if spec.split_rails && g >= split_at { 3 } else { 0 };
                            let base_x = 2 + g * 6 + extra_split;
                            let is_right = spec.split_rails && g >= split_at;
                            let net_group = if is_right { right_group } else { left_group };
                            for offset in 0..5 {
                                let pos = GridPos::new(base_x + offset, y);
                                let id = HoleId(next_id);
                                flat_grid[(pos.y * size.width + pos.x) as usize] = Some(id);
                                holes.push(BreadboardHole {
                                    id,
                                    label: format!("{prefix}{suffix}{rail_idx}"),
                                    local_pos: pos,
                                    internal_net_group: net_group,
                                    rail_polarity: Some(polarity),
                                });
                                if is_right {
                                    right_min_x = right_min_x.min(pos.x as f32);
                                    right_max_x = right_max_x.max(pos.x as f32);
                                } else {
                                    left_max_x = left_max_x.max(pos.x as f32);
                                }
                                next_id += 1;
                                rail_idx += 1;
                            }
                        }

                        let stripe_y = match polarity {
                            RailPolarity::Positive => y as f32 - 0.6,
                            RailPolarity::Negative => y as f32 + 0.55,
                        };
                        if spec.split_rails && right_min_x < f32::MAX {
                            rail_stripes.push(RailStripeSegment {
                                polarity,
                                y_line: stripe_y,
                                x_start: 1.5,
                                x_end: left_max_x + 0.8,
                            });
                            rail_stripes.push(RailStripeSegment {
                                polarity,
                                y_line: stripe_y,
                                x_start: right_min_x - 0.6,
                                x_end: right_max_x + 0.8,
                            });
                        } else if num_groups > 0 {
                            rail_stripes.push(RailStripeSegment {
                                polarity,
                                y_line: stripe_y,
                                x_start: 1.5,
                                x_end: (left_max_x + 0.8).max(size.width as f32 - 2.0),
                            });
                        }
                    }

                    cursor_y += 2;
                }
                BoardSection::Bank(bank_idx) => {
                    let top_rows = [
                        ('A', cursor_y),
                        ('B', cursor_y + 1),
                        ('C', cursor_y + 2),
                        ('D', cursor_y + 3),
                        ('E', cursor_y + 4),
                    ];
                    let trench_y0 = cursor_y + 5;
                    let trench_y1 = cursor_y + 6;
                    let bot_rows = [
                        ('F', cursor_y + 7),
                        ('G', cursor_y + 8),
                        ('H', cursor_y + 9),
                        ('I', cursor_y + 10),
                        ('J', cursor_y + 11),
                    ];
                    trenches.push((trench_y0, trench_y1));

                    for col in 0..spec.columns {
                        let x = 2 + col;
                        let col_num = col + 1;

                        let top_group = next_group;
                        next_group += 1;
                        for &(row_ch, y) in &top_rows {
                            let pos = GridPos::new(x, y);
                            let id = HoleId(next_id);
                            flat_grid[(pos.y * size.width + pos.x) as usize] = Some(id);
                            let label = if bank_idx == 0 {
                                format!("{row_ch}{col_num}")
                            } else {
                                format!("B{}:{}{}", bank_idx + 1, row_ch, col_num)
                            };
                            holes.push(BreadboardHole {
                                id,
                                label,
                                local_pos: pos,
                                internal_net_group: top_group,
                                rail_polarity: None,
                            });
                            next_id += 1;
                        }

                        let bot_group = next_group;
                        next_group += 1;
                        for &(row_ch, y) in &bot_rows {
                            let pos = GridPos::new(x, y);
                            let id = HoleId(next_id);
                            flat_grid[(pos.y * size.width + pos.x) as usize] = Some(id);
                            let label = if bank_idx == 0 {
                                format!("{row_ch}{col_num}")
                            } else {
                                format!("B{}:{}{}", bank_idx + 1, row_ch, col_num)
                            };
                            holes.push(BreadboardHole {
                                id,
                                label,
                                local_pos: pos,
                                internal_net_group: bot_group,
                                rail_polarity: None,
                            });
                            next_id += 1;
                        }
                    }

                    cursor_y += 12;
                }
            }
        }

        Self {
            kind,
            holes,
            trenches,
            rail_stripes,
            flat_grid,
            grid_w: size.width,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BreadboardInstance {
    pub id: BreadboardId,
    pub kind: BreadboardKind,
    pub designator: String,
    pub origin: GridPos,
    pub rotation: Rotation,
    pub locked: bool,
    layout: Arc<BreadboardLayout>,
}

impl BreadboardInstance {
    pub fn new(
        id: BreadboardId,
        kind: BreadboardKind,
        designator: String,
        origin: GridPos,
        rotation: Rotation,
    ) -> Self {
        Self {
            id,
            kind,
            designator,
            origin,
            rotation,
            locked: false,
            layout: Arc::new(BreadboardLayout::build(kind)),
        }
    }

    pub fn holes(&self) -> &[BreadboardHole] {
        &self.layout.holes
    }

    pub fn hole(&self, id: HoleId) -> Option<&BreadboardHole> {
        self.layout.holes.get(id.0 as usize)
    }

    pub fn world_bounds(&self) -> GridRect {
        let sz = self.rotation.rotated_size(self.kind.grid_size());
        GridRect::new(
            self.origin.x,
            self.origin.y,
            self.origin.x + sz.width - 1,
            self.origin.y + sz.height - 1,
        )
    }

    pub fn hole_world_pos(&self, id: HoleId) -> Option<GridPos> {
        let hole = self.hole(id)?;
        let rotated = self.rotation.rotate_local(hole.local_pos, self.kind.grid_size());
        Some(self.origin.offset(rotated.x, rotated.y))
    }

    pub fn hole_at_world_pos(&self, world: GridPos) -> Option<&BreadboardHole> {
        if !self.world_bounds().contains(world) {
            return None;
        }
        let size = self.kind.grid_size();
        let dx = world.x - self.origin.x;
        let dy = world.y - self.origin.y;
        let local = match self.rotation {
            Rotation::Deg0 => GridPos::new(dx, dy),
            Rotation::Deg90 => GridPos::new(dy, size.height - 1 - dx),
            Rotation::Deg180 => GridPos::new(size.width - 1 - dx, size.height - 1 - dy),
            Rotation::Deg270 => GridPos::new(size.width - 1 - dy, dx),
        };
        if local.x < 0 || local.y < 0 || local.x >= size.width || local.y >= size.height {
            return None;
        }
        let idx = (local.y * self.layout.grid_w + local.x) as usize;
        self.layout
            .flat_grid
            .get(idx)
            .and_then(|opt| *opt)
            .and_then(|id| self.hole(id))
    }

    pub fn connected_holes(&self, id: HoleId) -> Vec<HoleId> {
        let Some(target) = self.hole(id) else {
            return Vec::new();
        };
        let group = target.internal_net_group;
        self.layout
            .holes
            .iter()
            .filter(|h| h.internal_net_group == group)
            .map(|h| h.id)
            .collect()
    }
}
