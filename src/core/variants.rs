/// Datasheet-backed component physical package and electrical rating variants.
///
/// Every variant table encodes real-world package dimensions, power/voltage/current
/// limits, and optical/magnetic/mechanical characteristics from standard manufacturer
/// datasheets so changing a component's variant alters both its physical footprint
/// and its real simulated operating envelope.

use crate::core::breadboard::BreadboardKind;
use crate::core::coord::{GridPos, GridSize};
use crate::core::geometry::{
    GridBoundsF, PhysicalDimensionsMm, PhysicalFootprint, PinGeometry, PinId, ResolvedFootprint,
    GRID_PITCH_MM,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SemiconductorPackage {
    To92,
    To18,
    To126,
    To220,
    To247,
    Sot23,
}

impl SemiconductorPackage {
    pub const fn short_name(self) -> &'static str {
        match self {
            Self::To92 => "TO-92",
            Self::To18 => "TO-18",
            Self::To126 => "TO-126",
            Self::To220 => "TO-220",
            Self::To247 => "TO-247",
            Self::Sot23 => "SOT-23",
        }
    }

    pub const fn pinout_orientation_hint(self) -> &'static str {
        match self {
            Self::To92 => "Flat face forward, leads down (Left->Right)",
            Self::To18 => "Metal can tab near Pin 1 (Triangle E-B-C)",
            Self::To126 => "Marked face forward, leads down (Left->Right)",
            Self::To220 | Self::To247 => "Front mold facing forward, tab back, leads down",
            Self::Sot23 => "Top view SMD gull-wing (1-2 bottom, 3 top; 2.54mm breakout)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BjtVariantProfile {
    pub is_darlington: bool,
    pub v_ceo_max: f64,
    pub v_cbo_max: f64,
    pub v_ebo_max: f64,
    pub beta_nom: f64,
    pub ic_low_corner_a: f64,
    pub ic_knee_high_a: f64,
    pub v_be_on_nom: f64,
    pub v_bc_on_nom: f64,
    pub r_be_series: f64,
    pub r_be_shunt_ohms: Option<f64>,
    pub early_v_af: f64,
    pub r_theta_ja_c_per_w: f64,
    pub c_th_j_per_c: f64,
    pub t_junction_max_c: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MosfetVariantProfile {
    pub v_dss_max: f64,
    pub v_gs_max: f64,
    pub v_th_typ: f64,
    pub v_th_min: f64,
    pub v_th_max: f64,
    pub rds_on_nom: f64,
    pub v_gs_test_v: f64,
    pub rds_temp_coeff_per_c: f64,
    pub c_iss_pf: f64,
    pub q_g_nc: f64,
    pub body_diode_vf: f64,
    pub r_theta_ja_c_per_w: f64,
    pub c_th_j_per_c: f64,
    pub t_junction_max_c: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComponentVariantSpec {
    pub code: &'static str,
    pub label: &'static str,
    pub package_name: &'static str,
    /// Grid footprint multiplier aligned with `PhysicalFootprint::scaled_pin_local`
    pub size_scale: f32,
    /// Physical package dimensions (mm) from datasheet / mechanical drawings
    pub dimensions_mm: PhysicalDimensionsMm,
    /// Continuous power dissipation rating (Watts)
    pub max_power_watts: Option<f64>,
    /// Maximum working or reverse breakdown voltage (Volts)
    pub max_voltage: Option<f64>,
    /// Continuous current rating or nominal operating current (Amps)
    pub max_current: Option<f64>,
    /// LED nominal current parameter value (`i_nom`, Amps)
    pub led_i_nom: Option<f64>,
    /// LED luminous intensity at `led_i_nom` (millicandela, datasheet typ)
    pub luminous_mcd: Option<f64>,
    /// LED full 50% beam angle in degrees
    pub viewing_angle_deg: Option<f32>,
    /// Transformer apparent power rating (VA)
    pub va_rating: Option<f64>,
    /// Transformer turns ratio Np:Ns (>1 = step-down, 1 = isolation, <1 = step-up)
    pub default_turns_ratio: Option<f64>,
    /// Transformer nominal winding series resistance per side (Ohms)
    pub winding_r_ohms: Option<f64>,
    /// Transformer primary magnetizing inductance L_m (Henries)
    pub magnetizing_l_h: Option<f64>,
    /// DC Motor nominal voltage (Volts)
    pub motor_v_nom: Option<f64>,
    /// DC Motor armature resistance (Ohms)
    pub motor_r_arm: Option<f64>,
    /// DC Motor unloaded speed at nominal voltage (RPM)
    pub motor_rpm_nom: Option<f64>,
    /// Capacitor representative capacitance (Farads)
    pub cap_farads: Option<f64>,
    /// Capacitor representative ESR (Ohms)
    pub cap_esr_ohms: Option<f64>,
    /// Semiconductor manufacturer name
    pub manufacturer: Option<&'static str>,
    /// Semiconductor device part number
    pub part_number: Option<&'static str>,
    /// Semiconductor package style
    pub semi_pkg: Option<SemiconductorPackage>,
    /// Physical pin slot mapping `(electrical PinId.0, pin symbol)`
    pub pin_map: Option<[(u8, &'static str); 3]>,
    /// Datasheet-backed BJT operating & thermal profile
    pub bjt_profile: Option<BjtVariantProfile>,
    /// Datasheet-backed MOSFET operating & thermal profile
    pub mosfet_profile: Option<MosfetVariantProfile>,
    /// Manufacturer / series reference
    pub datasheet_note: &'static str,
}

impl ComponentVariantSpec {
    const fn empty(
        code: &'static str,
        label: &'static str,
        package_name: &'static str,
        size_scale: f32,
        dimensions_mm: PhysicalDimensionsMm,
        datasheet_note: &'static str,
    ) -> Self {
        Self {
            code,
            label,
            package_name,
            size_scale,
            dimensions_mm,
            max_power_watts: None,
            max_voltage: None,
            max_current: None,
            led_i_nom: None,
            luminous_mcd: None,
            viewing_angle_deg: None,
            va_rating: None,
            default_turns_ratio: None,
            winding_r_ohms: None,
            magnetizing_l_h: None,
            motor_v_nom: None,
            motor_r_arm: None,
            motor_rpm_nom: None,
            cap_farads: None,
            cap_esr_ohms: None,
            manufacturer: None,
            part_number: None,
            semi_pkg: None,
            pin_map: None,
            bjt_profile: None,
            mosfet_profile: None,
            datasheet_note,
        }
    }
}

pub static RESISTOR_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(0.125),
        max_voltage: Some(150.0),
        ..ComponentVariantSpec::empty(
            "R-0125W",
            "1/8W Carbon Film (0204)",
            "Axial 0204 (1.7x3.2mm)",
            0.5,
            PhysicalDimensionsMm::new(3.2, 1.7, 1.7, 2.54),
            "Yageo CFR-12JR-52 (0.125W @ 70C, 150V max, 3.2x1.7mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.25),
        max_voltage: Some(250.0),
        ..ComponentVariantSpec::empty(
            "R-025W",
            "1/4W Carbon Film (0207)",
            "Axial 0207 (2.3x6.3mm)",
            1.0,
            PhysicalDimensionsMm::new(6.3, 2.3, 2.3, 5.08),
            "Yageo CFR-25JT-52 (0.25W @ 70C, 250V max, 6.3x2.3mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_voltage: Some(350.0),
        ..ComponentVariantSpec::empty(
            "R-050W",
            "1/2W Carbon Film (0309)",
            "Axial 0309 (3.2x9.0mm)",
            1.25,
            PhysicalDimensionsMm::new(9.0, 3.2, 3.2, 10.16),
            "Yageo CFR-50JT-52 (0.5W @ 70C, 350V max, 9.0x3.2mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(1.0),
        max_voltage: Some(500.0),
        ..ComponentVariantSpec::empty(
            "R-1W",
            "1W Metal Oxide (0411)",
            "Axial 0411 (4.5x11.5mm)",
            1.5,
            PhysicalDimensionsMm::new(11.5, 4.5, 4.5, 12.70),
            "Yageo RSF100JB (1.0W @ 70C, 500V max, 11.5x4.5mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(2.0),
        max_voltage: Some(500.0),
        ..ComponentVariantSpec::empty(
            "R-2W",
            "2W Power Film (0414)",
            "Axial 0414 (5.0x15.5mm)",
            1.75,
            PhysicalDimensionsMm::new(15.5, 5.0, 5.0, 17.78),
            "Vishay PR02 (2.0W @ 70C, 500V max, 15.5x5.0mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(5.0),
        max_voltage: Some(750.0),
        ..ComponentVariantSpec::empty(
            "R-5W",
            "5W Ceramic Cement",
            "SQP 5W Ceramic Block (22x9.5mm)",
            2.0,
            PhysicalDimensionsMm::new(22.0, 9.5, 9.5, 25.40),
            "Yageo SQP500 / TE SQP5 (5W @ 70C, 22x9.5x9.5mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(10.0),
        max_voltage: Some(1000.0),
        ..ComponentVariantSpec::empty(
            "R-10W",
            "10W Wirewound Ceramic",
            "SQP 10W Power Block (48x10mm)",
            2.0,
            PhysicalDimensionsMm::new(48.0, 10.0, 9.5, 50.80),
            "Yageo SQP10A (10W Wirewound @ 70C, 48x10x9.5mm)",
        )
    },
];

pub static CERAMIC_CAP_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_voltage: Some(50.0),
        cap_farads: Some(100e-12),
        cap_esr_ohms: Some(0.08),
        ..ComponentVariantSpec::empty(
            "CC-50V-C0G",
            "3.5mm C0G Ceramic Disc (50V)",
            "Radial 2.54mm Pitch Disc",
            0.5,
            PhysicalDimensionsMm::elevated(3.5, 2.0, 4.0, 2.54, 3.0),
            "Murata RDE5C2A101 (50V C0G / NP0, 3.5x2.0x4.0mm)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(50.0),
        cap_farads: Some(100e-9),
        cap_esr_ohms: Some(0.05),
        ..ComponentVariantSpec::empty(
            "CC-50V-X7R",
            "5mm Ceramic X7R (50V)",
            "Radial 2.54mm Formed X7R",
            1.0,
            PhysicalDimensionsMm::elevated(5.0, 2.5, 5.0, 2.54, 3.0),
            "Murata RDER71H104K (100nF 50V X7R, 5.0x2.5x5.0mm)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(100.0),
        cap_farads: Some(470e-9),
        cap_esr_ohms: Some(0.03),
        ..ComponentVariantSpec::empty(
            "CC-100V-X7R",
            "7.5mm Film / X7R (100V)",
            "Radial Box Film 7.62mm",
            1.25,
            PhysicalDimensionsMm::new(10.0, 4.0, 9.0, 7.62),
            "TDK B32520 / Kemet C320 (470nF 100V, 10x4x9mm)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(250.0),
        cap_farads: Some(1.0e-6),
        cap_esr_ohms: Some(0.02),
        ..ComponentVariantSpec::empty(
            "CC-250V-MKP",
            "10mm MKP Polypropylene (250V)",
            "Box Film 10.16mm Pitch",
            1.5,
            PhysicalDimensionsMm::new(13.0, 5.0, 11.0, 10.16),
            "WIMA MKP4 1.0uF 250VDC (13x5x11mm)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(1000.0),
        cap_farads: Some(10e-9),
        cap_esr_ohms: Some(0.05),
        ..ComponentVariantSpec::empty(
            "CC-1KV-DISC",
            "1kV HV Y5P Ceramic Disc",
            "HV Blue Disc 10.16mm",
            2.0,
            PhysicalDimensionsMm::elevated(12.0, 5.0, 13.0, 10.16, 3.0),
            "Vishay HVCC / Murata DE2 (1kV DC Safety Disc, 12x5x13mm)",
        )
    },
];

pub static ELEC_CAP_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_voltage: Some(16.0),
        max_current: Some(0.15),
        cap_farads: Some(10e-6),
        cap_esr_ohms: Some(2.8),
        ..ComponentVariantSpec::empty(
            "CE-5x11",
            "5x11mm Radial (16V 10uF)",
            "Radial Can 5x11mm",
            0.75,
            PhysicalDimensionsMm::new(5.0, 5.0, 11.0, 2.54),
            "Nichicon UVR1C100MDD (16V 10uF, Ø5x11mm, ~2.0/2.54mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(25.0),
        max_current: Some(0.455),
        cap_farads: Some(100e-6),
        cap_esr_ohms: Some(1.0),
        ..ComponentVariantSpec::empty(
            "CE-6x11",
            "6.3x11mm Radial (25V 100uF)",
            "Radial Can 6.3x11mm",
            1.0,
            PhysicalDimensionsMm::new(6.3, 6.3, 11.0, 2.54),
            "Nichicon UVR1E101MDD (25V 100uF, Ø6.3x11mm, 2.5mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(35.0),
        max_current: Some(0.65),
        cap_farads: Some(220e-6),
        cap_esr_ohms: Some(0.75),
        ..ComponentVariantSpec::empty(
            "CE-8x11",
            "8x11.5mm Radial (35V 220uF)",
            "Radial Can 8x11.5mm",
            1.25,
            PhysicalDimensionsMm::new(8.0, 8.0, 11.5, 5.08),
            "Nichicon UPW1V221MPD (35V 220uF, Ø8x11.5mm, 3.5/5.08mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(50.0),
        max_current: Some(1.10),
        cap_farads: Some(470e-6),
        cap_esr_ohms: Some(0.35),
        ..ComponentVariantSpec::empty(
            "CE-10x16",
            "10x16mm Radial (50V 470uF)",
            "Radial Can 10x16mm",
            1.5,
            PhysicalDimensionsMm::new(10.0, 10.0, 16.0, 5.08),
            "Panasonic EEU-FR1H471 (50V 470uF, Ø10x16mm, 5.0mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(63.0),
        max_current: Some(1.80),
        cap_farads: Some(1000e-6),
        cap_esr_ohms: Some(0.18),
        ..ComponentVariantSpec::empty(
            "CE-12x20",
            "12.5x20mm Radial (63V 1000uF)",
            "Radial Can 12.5x20mm",
            1.75,
            PhysicalDimensionsMm::new(12.5, 12.5, 20.0, 5.08),
            "Panasonic EEU-FC1J102 (63V 1000uF, Ø12.5x20mm, 5.0mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(100.0),
        max_current: Some(2.60),
        cap_farads: Some(2200e-6),
        cap_esr_ohms: Some(0.09),
        ..ComponentVariantSpec::empty(
            "CE-16x25",
            "16x25mm Power Filter (100V 2200uF)",
            "Radial Can 16x25mm",
            2.0,
            PhysicalDimensionsMm::new(16.0, 16.0, 25.0, 7.62),
            "Nichicon UHE2A222MHD (100V 2200uF, Ø16x25mm, 7.5mm pitch)",
        )
    },
];

pub static LOW_ESR_CAP_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_voltage: Some(16.0),
        max_current: Some(0.24),
        cap_farads: Some(22e-6),
        cap_esr_ohms: Some(0.45),
        ..ComponentVariantSpec::empty(
            "FR-5x11",
            "5x11mm Low-ESR (16V 22uF)",
            "Radial Can 5x11mm",
            0.75,
            PhysicalDimensionsMm::new(5.0, 5.0, 11.2, 2.54),
            "Panasonic FR Series Ø5x11.2mm Low-Z @ 100kHz",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(25.0),
        max_current: Some(0.455),
        cap_farads: Some(100e-6),
        cap_esr_ohms: Some(0.13),
        ..ComponentVariantSpec::empty(
            "FR-6x11",
            "6.3x11mm EEU-FR1E101 (25V 100uF)",
            "Radial Can 6.3x11.2mm",
            1.0,
            PhysicalDimensionsMm::new(6.3, 6.3, 11.2, 2.54),
            "Panasonic EEU-FR1E101 (Ø6.3x11.2mm, 0.13 Ohm @ 100kHz)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(35.0),
        max_current: Some(0.95),
        cap_farads: Some(220e-6),
        cap_esr_ohms: Some(0.085),
        ..ComponentVariantSpec::empty(
            "FR-8x11",
            "8x11.5mm Low-ESR (35V 220uF)",
            "Radial Can 8x11.5mm",
            1.25,
            PhysicalDimensionsMm::new(8.0, 8.0, 11.5, 5.08),
            "Panasonic EEU-FR1V221 (Ø8x11.5mm, 0.085 Ohm @ 100kHz)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(50.0),
        max_current: Some(1.65),
        cap_farads: Some(470e-6),
        cap_esr_ohms: Some(0.056),
        ..ComponentVariantSpec::empty(
            "FR-10x16",
            "10x16mm Low-ESR (50V 470uF)",
            "Radial Can 10x16mm",
            1.5,
            PhysicalDimensionsMm::new(10.0, 10.0, 16.0, 5.08),
            "Panasonic EEU-FR1H471L (Ø10x16mm, 0.056 Ohm @ 100kHz)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(63.0),
        max_current: Some(2.40),
        cap_farads: Some(1000e-6),
        cap_esr_ohms: Some(0.032),
        ..ComponentVariantSpec::empty(
            "FR-12x25",
            "12.5x25mm Low-ESR (63V 1000uF)",
            "Radial Can 12.5x25mm",
            1.75,
            PhysicalDimensionsMm::new(12.5, 12.5, 25.0, 5.08),
            "Panasonic EEU-FR1J102 (Ø12.5x25mm, 0.032 Ohm @ 100kHz)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(100.0),
        max_current: Some(3.20),
        cap_farads: Some(2200e-6),
        cap_esr_ohms: Some(0.022),
        ..ComponentVariantSpec::empty(
            "FR-16x31",
            "16x31mm Low-ESR Bulk (100V 2200uF)",
            "Radial Can 16x31.5mm",
            2.0,
            PhysicalDimensionsMm::new(16.0, 16.0, 31.5, 7.62),
            "Nichicon UHW2A222MHD (Ø16x31.5mm, 0.022 Ohm @ 100kHz)",
        )
    },
];

pub static LED_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(0.04),
        max_voltage: Some(5.0),
        max_current: Some(0.015),
        led_i_nom: Some(0.010),
        luminous_mcd: Some(80.0),
        viewing_angle_deg: Some(60.0),
        ..ComponentVariantSpec::empty(
            "LED-3MM-STD",
            "3mm (T-1) Diffused Indicator (10mA, 80 mcd)",
            "T-1 3mm Diffused Dome",
            0.75,
            PhysicalDimensionsMm::elevated(3.8, 3.8, 5.2, 2.54, 3.5),
            "Vishay TLHR4400 Class (Ø3.0/3.8mm rim x 5.2mm, 2.54mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.10),
        max_voltage: Some(5.0),
        max_current: Some(0.030),
        led_i_nom: Some(0.020),
        luminous_mcd: Some(250.0),
        viewing_angle_deg: Some(60.0),
        ..ComponentVariantSpec::empty(
            "LED-5MM-STD",
            "5mm (T-1 3/4) Diffused (20mA, 250 mcd)",
            "T-1 3/4 5mm Diffused Dome",
            1.0,
            PhysicalDimensionsMm::elevated(5.9, 5.9, 8.6, 2.54, 3.5),
            "Kingbright WP7113ID Class (Ø5.0/5.9mm rim x 8.6mm, 2.54mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.10),
        max_voltage: Some(5.0),
        max_current: Some(0.030),
        led_i_nom: Some(0.020),
        luminous_mcd: Some(6000.0),
        viewing_angle_deg: Some(20.0),
        ..ComponentVariantSpec::empty(
            "LED-5MM-UHB",
            "5mm Water-Clear Ultra-Bright (20mA, 6000 mcd)",
            "T-1 3/4 5mm Clear Narrow-Beam",
            1.0,
            PhysicalDimensionsMm::elevated(5.9, 5.9, 8.6, 2.54, 3.5),
            "Broadcom HLMP-EG08 Class (Ø5.0/5.9mm clear x 8.6mm, 2.54mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.15),
        max_voltage: Some(5.0),
        max_current: Some(0.045),
        led_i_nom: Some(0.030),
        luminous_mcd: Some(1400.0),
        viewing_angle_deg: Some(120.0),
        ..ComponentVariantSpec::empty(
            "LED-8MM-FL",
            "8mm Wide Straw-Hat (30mA, 1400 mcd)",
            "8mm Straw-Hat Wide Flood",
            1.5,
            PhysicalDimensionsMm::elevated(9.0, 9.0, 6.8, 2.54, 3.5),
            "8mm 0.15W Straw-Hat Emitter (Ø8.0/9.0mm flange x 6.8mm, 2.54mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(1.20),
        max_voltage: Some(5.0),
        max_current: Some(0.500),
        led_i_nom: Some(0.350),
        luminous_mcd: Some(45000.0),
        viewing_angle_deg: Some(110.0),
        ..ComponentVariantSpec::empty(
            "LED-1W-PWR",
            "1W High-Power Emitter (350mA, 45000 mcd)",
            "20mm Hex Star MCPCB Emitter",
            2.0,
            PhysicalDimensionsMm::new(20.0, 20.0, 6.5, 15.24),
            "Luxeon Rebel 1W Class on 20mm Hex Star MCPCB (20x20x6.5mm)",
        )
    },
];

pub static DIODE_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_voltage: Some(100.0),
        max_current: Some(0.3),
        ..ComponentVariantSpec::empty(
            "DO-35-4148",
            "DO-35 1N4148 Signal (100V, 300mA)",
            "DO-35 Glass Axial",
            1.0,
            PhysicalDimensionsMm::new(3.9, 1.9, 1.9, 5.08),
            "Vishay 1N4148 (DO-35 3.9x1.9mm, 5.08mm formed pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(1.0),
        max_voltage: Some(50.0),
        max_current: Some(1.0),
        ..ComponentVariantSpec::empty(
            "DO-41-4001",
            "DO-41 1N4001 Rectifier (50V, 1A)",
            "DO-41 Epoxy Axial",
            1.25,
            PhysicalDimensionsMm::new(5.2, 2.7, 2.7, 7.62),
            "ON Semi 1N4001G (JEDEC DO-41 5.2x2.7mm, 7.62mm formed pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(1.2),
        max_voltage: Some(1000.0),
        max_current: Some(1.0),
        ..ComponentVariantSpec::empty(
            "DO-41-4007",
            "DO-41 1N4007 HV Rectifier (1000V, 1A)",
            "DO-41 Epoxy Axial",
            1.5,
            PhysicalDimensionsMm::new(5.2, 2.7, 2.7, 7.62),
            "ON Semi 1N4007G (JEDEC DO-41 5.2x2.7mm, 7.62mm formed pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(3.0),
        max_voltage: Some(1000.0),
        max_current: Some(3.0),
        ..ComponentVariantSpec::empty(
            "DO-201-5408",
            "DO-201AD 1N5408 Power (1000V, 3A)",
            "DO-201AD Heavy Axial",
            2.0,
            PhysicalDimensionsMm::new(9.5, 5.3, 5.3, 12.70),
            "Vishay 1N5408 (DO-201AD 9.5x5.3mm, 12.70mm formed pitch)",
        )
    },
];

pub static SCHOTTKY_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(0.25),
        max_voltage: Some(30.0),
        max_current: Some(0.2),
        ..ComponentVariantSpec::empty(
            "DO-35-BAT85",
            "DO-35 BAT85 Small-Signal (30V, 200mA)",
            "DO-35 Glass Axial",
            0.75,
            PhysicalDimensionsMm::new(3.9, 1.9, 1.9, 5.08),
            "NXP / Vishay BAT85 (DO-35 3.9x1.9mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(2.2),
        max_voltage: Some(40.0),
        max_current: Some(3.0),
        ..ComponentVariantSpec::empty(
            "DO-201-1N5822",
            "DO-201AD 1N5822 (40V, 3.0A)",
            "DO-201AD Axial",
            1.0,
            PhysicalDimensionsMm::new(9.5, 5.3, 5.3, 12.70),
            "ON Semi 1N5822 (DO-201AD 9.5x5.3mm, 12.70mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(1.0),
        max_voltage: Some(40.0),
        max_current: Some(1.0),
        ..ComponentVariantSpec::empty(
            "DO-41-1N5819",
            "DO-41 1N5819 (40V, 1.0A)",
            "DO-41 Epoxy Axial",
            1.25,
            PhysicalDimensionsMm::new(5.2, 2.7, 2.7, 7.62),
            "ON Semi 1N5819 (JEDEC DO-41 5.2x2.7mm, 7.62mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(8.0),
        max_voltage: Some(100.0),
        max_current: Some(10.0),
        ..ComponentVariantSpec::empty(
            "TO-220-MBR10100",
            "TO-220 MBR10100 Power (100V, 10A)",
            "TO-220AC Tabbed",
            2.0,
            PhysicalDimensionsMm::new(10.2, 4.5, 15.6, 5.08),
            "ON Semi MBR10100 (TO-220AC 10.2x4.5x15.6mm, 5.08mm pitch)",
        )
    },
];

pub static ZENER_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_current: Some(0.15),
        ..ComponentVariantSpec::empty(
            "DO-35-500MW",
            "DO-35 BZX55C 500mW Zener",
            "DO-35 Glass Axial",
            1.0,
            PhysicalDimensionsMm::new(3.9, 1.9, 1.9, 5.08),
            "Vishay BZX55C5V1 (DO-35 3.9x1.9mm, 5.08mm formed pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(1.0),
        max_current: Some(0.25),
        ..ComponentVariantSpec::empty(
            "DO-41-1W",
            "DO-41 1N4733A 1W Zener",
            "DO-41 Glass/Epoxy Axial",
            1.25,
            PhysicalDimensionsMm::new(5.2, 2.7, 2.7, 7.62),
            "Vishay 1N4733A (DO-41 5.2x2.7mm, 7.62mm formed pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(5.0),
        max_current: Some(1.0),
        ..ComponentVariantSpec::empty(
            "DO-201-5W",
            "DO-201 1N5338B 5W Power Zener",
            "DO-201AD Power Axial",
            1.75,
            PhysicalDimensionsMm::new(9.5, 5.3, 5.3, 12.70),
            "ON Semi 1N5338B (DO-201AD 9.5x5.3mm, 12.70mm formed pitch)",
        )
    },
];

// BJT pin slot mappings (PinId(1)=B, PinId(2)=C, PinId(3)=E)
const PIN_BJT_EBC: [(u8, &str); 3] = [(3, "E"), (1, "B"), (2, "C")];
const PIN_BJT_CBE: [(u8, &str); 3] = [(2, "C"), (1, "B"), (3, "E")];
const PIN_BJT_ECB: [(u8, &str); 3] = [(3, "E"), (2, "C"), (1, "B")];
const PIN_BJT_BCE: [(u8, &str); 3] = [(1, "B"), (2, "C"), (3, "E")];
const PIN_BJT_SOT23: [(u8, &str); 3] = [(1, "B"), (3, "E"), (2, "C")];

// MOSFET pin slot mappings (PinId(1)=G, PinId(2)=D, PinId(3)=S)
const PIN_MOS_GDS: [(u8, &str); 3] = [(1, "G"), (2, "D"), (3, "S")];
const PIN_MOS_SGD: [(u8, &str); 3] = [(3, "S"), (1, "G"), (2, "D")];
const PIN_MOS_DGS: [(u8, &str); 3] = [(2, "D"), (1, "G"), (3, "S")];
const PIN_MOS_SDG: [(u8, &str); 3] = [(3, "S"), (2, "D"), (1, "G")];
const PIN_MOS_SOT23: [(u8, &str); 3] = [(1, "G"), (3, "S"), (2, "D")];

pub static BJT_NPN_VARIANTS: &[ComponentVariantSpec] = &[
    // 0: Default PN2222A TO-92 (preserved idx 0 for .pxc compatibility)
    ComponentVariantSpec {
        max_power_watts: Some(0.625),
        max_voltage: Some(40.0),
        max_current: Some(0.6),
        manufacturer: Some("ON Semiconductor"),
        part_number: Some("PN2222A"),
        semi_pkg: Some(SemiconductorPackage::To92),
        pin_map: Some(PIN_BJT_EBC),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 40.0,
            v_cbo_max: 75.0,
            v_ebo_max: 6.0,
            beta_nom: 200.0,
            ic_low_corner_a: 5e-5,
            ic_knee_high_a: 0.35,
            v_be_on_nom: 0.72,
            v_bc_on_nom: 0.58,
            r_be_series: 1.5,
            r_be_shunt_ohms: None,
            early_v_af: 100.0,
            r_theta_ja_c_per_w: 200.0,
            c_th_j_per_c: 0.050,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-92-PN2222A",
            "TO-92 PN2222A (40V, 600mA, E-B-C)",
            "TO-92 Plastic (2.54mm Spread)",
            1.0,
            PhysicalDimensionsMm::new(4.6, 3.6, 4.6, 2.54),
            "ON Semi PN2222A (TO-92, E-B-C, 40V Vceo, 600mA, 625mW, hFE typ 200)",
        )
    },
    // 1: BD139 TO-126 (preserved idx 1)
    ComponentVariantSpec {
        max_power_watts: Some(1.25),
        max_voltage: Some(80.0),
        max_current: Some(1.5),
        manufacturer: Some("STMicroelectronics"),
        part_number: Some("BD139"),
        semi_pkg: Some(SemiconductorPackage::To126),
        pin_map: Some(PIN_BJT_ECB),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 80.0,
            v_cbo_max: 80.0,
            v_ebo_max: 5.0,
            beta_nom: 100.0,
            ic_low_corner_a: 2e-4,
            ic_knee_high_a: 0.90,
            v_be_on_nom: 0.75,
            v_bc_on_nom: 0.58,
            r_be_series: 0.85,
            r_be_shunt_ohms: None,
            early_v_af: 90.0,
            r_theta_ja_c_per_w: 100.0,
            c_th_j_per_c: 0.25,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-126-BD139",
            "TO-126 BD139 Med-Power (80V, 1.5A, E-C-B)",
            "TO-126 Bolt-Hole Body",
            1.5,
            PhysicalDimensionsMm::new(7.8, 2.7, 11.0, 2.54),
            "STMicro BD139 (TO-126, E-C-B, 80V Vceo, 1.5A, 1.25W free-air)",
        )
    },
    // 2: TIP31C TO-220 (preserved idx 2)
    ComponentVariantSpec {
        max_power_watts: Some(2.0),
        max_voltage: Some(100.0),
        max_current: Some(3.0),
        manufacturer: Some("ON Semiconductor"),
        part_number: Some("TIP31C"),
        semi_pkg: Some(SemiconductorPackage::To220),
        pin_map: Some(PIN_BJT_BCE),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 100.0,
            v_cbo_max: 100.0,
            v_ebo_max: 5.0,
            beta_nom: 45.0,
            ic_low_corner_a: 1e-3,
            ic_knee_high_a: 1.6,
            v_be_on_nom: 0.82,
            v_bc_on_nom: 0.56,
            r_be_series: 0.45,
            r_be_shunt_ohms: None,
            early_v_af: 80.0,
            r_theta_ja_c_per_w: 62.5,
            c_th_j_per_c: 0.72,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-220-TIP31C",
            "TO-220 TIP31C Power (100V, 3.0A, B-C-E)",
            "TO-220 Metal Tab",
            2.0,
            PhysicalDimensionsMm::new(10.2, 4.5, 15.6, 2.54),
            "ON Semi TIP31C (TO-220, B-C-E, 100V Vceo, 3.0A, 2.0W unheatsinked)",
        )
    },
    // 3: BC547B TO-92
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_voltage: Some(45.0),
        max_current: Some(0.1),
        manufacturer: Some("ON Semiconductor / NXP"),
        part_number: Some("BC547B"),
        semi_pkg: Some(SemiconductorPackage::To92),
        pin_map: Some(PIN_BJT_CBE),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 45.0,
            v_cbo_max: 50.0,
            v_ebo_max: 6.0,
            beta_nom: 290.0,
            ic_low_corner_a: 2e-5,
            ic_knee_high_a: 0.06,
            v_be_on_nom: 0.66,
            v_bc_on_nom: 0.56,
            r_be_series: 2.2,
            r_be_shunt_ohms: None,
            early_v_af: 110.0,
            r_theta_ja_c_per_w: 200.0,
            c_th_j_per_c: 0.050,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-92-BC547B",
            "TO-92 BC547B Low-Noise (45V, 100mA, C-B-E)",
            "TO-92 Plastic (2.54mm Spread)",
            1.0,
            PhysicalDimensionsMm::new(4.6, 3.6, 4.6, 2.54),
            "ON Semi BC547B (TO-92, C-B-E, 45V Vceo, 100mA, 500mW, hFE typ 290)",
        )
    },
    // 4: BC548B TO-92
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_voltage: Some(30.0),
        max_current: Some(0.1),
        manufacturer: Some("ON Semiconductor / NXP"),
        part_number: Some("BC548B"),
        semi_pkg: Some(SemiconductorPackage::To92),
        pin_map: Some(PIN_BJT_CBE),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 30.0,
            v_cbo_max: 30.0,
            v_ebo_max: 5.0,
            beta_nom: 290.0,
            ic_low_corner_a: 2e-5,
            ic_knee_high_a: 0.06,
            v_be_on_nom: 0.66,
            v_bc_on_nom: 0.56,
            r_be_series: 2.2,
            r_be_shunt_ohms: None,
            early_v_af: 100.0,
            r_theta_ja_c_per_w: 200.0,
            c_th_j_per_c: 0.050,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-92-BC548B",
            "TO-92 BC548B GP Signal (30V, 100mA, C-B-E)",
            "TO-92 Plastic (2.54mm Spread)",
            1.0,
            PhysicalDimensionsMm::new(4.6, 3.6, 4.6, 2.54),
            "ON Semi BC548B (TO-92, C-B-E, 30V Vceo, 100mA, 500mW, hFE typ 290)",
        )
    },
    // 5: 2N3904 TO-92
    ComponentVariantSpec {
        max_power_watts: Some(0.625),
        max_voltage: Some(40.0),
        max_current: Some(0.2),
        manufacturer: Some("ON Semiconductor"),
        part_number: Some("2N3904"),
        semi_pkg: Some(SemiconductorPackage::To92),
        pin_map: Some(PIN_BJT_EBC),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 40.0,
            v_cbo_max: 60.0,
            v_ebo_max: 6.0,
            beta_nom: 180.0,
            ic_low_corner_a: 3e-5,
            ic_knee_high_a: 0.12,
            v_be_on_nom: 0.68,
            v_bc_on_nom: 0.57,
            r_be_series: 1.8,
            r_be_shunt_ohms: None,
            early_v_af: 100.0,
            r_theta_ja_c_per_w: 200.0,
            c_th_j_per_c: 0.050,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-92-2N3904",
            "TO-92 2N3904 Small-Signal (40V, 200mA, E-B-C)",
            "TO-92 Plastic (2.54mm Spread)",
            1.0,
            PhysicalDimensionsMm::new(4.6, 3.6, 4.6, 2.54),
            "ON Semi 2N3904 (TO-92, E-B-C, 40V Vceo, 200mA, 625mW, hFE typ 180)",
        )
    },
    // 6: 2N2222A TO-18 Metal Can
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_voltage: Some(40.0),
        max_current: Some(0.8),
        manufacturer: Some("Microsemi / STMicro"),
        part_number: Some("2N2222A (TO-18)"),
        semi_pkg: Some(SemiconductorPackage::To18),
        pin_map: Some(PIN_BJT_EBC),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 40.0,
            v_cbo_max: 75.0,
            v_ebo_max: 6.0,
            beta_nom: 200.0,
            ic_low_corner_a: 5e-5,
            ic_knee_high_a: 0.45,
            v_be_on_nom: 0.72,
            v_bc_on_nom: 0.58,
            r_be_series: 1.4,
            r_be_shunt_ohms: None,
            early_v_af: 100.0,
            r_theta_ja_c_per_w: 300.0,
            c_th_j_per_c: 0.035,
            t_junction_max_c: 200.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-18-2N2222A",
            "TO-18 2N2222A Metal Can (40V, 800mA, E-B-C)",
            "TO-18 Metal Can w/ Tab",
            1.25,
            PhysicalDimensionsMm::new(4.8, 4.8, 5.3, 2.54),
            "Microsemi/STMicro 2N2222A (TO-18 Metal Can, tab=Emitter, 40V, 800mA, 500mW @ 25C)",
        )
    },
    // 7: TIP120 TO-220 NPN Darlington
    ComponentVariantSpec {
        max_power_watts: Some(2.0),
        max_voltage: Some(60.0),
        max_current: Some(5.0),
        manufacturer: Some("ON Semiconductor / STMicro"),
        part_number: Some("TIP120"),
        semi_pkg: Some(SemiconductorPackage::To220),
        pin_map: Some(PIN_BJT_BCE),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: true,
            v_ceo_max: 60.0,
            v_cbo_max: 60.0,
            v_ebo_max: 5.0,
            beta_nom: 2000.0,
            ic_low_corner_a: 2e-3,
            ic_knee_high_a: 3.5,
            v_be_on_nom: 1.38,
            v_bc_on_nom: 0.62,
            r_be_series: 0.35,
            r_be_shunt_ohms: Some(8120.0),
            early_v_af: 90.0,
            r_theta_ja_c_per_w: 62.5,
            c_th_j_per_c: 0.72,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-220-TIP120",
            "TO-220 TIP120 Darlington (60V, 5.0A, B-C-E)",
            "TO-220 Metal Tab (Darlington)",
            2.0,
            PhysicalDimensionsMm::new(10.2, 4.5, 15.6, 2.54),
            "ON Semi TIP120 (TO-220 NPN Darlington, B-C-E, 60V, 5A, hFE>=1000 @ 3A, Vbe~1.4V)",
        )
    },
    // 8: MMBT2222A SOT-23 SMD
    ComponentVariantSpec {
        max_power_watts: Some(0.35),
        max_voltage: Some(40.0),
        max_current: Some(0.6),
        manufacturer: Some("ON Semiconductor"),
        part_number: Some("MMBT2222A"),
        semi_pkg: Some(SemiconductorPackage::Sot23),
        pin_map: Some(PIN_BJT_SOT23),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 40.0,
            v_cbo_max: 75.0,
            v_ebo_max: 6.0,
            beta_nom: 200.0,
            ic_low_corner_a: 5e-5,
            ic_knee_high_a: 0.35,
            v_be_on_nom: 0.72,
            v_bc_on_nom: 0.58,
            r_be_series: 1.5,
            r_be_shunt_ohms: None,
            early_v_af: 100.0,
            r_theta_ja_c_per_w: 357.0,
            c_th_j_per_c: 0.012,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "SOT-23-MMBT2222A",
            "SOT-23 MMBT2222A SMD (40V, 600mA, 1:B 2:E 3:C)",
            "SOT-23 SMD (2.54mm Breakout)",
            0.75,
            PhysicalDimensionsMm::new(2.9, 1.3, 1.0, 2.54),
            "ON Semi MMBT2222A (SOT-23 2.9x1.3x1.0mm SMD adapted to 2.54mm triangle; 40V, 600mA, 350mW)",
        )
    },
];

pub static BJT_PNP_VARIANTS: &[ComponentVariantSpec] = &[
    // 0: Default 2N3906 TO-92 (preserved idx 0)
    ComponentVariantSpec {
        max_power_watts: Some(0.625),
        max_voltage: Some(40.0),
        max_current: Some(0.2),
        manufacturer: Some("ON Semiconductor"),
        part_number: Some("2N3906"),
        semi_pkg: Some(SemiconductorPackage::To92),
        pin_map: Some(PIN_BJT_EBC),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 40.0,
            v_cbo_max: 40.0,
            v_ebo_max: 5.0,
            beta_nom: 180.0,
            ic_low_corner_a: 3e-5,
            ic_knee_high_a: 0.12,
            v_be_on_nom: 0.68,
            v_bc_on_nom: 0.57,
            r_be_series: 1.8,
            r_be_shunt_ohms: None,
            early_v_af: 90.0,
            r_theta_ja_c_per_w: 200.0,
            c_th_j_per_c: 0.050,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-92-2N3906",
            "TO-92 2N3906 (40V, 200mA, E-B-C)",
            "TO-92 Plastic (2.54mm Spread)",
            1.0,
            PhysicalDimensionsMm::new(4.6, 3.6, 4.6, 2.54),
            "ON Semi 2N3906 (TO-92, E-B-C, -40V Vceo, 200mA, 625mW)",
        )
    },
    // 1: BD140 TO-126 (preserved idx 1)
    ComponentVariantSpec {
        max_power_watts: Some(1.25),
        max_voltage: Some(80.0),
        max_current: Some(1.5),
        manufacturer: Some("STMicroelectronics"),
        part_number: Some("BD140"),
        semi_pkg: Some(SemiconductorPackage::To126),
        pin_map: Some(PIN_BJT_ECB),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 80.0,
            v_cbo_max: 80.0,
            v_ebo_max: 5.0,
            beta_nom: 100.0,
            ic_low_corner_a: 2e-4,
            ic_knee_high_a: 0.90,
            v_be_on_nom: 0.75,
            v_bc_on_nom: 0.58,
            r_be_series: 0.85,
            r_be_shunt_ohms: None,
            early_v_af: 85.0,
            r_theta_ja_c_per_w: 100.0,
            c_th_j_per_c: 0.25,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-126-BD140",
            "TO-126 BD140 Med-Power (80V, 1.5A, E-C-B)",
            "TO-126 Bolt-Hole Body",
            1.5,
            PhysicalDimensionsMm::new(7.8, 2.7, 11.0, 2.54),
            "STMicro BD140 (TO-126, E-C-B, -80V Vceo, 1.5A, 1.25W free-air)",
        )
    },
    // 2: TIP32C TO-220 (preserved idx 2)
    ComponentVariantSpec {
        max_power_watts: Some(2.0),
        max_voltage: Some(100.0),
        max_current: Some(3.0),
        manufacturer: Some("ON Semiconductor"),
        part_number: Some("TIP32C"),
        semi_pkg: Some(SemiconductorPackage::To220),
        pin_map: Some(PIN_BJT_BCE),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 100.0,
            v_cbo_max: 100.0,
            v_ebo_max: 5.0,
            beta_nom: 45.0,
            ic_low_corner_a: 1e-3,
            ic_knee_high_a: 1.6,
            v_be_on_nom: 0.82,
            v_bc_on_nom: 0.56,
            r_be_series: 0.45,
            r_be_shunt_ohms: None,
            early_v_af: 80.0,
            r_theta_ja_c_per_w: 62.5,
            c_th_j_per_c: 0.72,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-220-TIP32C",
            "TO-220 TIP32C Power (100V, 3.0A, B-C-E)",
            "TO-220 Metal Tab",
            2.0,
            PhysicalDimensionsMm::new(10.2, 4.5, 15.6, 2.54),
            "ON Semi TIP32C (TO-220, B-C-E, -100V Vceo, 3.0A, 2.0W unheatsinked)",
        )
    },
    // 3: BC557B TO-92
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_voltage: Some(45.0),
        max_current: Some(0.1),
        manufacturer: Some("ON Semiconductor / NXP"),
        part_number: Some("BC557B"),
        semi_pkg: Some(SemiconductorPackage::To92),
        pin_map: Some(PIN_BJT_CBE),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 45.0,
            v_cbo_max: 50.0,
            v_ebo_max: 5.0,
            beta_nom: 290.0,
            ic_low_corner_a: 2e-5,
            ic_knee_high_a: 0.06,
            v_be_on_nom: 0.66,
            v_bc_on_nom: 0.56,
            r_be_series: 2.2,
            r_be_shunt_ohms: None,
            early_v_af: 100.0,
            r_theta_ja_c_per_w: 200.0,
            c_th_j_per_c: 0.050,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-92-BC557B",
            "TO-92 BC557B Low-Noise (45V, 100mA, C-B-E)",
            "TO-92 Plastic (2.54mm Spread)",
            1.0,
            PhysicalDimensionsMm::new(4.6, 3.6, 4.6, 2.54),
            "ON Semi BC557B (TO-92, C-B-E, -45V Vceo, 100mA, 500mW, hFE typ 290)",
        )
    },
    // 4: BC558B TO-92
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_voltage: Some(30.0),
        max_current: Some(0.1),
        manufacturer: Some("ON Semiconductor / NXP"),
        part_number: Some("BC558B"),
        semi_pkg: Some(SemiconductorPackage::To92),
        pin_map: Some(PIN_BJT_CBE),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 30.0,
            v_cbo_max: 30.0,
            v_ebo_max: 5.0,
            beta_nom: 290.0,
            ic_low_corner_a: 2e-5,
            ic_knee_high_a: 0.06,
            v_be_on_nom: 0.66,
            v_bc_on_nom: 0.56,
            r_be_series: 2.2,
            r_be_shunt_ohms: None,
            early_v_af: 95.0,
            r_theta_ja_c_per_w: 200.0,
            c_th_j_per_c: 0.050,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-92-BC558B",
            "TO-92 BC558B GP Signal (30V, 100mA, C-B-E)",
            "TO-92 Plastic (2.54mm Spread)",
            1.0,
            PhysicalDimensionsMm::new(4.6, 3.6, 4.6, 2.54),
            "ON Semi BC558B (TO-92, C-B-E, -30V Vceo, 100mA, 500mW, hFE typ 290)",
        )
    },
    // 5: 2N2907A TO-18 Metal Can
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_voltage: Some(60.0),
        max_current: Some(0.6),
        manufacturer: Some("ON Semiconductor / Microsemi"),
        part_number: Some("2N2907A (TO-18)"),
        semi_pkg: Some(SemiconductorPackage::To18),
        pin_map: Some(PIN_BJT_EBC),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: false,
            v_ceo_max: 60.0,
            v_cbo_max: 60.0,
            v_ebo_max: 5.0,
            beta_nom: 200.0,
            ic_low_corner_a: 5e-5,
            ic_knee_high_a: 0.40,
            v_be_on_nom: 0.72,
            v_bc_on_nom: 0.58,
            r_be_series: 1.5,
            r_be_shunt_ohms: None,
            early_v_af: 95.0,
            r_theta_ja_c_per_w: 325.0,
            c_th_j_per_c: 0.035,
            t_junction_max_c: 200.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-18-2N2907A",
            "TO-18 2N2907A Metal Can (60V, 600mA, E-B-C)",
            "TO-18 Metal Can w/ Tab",
            1.25,
            PhysicalDimensionsMm::new(4.8, 4.8, 5.3, 2.54),
            "ON Semi 2N2907A (TO-18 Metal Can, tab=Emitter, -60V, 600mA, 500mW @ 25C)",
        )
    },
    // 6: TIP125 TO-220 PNP Darlington
    ComponentVariantSpec {
        max_power_watts: Some(2.0),
        max_voltage: Some(60.0),
        max_current: Some(5.0),
        manufacturer: Some("ON Semiconductor / STMicro"),
        part_number: Some("TIP125"),
        semi_pkg: Some(SemiconductorPackage::To220),
        pin_map: Some(PIN_BJT_BCE),
        bjt_profile: Some(BjtVariantProfile {
            is_darlington: true,
            v_ceo_max: 60.0,
            v_cbo_max: 60.0,
            v_ebo_max: 5.0,
            beta_nom: 2000.0,
            ic_low_corner_a: 2e-3,
            ic_knee_high_a: 3.5,
            v_be_on_nom: 1.38,
            v_bc_on_nom: 0.62,
            r_be_series: 0.35,
            r_be_shunt_ohms: Some(8120.0),
            early_v_af: 85.0,
            r_theta_ja_c_per_w: 62.5,
            c_th_j_per_c: 0.72,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-220-TIP125",
            "TO-220 TIP125 Darlington (60V, 5.0A, B-C-E)",
            "TO-220 Metal Tab (Darlington)",
            2.0,
            PhysicalDimensionsMm::new(10.2, 4.5, 15.6, 2.54),
            "ON Semi TIP125 (TO-220 PNP Darlington, B-C-E, -60V, 5A, hFE>=1000 @ 3A, Vbe~1.4V)",
        )
    },
];

pub static MOSFET_N_VARIANTS: &[ComponentVariantSpec] = &[
    // 0: IRLZ44N Logic-Level TO-220AB (preserved idx 0)
    ComponentVariantSpec {
        max_power_watts: Some(2.4),
        max_voltage: Some(55.0),
        max_current: Some(47.0),
        manufacturer: Some("Infineon Technologies"),
        part_number: Some("IRLZ44N"),
        semi_pkg: Some(SemiconductorPackage::To220),
        pin_map: Some(PIN_MOS_GDS),
        mosfet_profile: Some(MosfetVariantProfile {
            v_dss_max: 55.0,
            v_gs_max: 16.0,
            v_th_typ: 1.5,
            v_th_min: 1.0,
            v_th_max: 2.0,
            rds_on_nom: 0.025,
            v_gs_test_v: 5.0,
            rds_temp_coeff_per_c: 0.0055,
            c_iss_pf: 2000.0,
            q_g_nc: 38.0,
            body_diode_vf: 0.85,
            r_theta_ja_c_per_w: 62.0,
            c_th_j_per_c: 0.72,
            t_junction_max_c: 175.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-220-IRLZ44N",
            "TO-220 IRLZ44N Logic-Level (55V, 25mOhm@5V, G-D-S)",
            "TO-220AB Metal Tab (Logic-Level)",
            1.5,
            PhysicalDimensionsMm::new(10.2, 4.5, 15.6, 2.54),
            "Infineon IRLZ44N (TO-220AB, G-D-S, 55V, Vgs(th) 1-2V, 25mOhm@5V, Vgs<=+/-16V)",
        )
    },
    // 1: 2N7000 Signal TO-92 (preserved idx 1)
    ComponentVariantSpec {
        max_power_watts: Some(0.4),
        max_voltage: Some(60.0),
        max_current: Some(0.2),
        manufacturer: Some("ON Semiconductor"),
        part_number: Some("2N7000"),
        semi_pkg: Some(SemiconductorPackage::To92),
        pin_map: Some(PIN_MOS_SGD),
        mosfet_profile: Some(MosfetVariantProfile {
            v_dss_max: 60.0,
            v_gs_max: 20.0,
            v_th_typ: 2.1,
            v_th_min: 0.8,
            v_th_max: 3.0,
            rds_on_nom: 1.8,
            v_gs_test_v: 10.0,
            rds_temp_coeff_per_c: 0.006,
            c_iss_pf: 50.0,
            q_g_nc: 1.2,
            body_diode_vf: 0.88,
            r_theta_ja_c_per_w: 312.5,
            c_th_j_per_c: 0.032,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-92-2N7000",
            "TO-92 2N7000 Signal FET (60V, 200mA, S-G-D)",
            "TO-92 Plastic (2.54mm Spread)",
            1.0,
            PhysicalDimensionsMm::new(4.6, 3.6, 4.6, 2.54),
            "ON Semi 2N7000 (TO-92, S-G-D, 60V, 200mA, 400mW, Rds(on) typ 1.8 Ohm @ 10V)",
        )
    },
    // 2: IRFP260N TO-247AC (preserved idx 2)
    ComponentVariantSpec {
        max_power_watts: Some(3.75),
        max_voltage: Some(200.0),
        max_current: Some(50.0),
        manufacturer: Some("Infineon Technologies"),
        part_number: Some("IRFP260N"),
        semi_pkg: Some(SemiconductorPackage::To247),
        pin_map: Some(PIN_MOS_GDS),
        mosfet_profile: Some(MosfetVariantProfile {
            v_dss_max: 200.0,
            v_gs_max: 20.0,
            v_th_typ: 3.0,
            v_th_min: 2.0,
            v_th_max: 4.0,
            rds_on_nom: 0.040,
            v_gs_test_v: 10.0,
            rds_temp_coeff_per_c: 0.0065,
            c_iss_pf: 4050.0,
            q_g_nc: 234.0,
            body_diode_vf: 0.90,
            r_theta_ja_c_per_w: 40.0,
            c_th_j_per_c: 1.40,
            t_junction_max_c: 175.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-247-IRFP260N",
            "TO-247 IRFP260N Power (200V, 40mOhm, G-D-S)",
            "TO-247AC High-Power Tab",
            2.0,
            PhysicalDimensionsMm::new(15.9, 5.0, 21.0, 5.08),
            "Infineon IRFP260N (TO-247AC, G-D-S, 200V, 50A silicon / 3.75W free-air, 40mOhm@10V)",
        )
    },
    // 3: BS170 Signal TO-92 (ON Semi D-G-S pinout)
    ComponentVariantSpec {
        max_power_watts: Some(0.83),
        max_voltage: Some(60.0),
        max_current: Some(0.5),
        manufacturer: Some("ON Semiconductor"),
        part_number: Some("BS170"),
        semi_pkg: Some(SemiconductorPackage::To92),
        pin_map: Some(PIN_MOS_DGS),
        mosfet_profile: Some(MosfetVariantProfile {
            v_dss_max: 60.0,
            v_gs_max: 20.0,
            v_th_typ: 2.1,
            v_th_min: 0.8,
            v_th_max: 3.0,
            rds_on_nom: 1.2,
            v_gs_test_v: 10.0,
            rds_temp_coeff_per_c: 0.006,
            c_iss_pf: 24.0,
            q_g_nc: 1.0,
            body_diode_vf: 0.88,
            r_theta_ja_c_per_w: 150.0,
            c_th_j_per_c: 0.065,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-92-BS170",
            "TO-92 BS170 Signal FET (60V, 500mA, D-G-S)",
            "TO-92 Plastic (2.54mm Spread)",
            1.0,
            PhysicalDimensionsMm::new(4.6, 3.6, 4.6, 2.54),
            "ON Semi BS170 (TO-92, D-G-S, 60V, 500mA, 830mW, Rds(on) typ 1.2 Ohm @ 10V)",
        )
    },
    // 4: IRFZ44N Standard-Gate TO-220AB
    ComponentVariantSpec {
        max_power_watts: Some(2.4),
        max_voltage: Some(55.0),
        max_current: Some(49.0),
        manufacturer: Some("Infineon Technologies"),
        part_number: Some("IRFZ44N"),
        semi_pkg: Some(SemiconductorPackage::To220),
        pin_map: Some(PIN_MOS_GDS),
        mosfet_profile: Some(MosfetVariantProfile {
            v_dss_max: 55.0,
            v_gs_max: 20.0,
            v_th_typ: 3.0,
            v_th_min: 2.0,
            v_th_max: 4.0,
            rds_on_nom: 0.0175,
            v_gs_test_v: 10.0,
            rds_temp_coeff_per_c: 0.0055,
            c_iss_pf: 1470.0,
            q_g_nc: 63.0,
            body_diode_vf: 0.88,
            r_theta_ja_c_per_w: 62.0,
            c_th_j_per_c: 0.72,
            t_junction_max_c: 175.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-220-IRFZ44N",
            "TO-220 IRFZ44N Std-Gate (55V, 17.5mOhm@10V, G-D-S)",
            "TO-220AB Metal Tab (10V Drive)",
            1.5,
            PhysicalDimensionsMm::new(10.2, 4.5, 15.6, 2.54),
            "Infineon IRFZ44N (TO-220AB, G-D-S, 55V, Vgs(th) 2-4V, 17.5mOhm@10V, Vgs<=+/-20V)",
        )
    },
    // 5: 2N7002 SOT-23 SMD
    ComponentVariantSpec {
        max_power_watts: Some(0.2),
        max_voltage: Some(60.0),
        max_current: Some(0.115),
        manufacturer: Some("ON Semiconductor / Vishay"),
        part_number: Some("2N7002"),
        semi_pkg: Some(SemiconductorPackage::Sot23),
        pin_map: Some(PIN_MOS_SOT23),
        mosfet_profile: Some(MosfetVariantProfile {
            v_dss_max: 60.0,
            v_gs_max: 20.0,
            v_th_typ: 1.8,
            v_th_min: 1.0,
            v_th_max: 2.5,
            rds_on_nom: 5.0,
            v_gs_test_v: 10.0,
            rds_temp_coeff_per_c: 0.006,
            c_iss_pf: 20.0,
            q_g_nc: 0.8,
            body_diode_vf: 0.90,
            r_theta_ja_c_per_w: 625.0,
            c_th_j_per_c: 0.008,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "SOT-23-2N7002",
            "SOT-23 2N7002 SMD (60V, 115mA, 1:G 2:S 3:D)",
            "SOT-23 SMD (2.54mm Breakout)",
            0.75,
            PhysicalDimensionsMm::new(2.9, 1.3, 1.0, 2.54),
            "ON Semi 2N7002 (SOT-23 2.9x1.3x1.0mm SMD adapted to 2.54mm triangle; 60V, 115mA, 200mW)",
        )
    },
];

pub static MOSFET_P_VARIANTS: &[ComponentVariantSpec] = &[
    // 0: BS250 TO-92 P-channel signal FET (Vishay Siliconix S-D-G)
    ComponentVariantSpec {
        max_power_watts: Some(0.83),
        max_voltage: Some(60.0),
        max_current: Some(0.25),
        manufacturer: Some("Vishay Siliconix"),
        part_number: Some("BS250"),
        semi_pkg: Some(SemiconductorPackage::To92),
        pin_map: Some(PIN_MOS_SDG),
        mosfet_profile: Some(MosfetVariantProfile {
            v_dss_max: 60.0,
            v_gs_max: 20.0,
            v_th_typ: 2.2,
            v_th_min: 1.0,
            v_th_max: 3.5,
            rds_on_nom: 5.5,
            v_gs_test_v: 10.0,
            rds_temp_coeff_per_c: 0.006,
            c_iss_pf: 60.0,
            q_g_nc: 1.8,
            body_diode_vf: 0.90,
            r_theta_ja_c_per_w: 150.0,
            c_th_j_per_c: 0.065,
            t_junction_max_c: 150.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-92-BS250",
            "TO-92 BS250 P-FET (-60V, 250mA, S-D-G)",
            "TO-92 Plastic (2.54mm Spread)",
            1.0,
            PhysicalDimensionsMm::new(4.6, 3.6, 4.6, 2.54),
            "Vishay Siliconix BS250 (TO-92, S-D-G, -60V, 250mA, 830mW, Rds(on) typ 5.5 Ohm @ -10V)",
        )
    },
    // 1: IRF9540N TO-220AB P-channel power FET
    ComponentVariantSpec {
        max_power_watts: Some(2.4),
        max_voltage: Some(100.0),
        max_current: Some(23.0),
        manufacturer: Some("Infineon Technologies"),
        part_number: Some("IRF9540N"),
        semi_pkg: Some(SemiconductorPackage::To220),
        pin_map: Some(PIN_MOS_GDS),
        mosfet_profile: Some(MosfetVariantProfile {
            v_dss_max: 100.0,
            v_gs_max: 20.0,
            v_th_typ: 3.0,
            v_th_min: 2.0,
            v_th_max: 4.0,
            rds_on_nom: 0.117,
            v_gs_test_v: 10.0,
            rds_temp_coeff_per_c: 0.006,
            c_iss_pf: 1300.0,
            q_g_nc: 97.0,
            body_diode_vf: 0.95,
            r_theta_ja_c_per_w: 62.0,
            c_th_j_per_c: 0.72,
            t_junction_max_c: 175.0,
        }),
        ..ComponentVariantSpec::empty(
            "TO-220-IRF9540N",
            "TO-220 IRF9540N P-Power (-100V, 117mOhm, G-D-S)",
            "TO-220AB Metal Tab",
            1.5,
            PhysicalDimensionsMm::new(10.2, 4.5, 15.6, 2.54),
            "Infineon IRF9540N (TO-220AB, G-D-S, -100V, 23A silicon / 2.4W free-air, 117mOhm@-10V)",
        )
    },
];

pub static INDUCTOR_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(1.0),
        max_voltage: Some(120.0),
        max_current: Some(1.5),
        ..ComponentVariantSpec::empty(
            "IND-EC24",
            "EC24 Axial Ferrite Choke (1.5A, 1W)",
            "Axial Color-Coded Choke",
            1.0,
            PhysicalDimensionsMm::new(7.0, 3.2, 3.2, 7.62),
            "Bourns 77F / Epcos B82144 Axial Choke (7.0x3.2mm, 7.62mm formed pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(1.5),
        max_voltage: Some(150.0),
        max_current: Some(2.5),
        ..ComponentVariantSpec::empty(
            "IND-DRUM-2A",
            "8x10mm Radial Drum Core (2.5A, 1.5W)",
            "Sleeved Drum Core",
            1.25,
            PhysicalDimensionsMm::new(8.5, 8.5, 10.5, 5.08),
            "Bourns RLB0914 Radial Drum Power Inductor (Ø8.5x10.5mm, 5.08mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(3.0),
        max_voltage: Some(250.0),
        max_current: Some(5.0),
        ..ComponentVariantSpec::empty(
            "IND-TOR-5A",
            "T80-26 Ferrite Toroid (5.0A, 3W)",
            "Wound Toroidal Core",
            1.5,
            PhysicalDimensionsMm::new(20.2, 6.35, 20.2, 10.16),
            "Micrometals T80-26 Iron Powder Toroid (OD 20.2 x 6.35mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(5.0),
        max_voltage: Some(300.0),
        max_current: Some(10.0),
        ..ComponentVariantSpec::empty(
            "IND-TOR-10A",
            "T106-52 Power Toroid (10A, 5W)",
            "Heavy Copper Toroid",
            2.0,
            PhysicalDimensionsMm::new(26.9, 11.1, 26.9, 12.70),
            "Micrometals T106-52 Heavy Winding Toroid (OD 26.9 x 11.1mm)",
        )
    },
];

pub static POTENTIOMETER_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_voltage: Some(200.0),
        ..ComponentVariantSpec::empty(
            "POT-9MM",
            "9mm Thumbwheel Trimpot (0.5W)",
            "Bourns 3362/PTV09 Tripod",
            1.0,
            PhysicalDimensionsMm::new(9.5, 9.5, 11.0, 2.54).with_shaft(4.0, 5.0),
            "Bourns PTV09 / 3362P Carbon Trimpot (9.5x9.5x11.0mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_voltage: Some(250.0),
        ..ComponentVariantSpec::empty(
            "POT-16MM",
            "16mm Panel Rotary Alpha (0.5W)",
            "16mm Knurled Shaft Inline",
            1.5,
            PhysicalDimensionsMm::new(16.0, 16.0, 17.0, 5.08).with_shaft(6.0, 15.0),
            "Alpha RV16AF Rotary Carbon Pot (Ø16x17mm, 5.08mm lug pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(2.0),
        max_voltage: Some(300.0),
        ..ComponentVariantSpec::empty(
            "POT-2W-WW",
            "2W Wirewound Rotary Rheostat",
            "24mm Ceramic/Metal Inline",
            2.0,
            PhysicalDimensionsMm::new(24.0, 24.0, 22.0, 7.62).with_shaft(6.35, 18.0),
            "Vishay RV4 / Bourns 3540 Wirewound (Ø24x22mm, 7.62mm lug pitch)",
        )
    },
];

pub static TRANSFORMER_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(15.0),
        max_voltage: Some(250.0),
        max_current: Some(2.0),
        va_rating: Some(15.0),
        default_turns_ratio: Some(10.0),
        winding_r_ohms: Some(0.45),
        magnetizing_l_h: Some(8.0),
        ..ComponentVariantSpec::empty(
            "XFMR-10-1-15VA",
            "EI-48 Step-Down 10:1 (15VA)",
            "EI-48 Laminated Frame",
            1.0,
            PhysicalDimensionsMm::new(48.0, 40.0, 36.0, 5.08),
            "EI-48 15VA 10:1 Mains Transformer (48x40x36mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(5.0),
        max_voltage: Some(250.0),
        max_current: Some(1.0),
        va_rating: Some(5.0),
        default_turns_ratio: Some(5.0),
        winding_r_ohms: Some(1.2),
        magnetizing_l_h: Some(6.0),
        ..ComponentVariantSpec::empty(
            "XFMR-5-1-5VA",
            "EI-35 Step-Down 5:1 (5VA)",
            "EI-35 PCB Frame",
            0.75,
            PhysicalDimensionsMm::new(35.0, 29.0, 28.0, 5.08),
            "EI-35 5VA 5:1 PCB Transformer (35x29x28mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(10.0),
        max_voltage: Some(250.0),
        max_current: Some(2.0),
        va_rating: Some(10.0),
        default_turns_ratio: Some(2.0),
        winding_r_ohms: Some(0.65),
        magnetizing_l_h: Some(10.0),
        ..ComponentVariantSpec::empty(
            "XFMR-2-1-10VA",
            "EI-41 Step-Down 2:1 (10VA)",
            "EI-41 Frame",
            1.25,
            PhysicalDimensionsMm::new(41.0, 34.0, 32.0, 5.08),
            "EI-41 10VA 2:1 Transformer (41x34x32mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(15.0),
        max_voltage: Some(300.0),
        max_current: Some(2.5),
        va_rating: Some(15.0),
        default_turns_ratio: Some(1.0),
        winding_r_ohms: Some(0.5),
        magnetizing_l_h: Some(14.0),
        ..ComponentVariantSpec::empty(
            "XFMR-1-1-15VA",
            "EI-54 Isolation 1:1 (15VA)",
            "EI-54 Isolation Core",
            1.5,
            PhysicalDimensionsMm::new(54.0, 45.0, 40.0, 7.62),
            "EI-54 15VA 1:1 Isolation Transformer (54x45x40mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(15.0),
        max_voltage: Some(350.0),
        max_current: Some(2.5),
        va_rating: Some(15.0),
        default_turns_ratio: Some(0.5),
        winding_r_ohms: Some(0.45),
        magnetizing_l_h: Some(8.0),
        ..ComponentVariantSpec::empty(
            "XFMR-1-2-15VA",
            "EI-54 Step-Up 1:2 (15VA)",
            "EI-54 Step-Up Frame",
            1.5,
            PhysicalDimensionsMm::new(54.0, 45.0, 40.0, 7.62),
            "EI-54 15VA 1:2 Step-Up Transformer (54x45x40mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(25.0),
        max_voltage: Some(500.0),
        max_current: Some(3.0),
        va_rating: Some(25.0),
        default_turns_ratio: Some(0.2),
        winding_r_ohms: Some(0.4),
        magnetizing_l_h: Some(5.0),
        ..ComponentVariantSpec::empty(
            "XFMR-1-5-25VA",
            "EI-66 Step-Up 1:5 (25VA)",
            "EI-66 Heavy Core",
            1.75,
            PhysicalDimensionsMm::new(66.0, 55.0, 48.0, 7.62),
            "EI-66 25VA 1:5 Step-Up Transformer (66x55x48mm)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(30.0),
        max_voltage: Some(600.0),
        max_current: Some(3.5),
        va_rating: Some(30.0),
        default_turns_ratio: Some(0.1),
        winding_r_ohms: Some(0.35),
        magnetizing_l_h: Some(3.5),
        ..ComponentVariantSpec::empty(
            "XFMR-1-10-30VA",
            "EI-76 HV Step-Up 1:10 (30VA)",
            "EI-76 HV Frame",
            2.0,
            PhysicalDimensionsMm::new(76.0, 64.0, 55.0, 10.16),
            "EI-76 30VA 1:10 HV Step-Up Transformer (76x64x55mm)",
        )
    },
];

pub static DC_MOTOR_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(3.0),
        max_voltage: Some(4.5),
        max_current: Some(1.2),
        motor_v_nom: Some(3.0),
        motor_r_arm: Some(1.8),
        motor_rpm_nom: Some(12000.0),
        ..ComponentVariantSpec::empty(
            "MTR-MICRO",
            "Micro 6x15mm Coreless (3V, 12000 RPM)",
            "6x15mm Coreless Can (2-Hole)",
            0.75,
            PhysicalDimensionsMm::new(6.0, 6.0, 15.0, 2.54).with_shaft(0.8, 4.0),
            "6x15mm Coreless Micro Motor (Ø6.0x15mm, Ø0.8x4mm shaft, 2.54mm 2-hole leads)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(12.0),
        max_voltage: Some(9.0),
        max_current: Some(2.5),
        motor_v_nom: Some(6.0),
        motor_r_arm: Some(3.5),
        motor_rpm_nom: Some(6000.0),
        ..ComponentVariantSpec::empty(
            "MTR-130",
            "FA-130 Hobby Can (6V, 6000 RPM)",
            "130-Size Flat-Sided Can",
            1.0,
            PhysicalDimensionsMm::new(20.4, 15.4, 25.0, 5.08).with_shaft(2.0, 9.5),
            "Mabuchi FA-130RA (20.4x15.4x25.0mm case, Ø2.0x9.5mm shaft, 5.08mm wire spacing)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(15.0),
        max_voltage: Some(10.0),
        max_current: Some(3.5),
        motor_v_nom: Some(6.0),
        motor_r_arm: Some(1.5),
        motor_rpm_nom: Some(8500.0),
        ..ComponentVariantSpec::empty(
            "MTR-260",
            "RE-260 Frame (6V, 8500 RPM)",
            "260-Size Round Metal Can",
            1.25,
            PhysicalDimensionsMm::new(23.8, 23.8, 26.9, 7.62).with_shaft(2.0, 10.5),
            "Mabuchi RE-260RA (Ø23.8x26.9mm case, Ø2.0x10.5mm shaft, 7.62mm lug spacing)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(24.0),
        max_voltage: Some(18.0),
        max_current: Some(3.0),
        motor_v_nom: Some(12.0),
        motor_r_arm: Some(4.2),
        motor_rpm_nom: Some(5500.0),
        ..ComponentVariantSpec::empty(
            "MTR-370",
            "RF-370 12V Motor (12V, 5500 RPM)",
            "370-Size Metal Can",
            1.5,
            PhysicalDimensionsMm::new(24.4, 24.4, 30.8, 7.62).with_shaft(2.0, 12.0),
            "Mabuchi RF-370CA (Ø24.4x30.8mm case, Ø2.0x12.0mm shaft, 7.62mm lug spacing)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(65.0),
        max_voltage: Some(18.0),
        max_current: Some(10.0),
        motor_v_nom: Some(12.0),
        motor_r_arm: Some(0.8),
        motor_rpm_nom: Some(14000.0),
        ..ComponentVariantSpec::empty(
            "MTR-540",
            "RS-540 High-Torque (12V, 14000 RPM)",
            "540-Size Fan-Vented Can",
            1.75,
            PhysicalDimensionsMm::new(35.8, 35.8, 50.0, 12.70).with_shaft(3.175, 13.0),
            "Mabuchi RS-540SH (Ø35.8x50.0mm case, Ø3.175x13.0mm shaft, 12.70mm lugs)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(140.0),
        max_voltage: Some(36.0),
        max_current: Some(12.0),
        motor_v_nom: Some(24.0),
        motor_r_arm: Some(0.65),
        motor_rpm_nom: Some(12000.0),
        ..ComponentVariantSpec::empty(
            "MTR-775",
            "RS-775 Industrial (24V, 12000 RPM)",
            "775-Size Heavy Steel Can",
            2.0,
            PhysicalDimensionsMm::new(42.0, 42.0, 66.5, 15.24).with_shaft(5.0, 17.0),
            "RS-775WC (Ø42.0x66.5mm case, Ø5.0x17.0mm shaft, 15.24mm lugs)",
        )
    },
];

pub static LDR_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(0.09),
        max_voltage: Some(100.0),
        ..ComponentVariantSpec::empty(
            "LDR-GL5516",
            "GL5516 5mm CdS (5-10k @ 10lx, 90mW)",
            "5mm Ceramic CdS Cell",
            0.75,
            PhysicalDimensionsMm::elevated(5.1, 4.3, 2.0, 2.54, 3.0),
            "GL5516 Photocell (5.1x4.3x2.0mm, 2.54mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.10),
        max_voltage: Some(150.0),
        ..ComponentVariantSpec::empty(
            "LDR-GL5528",
            "GL5528 5mm CdS (10-20k @ 10lx, 100mW)",
            "5mm Ceramic CdS Cell",
            1.0,
            PhysicalDimensionsMm::elevated(5.1, 4.3, 2.0, 2.54, 3.0),
            "GL5528 Photocell (5.1x4.3x2.0mm, 2.54mm pitch)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.20),
        max_voltage: Some(250.0),
        ..ComponentVariantSpec::empty(
            "LDR-GL12528",
            "GL12528 12mm Wide CdS (200mW)",
            "12mm Wide Ceramic Cell",
            1.5,
            PhysicalDimensionsMm::elevated(12.0, 10.0, 3.2, 7.62, 3.0),
            "GL12528 Large CdS Cell (12.0x10.0x3.2mm, 7.62mm formed pitch)",
        )
    },
];

pub static MOTION_OPTICAL_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(0.25),
        max_voltage: Some(7.0),
        max_current: Some(0.05),
        ..ComponentVariantSpec::empty(
            "OIM-FC51",
            "FC-51 IR Reflective (40 deg, 3.3-5V)",
            "32x14mm Blue PCB + 2.54mm Header",
            1.0,
            PhysicalDimensionsMm::new(32.0, 14.0, 8.0, 2.54),
            "FC-51 LM393 Reflective IR Sensor (32x14x8mm, fixed 2.54mm 3-pin header)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.35),
        max_voltage: Some(7.0),
        max_current: Some(0.06),
        ..ComponentVariantSpec::empty(
            "OIM-TCRT-LR",
            "TCRT5000 Long-Range IR (42x16mm)",
            "42x16mm Extended PCB + 2.54mm Header",
            1.25,
            PhysicalDimensionsMm::new(42.0, 16.0, 9.0, 2.54),
            "Extended Range Optical Reflective Module (42x16x9mm, fixed 2.54mm 3-pin header)",
        )
    },
];

pub static MOTION_PIR_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(0.25),
        max_voltage: Some(22.0),
        max_current: Some(0.05),
        ..ComponentVariantSpec::empty(
            "PIR-HCSR501",
            "HC-SR501 Wide Fresnel (110 deg, 4.5-20V)",
            "32x24mm PCB + 23mm Fresnel Dome",
            1.0,
            PhysicalDimensionsMm::new(32.0, 24.0, 25.0, 2.54),
            "HC-SR501 PIR Module (32x24x25mm w/ dome, fixed 2.54mm 3-pin header)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.25),
        max_voltage: Some(15.0),
        max_current: Some(0.03),
        ..ComponentVariantSpec::empty(
            "PIR-HCSR501-LR",
            "HC-SR501 High-Sensitivity (36x28mm)",
            "36x28mm PCB + 32mm Multi-Zone Fresnel",
            1.25,
            PhysicalDimensionsMm::new(36.0, 28.0, 30.0, 2.54),
            "High-Sensitivity Fresnel PIR Module (36x28x30mm, fixed 2.54mm 3-pin header)",
        )
    },
];

pub fn variants_for_def(def_id: &str) -> &'static [ComponentVariantSpec] {
    match def_id {
        "resistor" => RESISTOR_VARIANTS,
        "capacitor" => CERAMIC_CAP_VARIANTS,
        "cap_electrolytic" => ELEC_CAP_VARIANTS,
        "cap_elec_low_esr" => LOW_ESR_CAP_VARIANTS,
        "led_red" | "led_green" | "led_yellow" | "led_blue" => LED_VARIANTS,
        "diode" => DIODE_VARIANTS,
        "diode_schottky" => SCHOTTKY_VARIANTS,
        "zener_diode" => ZENER_VARIANTS,
        "bjt_npn" => BJT_NPN_VARIANTS,
        "bjt_pnp" => BJT_PNP_VARIANTS,
        "mosfet_n" => MOSFET_N_VARIANTS,
        "mosfet_p" => MOSFET_P_VARIANTS,
        "inductor" => INDUCTOR_VARIANTS,
        "potentiometer" => POTENTIOMETER_VARIANTS,
        "transformer" => TRANSFORMER_VARIANTS,
        "dc_motor" => DC_MOTOR_VARIANTS,
        "ldr_sensor" => LDR_VARIANTS,
        "motion_optical" => MOTION_OPTICAL_VARIANTS,
        "motion_pir" => MOTION_PIR_VARIANTS,
        _ => &[],
    }
}

pub fn default_variant_index(def_id: &str) -> Option<usize> {
    let list = variants_for_def(def_id);
    if list.is_empty() {
        return None;
    }
    match def_id {
        "resistor"
        | "capacitor"
        | "cap_electrolytic"
        | "cap_elec_low_esr"
        | "led_red"
        | "led_green"
        | "led_yellow"
        | "led_blue"
        | "diode_schottky"
        | "dc_motor"
        | "ldr_sensor" => Some(1),
        _ => Some(0),
    }
}

pub fn nearest_variant_index_for_scale(def_id: &str, size_scale: f32) -> Option<usize> {
    let list = variants_for_def(def_id);
    if list.is_empty() {
        return None;
    }
    let def_idx = default_variant_index(def_id).unwrap_or(0);
    if (size_scale - list[def_idx].size_scale).abs() < 0.05 {
        return Some(def_idx);
    }
    let mut best_idx = def_idx;
    let mut best_dist = f32::INFINITY;
    for (idx, v) in list.iter().enumerate() {
        let d = (v.size_scale - size_scale).abs();
        if d < best_dist - 1e-4 {
            best_dist = d;
            best_idx = idx;
        }
    }
    Some(best_idx)
}

pub fn resolve_variant_index(
    def_id: &str,
    variant_index: Option<usize>,
    size_scale: f32,
) -> Option<usize> {
    let list = variants_for_def(def_id);
    if list.is_empty() {
        return None;
    }
    match variant_index {
        Some(idx) if idx < list.len() => Some(idx),
        _ => nearest_variant_index_for_scale(def_id, size_scale),
    }
}

pub fn resolve_variant(
    def_id: &str,
    variant_index: Option<usize>,
    size_scale: f32,
) -> Option<&'static ComponentVariantSpec> {
    let idx = resolve_variant_index(def_id, variant_index, size_scale)?;
    variants_for_def(def_id).get(idx)
}

/// Real-world package dimensions for single-package / fixed-geometry components.
pub fn fixed_dimensions_mm(def_id: &str) -> PhysicalDimensionsMm {
    if let Some(kind) = BreadboardKind::from_def_id(def_id) {
        let gs = kind.grid_size();
        return PhysicalDimensionsMm::new(
            gs.width as f32 * GRID_PITCH_MM,
            gs.height as f32 * GRID_PITCH_MM,
            8.5,
            GRID_PITCH_MM,
        );
    }
    match def_id {
        "battery_9v" => PhysicalDimensionsMm::new(26.5, 17.5, 48.5, 5.08),
        "dc_source" => PhysicalDimensionsMm::new(35.0, 22.0, 24.0, 5.08),
        "usb_5v_source" => PhysicalDimensionsMm::new(26.0, 18.0, 10.0, 5.08),
        "ac_source" => PhysicalDimensionsMm::new(35.0, 22.0, 20.0, 5.08),
        "ground" => PhysicalDimensionsMm::new(2.54, 2.54, 7.0, 0.0),
        "reg_7805" | "reg_lm317" => PhysicalDimensionsMm::new(10.2, 4.5, 15.6, 2.54),
        "reg_ams1117_33" => PhysicalDimensionsMm::new(10.2, 7.6, 8.0, 2.54),
        "reg_lm2596_adj" => PhysicalDimensionsMm::new(12.7, 4.5, 15.6, 2.54),
        "ic_555" | "mcu_8pin" => PhysicalDimensionsMm::new(9.5, 6.35, 4.6, 2.54),
        "dip_switch_4" => PhysicalDimensionsMm::new(11.6, 9.8, 7.4, 2.54),
        "opamp" => PhysicalDimensionsMm::new(7.6, 7.6, 4.8, 2.54),
        "gate_nand" | "gate_and" => PhysicalDimensionsMm::new(7.6, 7.6, 4.5, 2.54),
        "gate_not" => PhysicalDimensionsMm::new(5.0, 3.5, 4.0, 2.54),
        "spst_switch" => PhysicalDimensionsMm::new(13.2, 7.0, 16.0, 5.08),
        "spdt_switch" => PhysicalDimensionsMm::new(8.5, 4.4, 7.5, 2.54),
        "pushbutton" => PhysicalDimensionsMm::new(6.0, 6.0, 5.0, 2.54),
        "voltmeter" | "ammeter" | "multimeter" | "oscilloscope_probe" => {
            PhysicalDimensionsMm::new(22.0, 14.0, 12.0, 5.08)
        }
        "arduino_uno_r3" => PhysicalDimensionsMm::new(68.6, 53.4, 15.0, 2.54),
        "bench_power_supply" => PhysicalDimensionsMm::new(120.0, 65.0, 55.0, 5.08),
        _ => PhysicalDimensionsMm::new(7.62, 5.08, 10.0, 2.54),
    }
}

fn build_pin_span_x(base_pins: &[PinGeometry], x_positions: &[i32]) -> Vec<PinGeometry> {
    base_pins
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            let mut copy = *p;
            if let Some(&nx) = x_positions.get(idx) {
                copy.local_pos = GridPos::new(nx, p.local_pos.y);
            }
            copy
        })
        .collect()
}

fn centered_body_bounds(
    pins: &[PinGeometry],
    size: GridSize,
    length_mm: f32,
    width_mm: f32,
) -> GridBoundsF {
    let (cx, cy) = if pins.is_empty() {
        (
            (size.width as f32 - 1.0) * 0.5,
            (size.height as f32 - 1.0) * 0.5,
        )
    } else {
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for p in pins {
            min_x = min_x.min(p.local_pos.x);
            min_y = min_y.min(p.local_pos.y);
            max_x = max_x.max(p.local_pos.x);
            max_y = max_y.max(p.local_pos.y);
        }
        (0.5 * (min_x + max_x) as f32, 0.5 * (min_y + max_y) as f32)
    };
    let half_l = 0.5 * (length_mm / GRID_PITCH_MM);
    let half_w = 0.5 * (width_mm / GRID_PITCH_MM);
    GridBoundsF::new(cx - half_l, cy - half_w, cx + half_l, cy + half_w)
}

/// Resolves exact terminal hole coordinates (`2.54 mm` grid), physical body bounds,
/// and datasheet metric dimensions for any component & active variant.
pub fn resolve_component_footprint(
    def_id: &str,
    base: PhysicalFootprint,
    variant_index: Option<usize>,
    size_scale: f32,
) -> ResolvedFootprint {
    let variant = resolve_variant(def_id, variant_index, size_scale);

    if let Some(v) = variant {
        let dims = v.dimensions_mm;
        let (size, pins, body_height_px, local_body_bounds) = match def_id {
            "resistor" => {
                let span = match v.code {
                    "R-0125W" => 1,
                    "R-025W" => 2,
                    "R-050W" => 4,
                    "R-1W" => 5,
                    "R-2W" => 7,
                    "R-5W" => 10,
                    "R-10W" => 20,
                    _ => 2,
                };
                let pins = build_pin_span_x(base.pins, &[0, span]);
                let size = GridSize::new(span + 1, 1);
                let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                let h_px = (dims.body_height_mm * 1.4).round().max(6.0) as u16;
                (size, pins, h_px, bounds)
            }
            "capacitor" => {
                let span = match v.code {
                    "CC-50V-C0G" | "CC-50V-X7R" => 1,
                    "CC-100V-X7R" => 3,
                    "CC-250V-MKP" | "CC-1KV-DISC" => 4,
                    _ => 1,
                };
                let pins = build_pin_span_x(base.pins, &[0, span]);
                let size = GridSize::new(span + 1, 1);
                let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                let h_px = (dims.body_height_mm + 6.0).round().max(9.0) as u16;
                (size, pins, h_px, bounds)
            }
            "cap_electrolytic" | "cap_elec_low_esr" => {
                let span = match v.code {
                    "CE-5x11" | "FR-5x11" | "CE-6x11" | "FR-6x11" => 1,
                    "CE-8x11" | "FR-8x11" | "CE-10x16" | "FR-10x16" | "CE-12x20" | "FR-12x25" => 2,
                    "CE-16x25" | "FR-16x31" => 3,
                    _ => 1,
                };
                let pins = build_pin_span_x(base.pins, &[0, span]);
                let size = GridSize::new(span + 1, 1);
                let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                let h_px = (dims.body_height_mm * 1.15 + 4.0).round().max(12.0) as u16;
                (size, pins, h_px, bounds)
            }
            "led_red" | "led_green" | "led_yellow" | "led_blue" => {
                let span = match v.code {
                    "LED-1W-PWR" => 6,
                    _ => 1,
                };
                let pins = build_pin_span_x(base.pins, &[0, span]);
                let size = GridSize::new(span + 1, 1);
                let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                let h_px = (dims.body_height_mm * 1.1 + 5.0).round().max(10.0) as u16;
                (size, pins, h_px, bounds)
            }
            "diode" | "diode_schottky" | "zener_diode" => {
                let span = match v.code {
                    "DO-35-4148" | "DO-35-BAT85" | "DO-35-500MW" => 2,
                    "DO-41-4001" | "DO-41-4007" | "DO-41-1N5819" | "DO-41-1W" => 3,
                    "DO-201-5408" | "DO-201-1N5822" | "DO-201-5W" => 5,
                    "TO-220-MBR10100" => 2,
                    _ => 2,
                };
                let pins = build_pin_span_x(base.pins, &[0, span]);
                let size = GridSize::new(span + 1, 1);
                let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                let h_px = if v.code == "TO-220-MBR10100" {
                    26
                } else {
                    (dims.body_height_mm * 1.4 + 5.0).round().max(7.0) as u16
                };
                (size, pins, h_px, bounds)
            }
            "bjt_npn" | "bjt_pnp" | "mosfet_n" | "mosfet_p" => {
                let pkg = v.semi_pkg.unwrap_or(SemiconductorPackage::To92);
                let default_map = if matches!(def_id, "mosfet_n" | "mosfet_p") {
                    PIN_MOS_GDS
                } else {
                    PIN_BJT_BCE
                };
                let pin_map = v.pin_map.unwrap_or(default_map);
                let (size, coords, h_px): (GridSize, [(i32, i32); 3], u16) = match pkg {
                    SemiconductorPackage::To92 => (GridSize::new(3, 1), [(0, 0), (1, 0), (2, 0)], 13),
                    SemiconductorPackage::To18 => (GridSize::new(3, 2), [(0, 1), (1, 0), (2, 1)], 15),
                    SemiconductorPackage::To126 => (GridSize::new(3, 1), [(0, 0), (1, 0), (2, 0)], 19),
                    SemiconductorPackage::To220 => (GridSize::new(3, 1), [(0, 0), (1, 0), (2, 0)], 26),
                    SemiconductorPackage::To247 => (GridSize::new(5, 1), [(0, 0), (2, 0), (4, 0)], 32),
                    SemiconductorPackage::Sot23 => (GridSize::new(3, 2), [(0, 1), (2, 1), (1, 0)], 9),
                };
                let pins: Vec<PinGeometry> = (0..3)
                    .map(|idx| PinGeometry {
                        id: PinId(pin_map[idx].0 as u16),
                        name: pin_map[idx].1,
                        local_pos: GridPos::new(coords[idx].0, coords[idx].1),
                        exit_dir: crate::core::coord::CardinalDir::South,
                    })
                    .collect();
                let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                (size, pins, h_px, bounds)
            }
            "inductor" => {
                let span = match v.code {
                    "IND-EC24" => 3,
                    "IND-DRUM-2A" => 2,
                    "IND-TOR-5A" => 4,
                    "IND-TOR-10A" => 5,
                    _ => 2,
                };
                let pins = build_pin_span_x(base.pins, &[0, span]);
                let size = GridSize::new(span + 1, 1);
                let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                let h_px = (dims.body_height_mm * 1.15 + 5.0).round().max(9.0) as u16;
                (size, pins, h_px, bounds)
            }
            "potentiometer" => {
                if v.code == "POT-9MM" {
                    let pins = base.pins.to_vec();
                    let size = base.size;
                    let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                    (size, pins, 18, bounds)
                } else {
                    let step = if v.code == "POT-2W-WW" { 3 } else { 2 };
                    let pins: Vec<PinGeometry> = base
                        .pins
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            let mut copy = *p;
                            copy.local_pos = GridPos::new((i as i32) * step, 0);
                            copy.exit_dir = crate::core::coord::CardinalDir::South;
                            copy
                        })
                        .collect();
                    let size = GridSize::new(step * 2 + 1, 1);
                    let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                    let h_px = if v.code == "POT-2W-WW" { 32 } else { 26 };
                    (size, pins, h_px, bounds)
                }
            }
            "transformer" => {
                let (w_span, h_span, h_px) = match v.code {
                    "XFMR-5-1-5VA" => (3, 2, 22),
                    "XFMR-2-1-10VA" => (3, 2, 24),
                    "XFMR-10-1-15VA" => (4, 2, 27),
                    "XFMR-1-1-15VA" | "XFMR-1-2-15VA" => (5, 3, 30),
                    "XFMR-1-5-25VA" => (6, 3, 34),
                    "XFMR-1-10-30VA" => (7, 4, 38),
                    _ => (4, 2, 27),
                };
                let coords = [(0, 0), (0, h_span), (w_span, 0), (w_span, h_span)];
                let pins: Vec<PinGeometry> = base
                    .pins
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let mut copy = *p;
                        if let Some(&(px, py)) = coords.get(i) {
                            copy.local_pos = GridPos::new(px, py);
                        }
                        copy
                    })
                    .collect();
                let size = GridSize::new(w_span + 1, h_span + 1);
                let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                (size, pins, h_px, bounds)
            }
            "dc_motor" => {
                let (span, h_px) = match v.code {
                    "MTR-MICRO" => (1, 22),
                    "MTR-130" => (2, 38),
                    "MTR-260" => (3, 44),
                    "MTR-370" => (3, 48),
                    "MTR-540" => (5, 62),
                    "MTR-775" => (6, 74),
                    _ => (2, 38),
                };
                let pins = build_pin_span_x(base.pins, &[0, span]);
                let size = GridSize::new(span + 1, 1);
                let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                (size, pins, h_px, bounds)
            }
            "ldr_sensor" => {
                let span = if v.code == "LDR-GL12528" { 3 } else { 1 };
                let pins = build_pin_span_x(base.pins, &[0, span]);
                let size = GridSize::new(span + 1, 1);
                let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                let h_px = if span == 3 { 12 } else { 8 };
                (size, pins, h_px, bounds)
            }
            "motion_optical" => {
                // Header remains fixed 2.54mm 3-pin at (0,0),(0,1),(0,2); PCB extends East.
                let pins = base.pins.to_vec();
                let size = GridSize::new(3, 3);
                let len_g = dims.body_length_mm / GRID_PITCH_MM;
                let half_w = 0.5 * (dims.body_width_mm / GRID_PITCH_MM);
                let bounds = GridBoundsF::new(-0.35, 1.0 - half_w, -0.35 + len_g, 1.0 + half_w);
                let h_px = (dims.body_height_mm * 1.4).round() as u16;
                (size, pins, h_px, bounds)
            }
            "motion_pir" => {
                // Header remains fixed 2.54mm 3-pin at (0,1),(1,1),(2,1); square/rect PCB + dome centered on pin 2 (x=1).
                let pins = base.pins.to_vec();
                let size = GridSize::new(3, 2);
                let half_l = 0.5 * (dims.body_length_mm / GRID_PITCH_MM);
                let half_w = 0.5 * (dims.body_width_mm / GRID_PITCH_MM);
                let bounds = GridBoundsF::new(1.0 - half_l, 0.5 - half_w, 1.0 + half_l, 0.5 + half_w);
                let h_px = (dims.body_height_mm * 0.95).round() as u16;
                (size, pins, h_px, bounds)
            }
            _ => {
                let size = base.scaled_size(size_scale);
                let pins: Vec<PinGeometry> = base
                    .pins
                    .iter()
                    .map(|p| {
                        let mut copy = *p;
                        copy.local_pos = base.scaled_pin_local(p.local_pos, size_scale);
                        copy
                    })
                    .collect();
                let bounds = centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm);
                (size, pins, base.body_height_px, bounds)
            }
        };

        return ResolvedFootprint {
            size,
            body_height_px,
            pins,
            dimensions_mm: dims,
            local_body_bounds,
        };
    }

    // Non-variant component path
    let mut dims = fixed_dimensions_mm(def_id);
    let size = base.scaled_size(size_scale);
    let pins: Vec<PinGeometry> = base
        .pins
        .iter()
        .map(|p| {
            let mut copy = *p;
            copy.local_pos = base.scaled_pin_local(p.local_pos, size_scale);
            copy
        })
        .collect();
    if (size_scale - 1.0).abs() > 1e-3 && !matches!(def_id, "arduino_uno_r3" | "bench_power_supply" | "ground") {
        let s = size_scale.clamp(0.5, 2.0);
        dims.body_length_mm *= s;
        dims.body_width_mm *= s;
        dims.body_height_mm *= s.clamp(0.75, 1.65);
        dims.pin_pitch_mm *= s;
    }

    let local_body_bounds = match def_id {
        "arduino_uno_r3" => GridBoundsF::new(-0.4, -0.4, 17.4, 8.4),
        "bench_power_supply" => GridBoundsF::new(-0.35, -0.35, 4.35, 2.35),
        "ground" => GridBoundsF::new(-0.45, -0.45, 0.45, 0.45),
        "reg_7805" | "reg_lm317" | "reg_ams1117_33" | "reg_lm2596_adj" => {
            centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm)
        }
        _ if BreadboardKind::from_def_id(def_id).is_some() => GridBoundsF::new(
            -0.5,
            -0.5,
            (size.width as f32) - 0.5,
            (size.height as f32) - 0.5,
        ),
        _ => centered_body_bounds(&pins, size, dims.body_length_mm, dims.body_width_mm),
    };

    ResolvedFootprint {
        size,
        body_height_px: base.body_height_px,
        pins,
        dimensions_mm: dims,
        local_body_bounds,
    }
}

