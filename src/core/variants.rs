/// Datasheet-backed component physical package and electrical rating variants.
///
/// Every variant table encodes real-world package dimensions, power/voltage/current
/// limits, and optical/magnetic/mechanical characteristics from standard manufacturer
/// datasheets so changing a component's variant alters both its physical footprint
/// and its real simulated operating envelope.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComponentVariantSpec {
    pub code: &'static str,
    pub label: &'static str,
    pub package_name: &'static str,
    /// Grid footprint multiplier aligned with `PhysicalFootprint::scaled_pin_local`
    pub size_scale: f32,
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
    /// Manufacturer / series reference
    pub datasheet_note: &'static str,
}

impl ComponentVariantSpec {
    const fn empty(
        code: &'static str,
        label: &'static str,
        package_name: &'static str,
        size_scale: f32,
        datasheet_note: &'static str,
    ) -> Self {
        Self {
            code,
            label,
            package_name,
            size_scale,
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
            "Yageo CFR-12JR-52 (0.125W @ 70C, 150V max)",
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
            "Yageo CFR-25JT-52 (0.25W @ 70C, 250V max)",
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
            "Yageo CFR-50JT-52 (0.5W @ 70C, 350V max)",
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
            "Yageo RSF100JB (1.0W @ 70C, 500V max)",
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
            "Vishay PR02 (2.0W @ 70C, 500V max)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(5.0),
        max_voltage: Some(750.0),
        ..ComponentVariantSpec::empty(
            "R-5W",
            "5W Ceramic Cement",
            "SQP 5W Radial/Axial (9.5x22mm)",
            2.0,
            "TE Connectivity SQP5 / Bourns PW5 (5W @ 70C)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(10.0),
        max_voltage: Some(1000.0),
        ..ComponentVariantSpec::empty(
            "R-10W",
            "10W Wirewound Ceramic",
            "SQP 10W Power Block (10x48mm)",
            2.0,
            "Yageo SQP10A (10W Wirewound @ 70C)",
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
            "Murata RDE5C2A101 (50V C0G / NP0)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(50.0),
        cap_farads: Some(100e-9),
        cap_esr_ohms: Some(0.05),
        ..ComponentVariantSpec::empty(
            "CC-50V-X7R",
            "5mm Ceramic X7R (50V)",
            "Radial 5.08mm Pitch X7R",
            1.0,
            "Murata GRM/RDER71H104K (100nF 50V X7R)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(100.0),
        cap_farads: Some(470e-9),
        cap_esr_ohms: Some(0.03),
        ..ComponentVariantSpec::empty(
            "CC-100V-X7R",
            "7.5mm Film / X7R (100V)",
            "Radial Box Film 7.5mm",
            1.25,
            "TDK B32520 / Kemet C320 (470nF 100V)",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(250.0),
        cap_farads: Some(1.0e-6),
        cap_esr_ohms: Some(0.02),
        ..ComponentVariantSpec::empty(
            "CC-250V-MKP",
            "10mm MKP Polypropylene (250V)",
            "Box Film 10mm Pitch",
            1.5,
            "WIMA MKP4 1.0uF 250VDC",
        )
    },
    ComponentVariantSpec {
        max_voltage: Some(1000.0),
        cap_farads: Some(10e-9),
        cap_esr_ohms: Some(0.05),
        ..ComponentVariantSpec::empty(
            "CC-1KV-DISC",
            "1kV HV Y5P Ceramic Disc",
            "HV Blue Disc 10mm",
            2.0,
            "Vishay HVCC / Murata DE2 (1kV DC Safety Disc)",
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
            "Nichicon UVR1C100MDD (16V 10uF 85C)",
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
            "Nichicon UVR1E101MDD / EEU-FR1E101 Class (25V 100uF)",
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
            "Nichicon UPW1V221MPD (35V 220uF)",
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
            "Panasonic EEU-FR1H471 (50V 470uF 105C)",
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
            "Panasonic EEU-FC1J102 (63V 1000uF 105C)",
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
            "Nichicon UHE2A222MHD (100V 2200uF)",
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
            "Panasonic FR Series 5x11mm Low-Z @ 100kHz",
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
            "Panasonic EEU-FR1E101 (0.13 Ohm @ 100kHz, 455mA ripple)",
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
            "Panasonic EEU-FR1V221 (0.085 Ohm @ 100kHz)",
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
            "Panasonic EEU-FR1H471L (0.056 Ohm @ 100kHz)",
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
            "Panasonic EEU-FR1J102 (0.032 Ohm @ 100kHz)",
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
            "Nichicon UHW2A222MHD (0.022 Ohm @ 100kHz)",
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
            "Vishay TLHR4400 Class (3mm Diffused, 80 mcd @ 10mA, 60 deg)",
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
            "Kingbright WP7113ID Class (5mm Diffused, 250 mcd @ 20mA, 60 deg)",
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
            "Broadcom HLMP-EG08 Class (5mm Clear, 6000 mcd @ 20mA, 20 deg beam)",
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
            "Generic 8mm 0.15W Wide Flood Emitter (1400 mcd @ 30mA, 120 deg)",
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
            "Hex Star / 1W Dome Emitter",
            2.0,
            "Lumileds Luxeon Rebel 1W Class (45000 mcd @ 350mA, 110 deg)",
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
            "Vishay 1N4148 (V_RRM=100V, I_F=300mA, P=0.5W)",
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
            "ON Semi 1N4001G (V_RRM=50V, I_F(AV)=1.0A)",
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
            "ON Semi 1N4007G (V_RRM=1000V, I_F(AV)=1.0A)",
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
            "Vishay 1N5408 (V_RRM=1000V, I_F(AV)=3.0A, P=3W)",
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
            "NXP / Vishay BAT85 (V_R=30V, I_F=200mA)",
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
            "ON Semi 1N5822 (V_RRM=40V, I_F(AV)=3.0A)",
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
            "ON Semi 1N5819 (V_RRM=40V, I_F(AV)=1.0A)",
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
            "ON Semi MBR10100 (V_RRM=100V, I_F=10A)",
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
            "Vishay BZX55C5V1 (500mW @ 25C, +/-5%)",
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
            "Vishay 1N4733A (1.0W Zener)",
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
            "ON Semi 1N5338B (5.0W Zener)",
        )
    },
];

pub static BJT_NPN_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(0.625),
        max_voltage: Some(40.0),
        max_current: Some(0.6),
        ..ComponentVariantSpec::empty(
            "TO-92-PN2222A",
            "TO-92 PN2222A (40V, 600mA, 0.625W)",
            "TO-92 EBC Plastic",
            1.0,
            "ON Semi PN2222A (V_CEO=40V, I_C=600mA, P_D=625mW)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(1.25),
        max_voltage: Some(80.0),
        max_current: Some(1.5),
        ..ComponentVariantSpec::empty(
            "TO-126-BD139",
            "TO-126 BD139 Medium Power (80V, 1.5A)",
            "TO-126 Bolt-Hole Body",
            1.5,
            "STMicro BD139 (V_CEO=80V, I_C=1.5A, 1.25W free air)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(2.0),
        max_voltage: Some(100.0),
        max_current: Some(3.0),
        ..ComponentVariantSpec::empty(
            "TO-220-TIP31C",
            "TO-220 TIP31C Power (100V, 3.0A)",
            "TO-220 Metal Tab",
            2.0,
            "ON Semi TIP31C (V_CEO=100V, I_C=3A, 2W free air)",
        )
    },
];

pub static BJT_PNP_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(0.625),
        max_voltage: Some(40.0),
        max_current: Some(0.2),
        ..ComponentVariantSpec::empty(
            "TO-92-2N3906",
            "TO-92 2N3906 (40V, 200mA, 0.625W)",
            "TO-92 EBC Plastic",
            1.0,
            "ON Semi 2N3906 (V_CEO=-40V, I_C=200mA, P_D=625mW)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(1.25),
        max_voltage: Some(80.0),
        max_current: Some(1.5),
        ..ComponentVariantSpec::empty(
            "TO-126-BD140",
            "TO-126 BD140 Medium Power (80V, 1.5A)",
            "TO-126 Bolt-Hole Body",
            1.5,
            "STMicro BD140 (V_CEO=-80V, I_C=1.5A, 1.25W free air)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(2.0),
        max_voltage: Some(100.0),
        max_current: Some(3.0),
        ..ComponentVariantSpec::empty(
            "TO-220-TIP32C",
            "TO-220 TIP32C Power (100V, 3.0A)",
            "TO-220 Metal Tab",
            2.0,
            "ON Semi TIP32C (V_CEO=-100V, I_C=3A, 2W free air)",
        )
    },
];

pub static MOSFET_N_VARIANTS: &[ComponentVariantSpec] = &[
    ComponentVariantSpec {
        max_power_watts: Some(2.0),
        max_voltage: Some(55.0),
        max_current: Some(5.0),
        ..ComponentVariantSpec::empty(
            "TO-220-IRLZ44N",
            "TO-220 IRLZ44N Logic-Level (55V, 5A)",
            "TO-220AB Metal Tab",
            1.0,
            "Infineon IRLZ44N (V_DSS=55V, 5A free-air wire cap, 2W free air)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.4),
        max_voltage: Some(60.0),
        max_current: Some(0.2),
        ..ComponentVariantSpec::empty(
            "TO-92-2N7000",
            "TO-92 2N7000 Signal FET (60V, 200mA)",
            "TO-92 Plastic",
            1.0,
            "ON Semi 2N7000 (V_DSS=60V, I_D=200mA, P_D=400mW)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(4.5),
        max_voltage: Some(200.0),
        max_current: Some(20.0),
        ..ComponentVariantSpec::empty(
            "TO-247-IRFP260N",
            "TO-247 IRFP260N Heavy Power (200V, 20A)",
            "TO-247AC High-Power Tab",
            1.75,
            "Infineon IRFP260N (V_DSS=200V, 4.5W free air)",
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
            "Bourns 77F / Epcos B82144 Axial Choke (1.5A, 1W)",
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
            "Bourns RLB0914 Radial Drum Power Inductor",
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
            "Micrometals T80-26 Iron Powder Toroid (5A)",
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
            "Micrometals T106-52 Heavy Winding Toroid (10A)",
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
            "Bourns 3362/PTV09 Vertical",
            1.0,
            "Bourns PTV09 / 3362P Carbon Trimpot (0.5W, 200V)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.5),
        max_voltage: Some(250.0),
        ..ComponentVariantSpec::empty(
            "POT-16MM",
            "16mm Panel Rotary Alpha (0.5W)",
            "16mm Knurled Shaft Body",
            1.5,
            "Alpha RV16AF Rotary Carbon Pot (0.5W, 250V)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(2.0),
        max_voltage: Some(300.0),
        ..ComponentVariantSpec::empty(
            "POT-2W-WW",
            "2W Wirewound Rotary Rheostat",
            "24mm Ceramic/Metal Body",
            2.0,
            "Vishay RV4 / Bourns 3540 Wirewound (2W)",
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
            "Standard 10:1 Mains Step-Down Transformer (e.g., 120V -> 12V, 15VA)",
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
            1.0,
            "5:1 Step-Down Transformer (5VA, e.g., 120V -> 24V)",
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
            "2:1 Step-Down Transformer (10VA)",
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
            "1:1 Galvanic Isolation Transformer (15VA)",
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
            "1:2 Voltage Step-Up Transformer (ratio Np:Ns = 0.5, 15VA)",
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
            "1:5 Step-Up Transformer (ratio Np:Ns = 0.2, 25VA)",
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
            "1:10 HV Step-Up Transformer (ratio Np:Ns = 0.1, 30VA)",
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
            "6x15mm Cylindrical Can",
            0.75,
            "Miniature Coreless Pager/Drone Motor (3V, 1.8 Ohm, 12k RPM)",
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
            "Mabuchi FA-130 Class Hobby DC Motor (6V, 3.5 Ohm, 6000 RPM)",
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
            "Mabuchi RE-260 Class Motor (6V, 1.5 Ohm, 8500 RPM)",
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
            "Mabuchi RF-370 Class Pump/Actuator Motor (12V, 4.2 Ohm)",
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
            "Mabuchi RS-540 Class Brushed Motor (12V, 0.8 Ohm, 14k RPM)",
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
            "RS-775 24V High-Power Brushed Motor (24V, 0.65 Ohm)",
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
            "GL5516 Photocell (100V max, 90mW, ~7k @ 10 lux)",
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
            "GL5528 Photocell (150V max, 100mW, ~15k @ 10 lux)",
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
            "GL12528 Large CdS Cell (250V max, 200mW)",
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
            "32x14mm Blue PCB + Twin 5mm IR",
            1.0,
            "FC-51 LM393 Reflective IR Motion Sensor (3.3-5.5V, ~15mA, 40-deg beam)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.35),
        max_voltage: Some(7.0),
        max_current: Some(0.06),
        ..ComponentVariantSpec::empty(
            "OIM-TCRT-LR",
            "TCRT5000 Long-Range IR (1.25x)",
            "Dual-Pot Extended PCB",
            1.25,
            "Extended Range Optical Reflective Sensor (3.3-5.5V, ~20mA)",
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
            "HC-SR501 BISS0001 PIR Module (4.5-20V in, 3.3V out, 110-deg cone)",
        )
    },
    ComponentVariantSpec {
        max_power_watts: Some(0.25),
        max_voltage: Some(15.0),
        max_current: Some(0.03),
        ..ComponentVariantSpec::empty(
            "PIR-HCSR501-LR",
            "HC-SR501 High-Sensitivity (1.25x)",
            "Large 32mm Multi-Zone Fresnel",
            1.25,
            "High-Sensitivity Fresnel PIR Module (4.5-15V, 3.3V out)",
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
