use pixelcircuit::core::breadboard::BreadboardKind;
use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, GridSize, Rotation};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{deserialize_topology, serialize_topology};
use pixelcircuit::core::topology::{ComponentId, Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::core::variants::{
    resolve_component_footprint, resolve_variant, variants_for_def, SemiconductorPackage,
};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::transient::TransientEngine;
use pixelcircuit::sim::workspace::SolverWorkspace;

fn add_dc_supply(topo: &mut TopologyStore, catalog: &ComponentCatalog, pos: GridPos, volts: f64) -> ComponentId {
    let id = topo
        .add_component("dc_source", pos, Rotation::Deg0, catalog)
        .unwrap();
    topo.set_component_param(id, "voltage", volts);
    topo.set_component_param(id, "r_internal", 0.0);
    topo.set_component_param(id, "i_limit", 50.0);
    id
}

fn add_resistor(topo: &mut TopologyStore, catalog: &ComponentCatalog, pos: GridPos, ohms: f64) -> ComponentId {
    let id = topo
        .add_component("resistor", pos, Rotation::Deg0, catalog)
        .unwrap();
    topo.set_component_param(id, "resistance", ohms);
    topo.set_component_param(id, "power_rating", 10.0);
    id
}

fn wire(topo: &mut TopologyStore, a: (ComponentId, u16), b: (ComponentId, u16)) {
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(a.0, PinId(a.1))),
        Endpoint::Terminal(TerminalRef::new(b.0, PinId(b.1))),
        vec![],
    )
    .unwrap();
}

#[test]
fn bjt_variants_enforce_ic_and_temp_dependent_hfe_vbe_and_early_voltage() {
    let catalog = ComponentCatalog::new();

    // Helper: common-emitter NPN stage (Vcc=12V, Rc=100 Ohm, Rb driven by Vb)
    let run_ce = |variant_idx: usize, vb: f64, rb: f64, vcc_v: f64, rc_ohms: f64, temp_c: f64| {
        let mut topo = TopologyStore::new();
        let vcc = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 0), vcc_v);
        let vb_src = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 4), vb);
        let rc = add_resistor(&mut topo, &catalog, GridPos::new(6, 0), rc_ohms);
        let rb_comp = add_resistor(&mut topo, &catalog, GridPos::new(6, 4), rb);
        let q = topo
            .add_component("bjt_npn", GridPos::new(12, 2), Rotation::Deg0, &catalog)
            .unwrap();
        topo.set_component_variant(q, variant_idx, &catalog);
        topo.component_mut(q).unwrap().temp_c = temp_c;
        let gnd = topo
            .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
            .unwrap();

        wire(&mut topo, (vcc, 1), (gnd, 1));
        wire(&mut topo, (vb_src, 1), (gnd, 1));
        wire(&mut topo, (q, 3), (gnd, 1)); // Emitter -> GND
        wire(&mut topo, (vcc, 2), (rc, 1));
        wire(&mut topo, (rc, 2), (q, 2)); // Collector
        wire(&mut topo, (vb_src, 2), (rb_comp, 1));
        wire(&mut topo, (rb_comp, 2), (q, 1)); // Base

        let netlist = compile_netlist(&topo, &catalog);
        let mut ws = SolverWorkspace::default();
        let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).unwrap();
        sol.transistor_telemetry[&q].clone()
    };

    // 1. Distinct gain across families at ~0.1 mA base drive:
    //    BC547B (idx 3, hFE~290) vs PN2222A (idx 0, hFE~200) vs TIP31C (idx 2, hFE~45)
    let t_bc547 = run_ce(3, 5.0, 43_000.0, 12.0, 100.0, 25.0);
    let t_pn2222 = run_ce(0, 5.0, 43_000.0, 12.0, 100.0, 25.0);
    let t_tip31 = run_ce(2, 5.0, 43_000.0, 12.0, 100.0, 25.0);

    assert_eq!(t_bc547.part_number, "BC547B");
    assert_eq!(t_pn2222.part_number, "PN2222A");
    assert_eq!(t_tip31.part_number, "TIP31C");
    assert!(
        t_bc547.effective_gain_or_rds > t_pn2222.effective_gain_or_rds,
        "BC547B hFE ({}) should exceed PN2222A ({})",
        t_bc547.effective_gain_or_rds,
        t_pn2222.effective_gain_or_rds
    );
    assert!(
        t_pn2222.effective_gain_or_rds > t_tip31.effective_gain_or_rds * 2.0,
        "PN2222A hFE ({}) should far exceed power TIP31C ({})",
        t_pn2222.effective_gain_or_rds,
        t_tip31.effective_gain_or_rds
    );

    // 2. Current-dependent beta roll-off on BC547B: microamp (~15 uA) & high-current (>60 mA) roll off vs ~1 mA mid-band peak
    let t_uamp = run_ce(3, 0.72, 1_500_000.0, 10.0, 100.0, 25.0); // Ic ~ 15 uA
    let t_mid = run_ce(3, 5.0, 1_000_000.0, 10.0, 100.0, 25.0);   // Ic ~ 1.3 mA (peak hFE band)
    let t_high = run_ce(3, 5.0, 1_000.0, 12.0, 100.0, 25.0);      // high current / saturation
    assert!(
        t_uamp.effective_gain_or_rds < t_mid.effective_gain_or_rds,
        "Low-Ic recombination should reduce hFE: uA={} vs mid={}",
        t_uamp.effective_gain_or_rds,
        t_mid.effective_gain_or_rds
    );
    assert!(
        t_high.effective_gain_or_rds < t_mid.effective_gain_or_rds,
        "High-Ic knee / saturation should reduce effective hFE: high={} vs mid={}",
        t_high.effective_gain_or_rds,
        t_mid.effective_gain_or_rds
    );

    // 3. Temperature dependence: at 100 C, Vbe drops (~-2mV/C) and hFE rises
    let t_cold = run_ce(3, 5.0, 100_000.0, 10.0, 100.0, 25.0);
    let t_hot = run_ce(3, 5.0, 100_000.0, 10.0, 100.0, 100.0);
    assert!(
        t_hot.v_1_3 < t_cold.v_1_3 - 0.08,
        "Vbe must drop with rising Tj: cold={}V vs hot={}V",
        t_cold.v_1_3,
        t_hot.v_1_3
    );
    assert!(
        t_hot.i_main_amps > t_cold.i_main_amps,
        "Collector current at fixed Rb should increase when hot due to lower Vbe & higher hFE"
    );

    // 4. Early voltage V_AF: increasing Vce from 5V to 25V increases Ic in forward-active
    let t_vce_low = run_ce(0, 5.0, 100_000.0, 6.0, 10.0, 25.0);
    let t_vce_high = run_ce(0, 5.0, 100_000.0, 26.0, 10.0, 25.0);
    assert_eq!(t_vce_low.region, "Forward Active");
    assert_eq!(t_vce_high.region, "Forward Active");
    assert!(
        t_vce_high.i_main_amps > t_vce_low.i_main_amps * 1.10,
        "Early effect must increase Ic with higher Vce: low={}A, high={}A",
        t_vce_low.i_main_amps,
        t_vce_high.i_main_amps
    );

    // 5. PNP 2N3906 (idx 0): Emitter at +12V, Base at 9V through 20k, Collector -> 1k -> GND
    let mut topo = TopologyStore::new();
    let vcc = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 0), 12.0);
    let vb = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 4), 9.0);
    let rb = add_resistor(&mut topo, &catalog, GridPos::new(6, 4), 20_000.0);
    let rc = add_resistor(&mut topo, &catalog, GridPos::new(6, 0), 100.0);
    let q_pnp = topo
        .add_component("bjt_pnp", GridPos::new(12, 2), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd = topo
        .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();
    wire(&mut topo, (vcc, 1), (gnd, 1));
    wire(&mut topo, (vb, 1), (gnd, 1));
    wire(&mut topo, (vcc, 2), (q_pnp, 3)); // Emitter = +12V
    wire(&mut topo, (vb, 2), (rb, 1));
    wire(&mut topo, (rb, 2), (q_pnp, 1)); // Base pulled toward 9V
    wire(&mut topo, (q_pnp, 2), (rc, 1));
    wire(&mut topo, (rc, 2), (gnd, 1));

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::default();
    let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).unwrap();
    let tt_pnp = &sol.transistor_telemetry[&q_pnp];
    assert_eq!(tt_pnp.part_number, "2N3906");
    assert!(!tt_pnp.is_positive_polarity);
    assert!(tt_pnp.i_main_amps > 0.015, "PNP should source collector current into GND load");
}

#[test]
fn darlington_tip120_and_tip125_model_dual_vbe_bleeder_and_high_gain() {
    let catalog = ComponentCatalog::new();
    let npn_vars = variants_for_def("bjt_npn");
    let tip120_idx = npn_vars.iter().position(|v| v.part_number == Some("TIP120")).unwrap();
    let pn2222_idx = npn_vars.iter().position(|v| v.part_number == Some("PN2222A")).unwrap();
    let tip31c_idx = npn_vars.iter().position(|v| v.part_number == Some("TIP31C")).unwrap();

    let eval_npn = |vi: usize, vb: f64, rb: f64, rc_ohms: f64| {
        let mut topo = TopologyStore::new();
        let vcc = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 0), 12.0);
        let vb_src = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 4), vb);
        let rc = add_resistor(&mut topo, &catalog, GridPos::new(6, 0), rc_ohms);
        let rb_comp = add_resistor(&mut topo, &catalog, GridPos::new(6, 4), rb);
        let q = topo
            .add_component("bjt_npn", GridPos::new(12, 2), Rotation::Deg0, &catalog)
            .unwrap();
        topo.set_component_variant(q, vi, &catalog);
        let gnd = topo
            .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
            .unwrap();
        wire(&mut topo, (vcc, 1), (gnd, 1));
        wire(&mut topo, (vb_src, 1), (gnd, 1));
        wire(&mut topo, (q, 3), (gnd, 1));
        wire(&mut topo, (vcc, 2), (rc, 1));
        wire(&mut topo, (rc, 2), (q, 2));
        wire(&mut topo, (vb_src, 2), (rb_comp, 1));
        wire(&mut topo, (rb_comp, 2), (q, 1));
        let netlist = compile_netlist(&topo, &catalog);
        let mut ws = SolverWorkspace::default();
        let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).unwrap();
        sol.transistor_telemetry[&q].clone()
    };

    // 1. At Vb = 0.95 V: single-junction PN2222A turns ON, Darlington TIP120 stays OFF (Vbe ~ 1.38V)
    let pn_low = eval_npn(pn2222_idx, 0.95, 100.0, 100.0);
    let tip_low = eval_npn(tip120_idx, 0.95, 100.0, 100.0);
    assert!(pn_low.i_main_amps > 0.05, "PN2222A must turn on at 0.95V");
    assert!(
        tip_low.i_main_amps < 1e-3,
        "TIP120 Darlington must remain OFF at 0.95V (Ic={})",
        tip_low.i_main_amps
    );

    // 2. Internal 8.12 kOhm bleeder shunt on TIP120 draws ~0.5V / 8.12k ~ 61 uA at 0.5 V
    let tip_bleed = eval_npn(tip120_idx, 0.50, 100.0, 100.0);
    assert!(
        tip_bleed.i_ctrl_amps > 40e-6 && tip_bleed.i_ctrl_amps < 90e-6,
        "TIP120 internal B-E bleeder current expected ~61 uA, got {} A",
        tip_bleed.i_ctrl_amps
    );

    // 3. Under weak base drive (Vb=5V, Rb=2.2k -> ~1.6mA), TIP120 drives 10 Ohm load near 1A
    //    whereas single-stage TIP31C cannot saturate the 10 Ohm load, AND TIP120 Vce(sat) > 0.65V
    let tip120_drive = eval_npn(tip120_idx, 5.0, 2200.0, 10.0);
    let tip31c_drive = eval_npn(tip31c_idx, 5.0, 2200.0, 10.0);
    assert!(tip120_drive.is_darlington);
    assert!(
        tip120_drive.i_main_amps > 0.95,
        "TIP120 should drive >0.95A with 1.6mA base current (got {})",
        tip120_drive.i_main_amps
    );
    assert!(
        tip31c_drive.i_main_amps < 0.25,
        "TIP31C single-stage should only deliver <0.25A with 1.8mA base current (got {})",
        tip31c_drive.i_main_amps
    );
    assert!(
        tip120_drive.v_2_3 > 0.60,
        "Darlington Vce(sat) cannot collapse below ~0.65V (got {}V)",
        tip120_drive.v_2_3
    );

    // 4. PNP Darlington TIP125 high-side switch
    let pnp_vars = variants_for_def("bjt_pnp");
    let tip125_idx = pnp_vars.iter().position(|v| v.part_number == Some("TIP125")).unwrap();
    let mut topo = TopologyStore::new();
    let vcc = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 0), 12.0);
    let vb = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 4), 5.0);
    let rb = add_resistor(&mut topo, &catalog, GridPos::new(6, 4), 4700.0);
    let rc = add_resistor(&mut topo, &catalog, GridPos::new(6, 0), 10.0);
    let q = topo
        .add_component("bjt_pnp", GridPos::new(12, 2), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_variant(q, tip125_idx, &catalog);
    let gnd = topo
        .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();
    wire(&mut topo, (vcc, 1), (gnd, 1));
    wire(&mut topo, (vb, 1), (gnd, 1));
    wire(&mut topo, (vcc, 2), (q, 3)); // Emitter = 12V
    wire(&mut topo, (vb, 2), (rb, 1));
    wire(&mut topo, (rb, 2), (q, 1)); // Base driven from 5V -> Veb ~ 1.4V, Ib ~ 1.2mA
    wire(&mut topo, (q, 2), (rc, 1));
    wire(&mut topo, (rc, 2), (gnd, 1));

    let netlist = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::default();
    let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).unwrap();
    let tt = &sol.transistor_telemetry[&q];
    assert_eq!(tt.part_number, "TIP125");
    assert!(tt.is_darlington);
    assert!(tt.i_main_amps > 0.90, "TIP125 should deliver >0.9A (got {})", tt.i_main_amps);
    assert!(tt.v_1_3 > 1.15, "TIP125 |Vbe| should reflect dual junction (got {}V)", tt.v_1_3);
}

#[test]
fn mosfet_n_and_p_channel_gate_threshold_rds_on_and_body_diode() {
    let catalog = ComponentCatalog::new();
    let n_vars = variants_for_def("mosfet_n");
    let irlz44n_idx = n_vars.iter().position(|v| v.part_number == Some("IRLZ44N")).unwrap();
    let irfz44n_idx = n_vars.iter().position(|v| v.part_number == Some("IRFZ44N")).unwrap();

    let eval_nmos = |vi: usize, vgs_drive: f64, temp_c: f64| {
        let mut topo = TopologyStore::new();
        let vdd = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 0), 10.0);
        let vg = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 4), vgs_drive);
        let r_load = add_resistor(&mut topo, &catalog, GridPos::new(6, 0), 2.0);
        let m = topo
            .add_component("mosfet_n", GridPos::new(12, 2), Rotation::Deg0, &catalog)
            .unwrap();
        topo.set_component_variant(m, vi, &catalog);
        topo.component_mut(m).unwrap().temp_c = temp_c;
        let gnd = topo
            .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
            .unwrap();
        wire(&mut topo, (vdd, 1), (gnd, 1));
        wire(&mut topo, (vg, 1), (gnd, 1));
        wire(&mut topo, (m, 3), (gnd, 1)); // Source -> GND
        wire(&mut topo, (vdd, 2), (r_load, 1));
        wire(&mut topo, (r_load, 2), (m, 2)); // Drain
        wire(&mut topo, (vg, 2), (m, 1)); // Gate
        let netlist = compile_netlist(&topo, &catalog);
        let mut ws = SolverWorkspace::default();
        let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).unwrap();
        sol.transistor_telemetry[&m].clone()
    };

    // 1. At 3.3V logic gate drive: IRLZ44N (Vth=1.5V) conducts strongly; IRFZ44N (Vth=3.0V) barely turns on
    let irlz_3v3 = eval_nmos(irlz44n_idx, 3.3, 25.0);
    let irfz_3v3 = eval_nmos(irfz44n_idx, 3.3, 25.0);
    assert!(
        irlz_3v3.i_main_amps > 4.2 && irlz_3v3.v_2_3 < 0.6,
        "IRLZ44N must switch a 5A load hard ON at 3.3V (Id={}, Vds={})",
        irlz_3v3.i_main_amps,
        irlz_3v3.v_2_3
    );
    assert!(
        irfz_3v3.i_main_amps < irlz_3v3.i_main_amps * 0.5,
        "IRFZ44N must struggle at 3.3V gate drive compared to IRLZ44N (irfz={}, irlz={})",
        irfz_3v3.i_main_amps,
        irlz_3v3.i_main_amps
    );

    // 2. At 10V gate drive: IRFZ44N drops below 30 mOhm and rises when heated to 125 C
    let irfz_10v_cold = eval_nmos(irfz44n_idx, 10.0, 25.0);
    let irfz_10v_hot = eval_nmos(irfz44n_idx, 10.0, 125.0);
    assert!(
        irfz_10v_cold.effective_gain_or_rds < 0.035,
        "IRFZ44N Rds(on) @ 10V should be ~17.5 mOhm, got {}",
        irfz_10v_cold.effective_gain_or_rds
    );
    assert!(
        irfz_10v_hot.effective_gain_or_rds > irfz_10v_cold.effective_gain_or_rds * 1.3,
        "MOSFET Rds(on) must increase at 125C: cold={} vs hot={}",
        irfz_10v_cold.effective_gain_or_rds,
        irfz_10v_hot.effective_gain_or_rds
    );

    // 3. P-channel IRF9540N (mosfet_p idx 1) high-side switching: Source=+12V, Drain->10 Ohm->GND
    let eval_pmos = |vg_volts: f64| {
        let mut topo = TopologyStore::new();
        let vdd = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 0), 12.0);
        let vg = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 4), vg_volts);
        let r_load = add_resistor(&mut topo, &catalog, GridPos::new(6, 0), 10.0);
        let mp = topo
            .add_component("mosfet_p", GridPos::new(12, 2), Rotation::Deg0, &catalog)
            .unwrap();
        topo.set_component_variant(mp, 1, &catalog); // IRF9540N
        let gnd = topo
            .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
            .unwrap();
        wire(&mut topo, (vdd, 1), (gnd, 1));
        wire(&mut topo, (vg, 1), (gnd, 1));
        wire(&mut topo, (vdd, 2), (mp, 3)); // Source = +12V
        wire(&mut topo, (vg, 2), (mp, 1));  // Gate
        wire(&mut topo, (mp, 2), (r_load, 1)); // Drain -> Load -> GND
        wire(&mut topo, (r_load, 2), (gnd, 1));
        let netlist = compile_netlist(&topo, &catalog);
        let mut ws = SolverWorkspace::default();
        let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).unwrap();
        (sol.transistor_telemetry[&mp].clone(), sol.component_readings[&r_load].voltage_drop.abs())
    };
    let (p_off, v_load_off) = eval_pmos(12.0); // Vgs = 0V -> OFF
    let (p_on, v_load_on) = eval_pmos(0.0);   // Vgs = -12V -> ON
    assert_eq!(p_off.part_number, "IRF9540N");
    assert!(!p_off.is_positive_polarity);
    assert!(v_load_off < 0.05, "P-FET must be OFF when Vg == Vs (load={}V)", v_load_off);
    assert!(v_load_on > 11.5, "P-FET must pass high-side +12V when Vg=0V (load={}V)", v_load_on);
    assert_eq!(p_on.region, "Triode (Ohmic)");

    // 4. Body diode polarity:
    //    N-ch IRLZ44N (Gate=0V, Source=+5V, Drain->100 Ohm->GND) conducts S -> D (~4.1V on Drain)
    let mut topo_nd = TopologyStore::new();
    let vs = add_dc_supply(&mut topo_nd, &catalog, GridPos::new(0, 0), 5.0);
    let r_d = add_resistor(&mut topo_nd, &catalog, GridPos::new(6, 0), 100.0);
    let mn = topo_nd
        .add_component("mosfet_n", GridPos::new(12, 2), Rotation::Deg0, &catalog)
        .unwrap();
    let gnd_n = topo_nd
        .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();
    wire(&mut topo_nd, (vs, 1), (gnd_n, 1));
    wire(&mut topo_nd, (vs, 2), (mn, 3)); // Source = +5V
    wire(&mut topo_nd, (mn, 1), (gnd_n, 1)); // Gate = 0V (channel OFF)
    wire(&mut topo_nd, (mn, 2), (r_d, 1)); // Drain -> 100 Ohm -> GND
    wire(&mut topo_nd, (r_d, 2), (gnd_n, 1));
    let nl_nd = compile_netlist(&topo_nd, &catalog);
    let mut ws = SolverWorkspace::default();
    let sol_nd = solve_dc(&topo_nd, &nl_nd, &catalog, &mut ws).unwrap();
    assert!(
        sol_nd.component_readings[&r_d].voltage_drop.abs() > 3.7,
        "N-MOSFET body diode must conduct from Source to Drain when Vs > Vd"
    );

    //    P-ch IRF9540N (Gate=+5V, Drain=+5V, Source->100 Ohm->GND) conducts D -> S
    let mut topo_pd = TopologyStore::new();
    let vd = add_dc_supply(&mut topo_pd, &catalog, GridPos::new(0, 0), 5.0);
    let r_s = add_resistor(&mut topo_pd, &catalog, GridPos::new(6, 0), 100.0);
    let mp = topo_pd
        .add_component("mosfet_p", GridPos::new(12, 2), Rotation::Deg0, &catalog)
        .unwrap();
    topo_pd.set_component_variant(mp, 1, &catalog);
    let gnd_p = topo_pd
        .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
        .unwrap();
    wire(&mut topo_pd, (vd, 1), (gnd_p, 1));
    wire(&mut topo_pd, (vd, 2), (mp, 2)); // Drain = +5V
    wire(&mut topo_pd, (vd, 2), (mp, 1)); // Gate = +5V (channel OFF since Vsg <= 0)
    wire(&mut topo_pd, (mp, 3), (r_s, 1)); // Source -> 100 Ohm -> GND
    wire(&mut topo_pd, (r_s, 2), (gnd_p, 1));
    let nl_pd = compile_netlist(&topo_pd, &catalog);
    let sol_pd = solve_dc(&topo_pd, &nl_pd, &catalog, &mut ws).unwrap();
    assert!(
        sol_pd.component_readings[&r_s].voltage_drop.abs() > 3.5,
        "P-MOSFET body diode must conduct from Drain to Source when Vd > Vs"
    );
}

#[test]
fn transistor_and_mosfet_breakdown_faults_and_transient_gate_capacitance() {
    let catalog = ComponentCatalog::new();

    // 1. Gate oxide overvoltage on IRLZ44N (Vgs = 22V > Vgs(max)=16V) triggers fault & damage
    {
        let mut topo = TopologyStore::new();
        let vdd = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 0), 5.0);
        let vg = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 4), 22.0);
        let r_load = add_resistor(&mut topo, &catalog, GridPos::new(6, 0), 10.0);
        let m = topo
            .add_component("mosfet_n", GridPos::new(12, 2), Rotation::Deg0, &catalog)
            .unwrap();
        let gnd = topo
            .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
            .unwrap();
        wire(&mut topo, (vdd, 1), (gnd, 1));
        wire(&mut topo, (vg, 1), (gnd, 1));
        wire(&mut topo, (m, 3), (gnd, 1));
        wire(&mut topo, (vdd, 2), (r_load, 1));
        wire(&mut topo, (r_load, 2), (m, 2));
        wire(&mut topo, (vg, 2), (m, 1));

        let netlist = compile_netlist(&topo, &catalog);
        let mut engine = TransientEngine::new();
        let mut ws = SolverWorkspace::default();
        let sol = engine.step(0.01, &topo, &netlist, &catalog, &mut ws, None).unwrap();
        assert_eq!(
            sol.transistor_telemetry[&m].fault_tag,
            Some("|V_GS| > V_GS(max) Oxide Breakdown")
        );

        let mut failed_any = false;
        for _ in 0..8 {
            let failed = engine
                .step_with_thermal(0.01, 0.5, &mut topo, &netlist, &catalog, &mut ws, None)
                .unwrap();
            if failed.iter().any(|(cid, _)| *cid == m) {
                failed_any = true;
                break;
            }
        }
        assert!(failed_any && topo.component(m).unwrap().damaged);
    }

    // 2. BJT BC547B Emitter-Base reverse breakdown (Veb = 9V > Vebo = 6.0V) triggers fault
    {
        let mut topo = TopologyStore::new();
        let ve = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 0), 9.0);
        let rb = add_resistor(&mut topo, &catalog, GridPos::new(6, 4), 100.0);
        let q = topo
            .add_component("bjt_npn", GridPos::new(12, 2), Rotation::Deg0, &catalog)
            .unwrap();
        topo.set_component_variant(q, 3, &catalog); // BC547B
        let gnd = topo
            .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
            .unwrap();
        wire(&mut topo, (ve, 1), (gnd, 1));
        wire(&mut topo, (ve, 2), (q, 3)); // Emitter = +9V
        wire(&mut topo, (q, 1), (rb, 1));
        wire(&mut topo, (rb, 2), (gnd, 1)); // Base pulled to GND
        let netlist = compile_netlist(&topo, &catalog);
        let mut ws = SolverWorkspace::default();
        let sol = solve_dc(&topo, &netlist, &catalog, &mut ws).unwrap();
        assert_eq!(
            sol.transistor_telemetry[&q].fault_tag,
            Some("V_EB > V_EBO Breakdown")
        );
    }

    // 3. Transient C_iss gate RC delay on IRFP260N (Ciss = 4050 pF, Rg = 10 kOhm -> tau = 40.5 us)
    {
        let mut topo = TopologyStore::new();
        let vdd = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 0), 12.0);
        let vg = add_dc_supply(&mut topo, &catalog, GridPos::new(0, 4), 10.0);
        let r_load = add_resistor(&mut topo, &catalog, GridPos::new(6, 0), 10.0);
        let r_gate = add_resistor(&mut topo, &catalog, GridPos::new(6, 4), 10_000.0);
        let m = topo
            .add_component("mosfet_n", GridPos::new(12, 2), Rotation::Deg0, &catalog)
            .unwrap();
        topo.set_component_variant(m, 2, &catalog); // IRFP260N (Vth=3.0V, Ciss=4050pF)
        let gnd = topo
            .add_component("ground", GridPos::new(0, 8), Rotation::Deg0, &catalog)
            .unwrap();
        wire(&mut topo, (vdd, 1), (gnd, 1));
        wire(&mut topo, (vg, 1), (gnd, 1));
        wire(&mut topo, (m, 3), (gnd, 1));
        wire(&mut topo, (vdd, 2), (r_load, 1));
        wire(&mut topo, (r_load, 2), (m, 2));
        wire(&mut topo, (vg, 2), (r_gate, 1));
        wire(&mut topo, (r_gate, 2), (m, 1));

        let netlist = compile_netlist(&topo, &catalog);
        let mut engine = TransientEngine::new();
        let mut ws = SolverWorkspace::default();

        // First microsecond step (5 us << 40.5 us tau): Vgs starts from 0V, should be < Vth=3.0V -> OFF
        let s1 = engine.step(5e-6, &topo, &netlist, &catalog, &mut ws, None).unwrap();
        let tt1 = &s1.transistor_telemetry[&m];
        assert!(
            tt1.v_1_3 < 2.2 && tt1.i_main_amps < 0.05,
            "At t=5us, gate Ciss should hold Vgs below threshold (Vgs={}V, Id={}A)",
            tt1.v_1_3,
            tt1.i_main_amps
        );

        // Advance 30 steps (150 us ~ 3.7 tau): gate charges past Vth and MOSFET turns fully ON
        let mut s_end = s1;
        for _ in 0..30 {
            s_end = engine.step(5e-6, &topo, &netlist, &catalog, &mut ws, None).unwrap();
        }
        let tt_end = &s_end.transistor_telemetry[&m];
        assert!(
            tt_end.v_1_3 > 8.5 && tt_end.i_main_amps > 1.1,
            "After 155us, gate should be charged and MOSFET conducting (Vgs={}V, Id={}A)",
            tt_end.v_1_3,
            tt_end.i_main_amps
        );
    }
}

#[test]
fn package_pinouts_footprints_and_pxc_persistence_match_datasheets() {
    let catalog = ComponentCatalog::new();

    let check_pins = |def_id: &str, part: &str, expected_pkg: SemiconductorPackage, expected_size: GridSize, expected_pins: &[(u16, &str, (i32, i32))]| {
        let def = catalog.by_id(def_id).unwrap();
        let vars = variants_for_def(def_id);
        let vi = vars
            .iter()
            .position(|v| v.part_number == Some(part))
            .unwrap_or_else(|| panic!("missing variant {part} on {def_id}"));
        let v = resolve_variant(def_id, Some(vi), vars[vi].size_scale).unwrap();
        assert_eq!(v.semi_pkg, Some(expected_pkg));
        let rf = resolve_component_footprint(def_id, def.footprint, Some(vi), v.size_scale);
        assert_eq!(rf.size, expected_size, "{def_id}::{part} grid size mismatch");
        let got: Vec<(u16, &str, (i32, i32))> = rf
            .pins
            .iter()
            .map(|p| (p.id.0, p.name, (p.local_pos.x, p.local_pos.y)))
            .collect();
        assert_eq!(got.as_slice(), expected_pins, "{def_id}::{part} pinout mismatch");
    };

    check_pins("bjt_npn", "PN2222A", SemiconductorPackage::To92, GridSize::new(3, 1), &[(3, "E", (0, 0)), (1, "B", (1, 0)), (2, "C", (2, 0))]);
    check_pins("bjt_npn", "BC547B", SemiconductorPackage::To92, GridSize::new(3, 1), &[(2, "C", (0, 0)), (1, "B", (1, 0)), (3, "E", (2, 0))]);
    check_pins("bjt_npn", "BD139", SemiconductorPackage::To126, GridSize::new(3, 1), &[(3, "E", (0, 0)), (2, "C", (1, 0)), (1, "B", (2, 0))]);
    check_pins("bjt_npn", "TIP120", SemiconductorPackage::To220, GridSize::new(3, 1), &[(1, "B", (0, 0)), (2, "C", (1, 0)), (3, "E", (2, 0))]);
    check_pins("bjt_npn", "2N2222A (TO-18)", SemiconductorPackage::To18, GridSize::new(3, 2), &[(3, "E", (0, 1)), (1, "B", (1, 0)), (2, "C", (2, 1))]);
    check_pins("bjt_npn", "MMBT2222A", SemiconductorPackage::Sot23, GridSize::new(3, 2), &[(1, "B", (0, 1)), (3, "E", (2, 1)), (2, "C", (1, 0))]);

    check_pins("mosfet_n", "IRLZ44N", SemiconductorPackage::To220, GridSize::new(3, 1), &[(1, "G", (0, 0)), (2, "D", (1, 0)), (3, "S", (2, 0))]);
    check_pins("mosfet_n", "2N7000", SemiconductorPackage::To92, GridSize::new(3, 1), &[(3, "S", (0, 0)), (1, "G", (1, 0)), (2, "D", (2, 0))]);
    check_pins("mosfet_n", "BS170", SemiconductorPackage::To92, GridSize::new(3, 1), &[(2, "D", (0, 0)), (1, "G", (1, 0)), (3, "S", (2, 0))]);
    check_pins("mosfet_n", "IRFP260N", SemiconductorPackage::To247, GridSize::new(5, 1), &[(1, "G", (0, 0)), (2, "D", (2, 0)), (3, "S", (4, 0))]);
    check_pins("mosfet_n", "2N7002", SemiconductorPackage::Sot23, GridSize::new(3, 2), &[(1, "G", (0, 1)), (3, "S", (2, 1)), (2, "D", (1, 0))]);

    check_pins("mosfet_p", "BS250", SemiconductorPackage::To92, GridSize::new(3, 1), &[(3, "S", (0, 0)), (2, "D", (1, 0)), (1, "G", (2, 0))]);
    check_pins("mosfet_p", "IRF9540N", SemiconductorPackage::To220, GridSize::new(3, 1), &[(1, "G", (0, 0)), (2, "D", (1, 0)), (3, "S", (2, 0))]);

    // Verify breadboard insertion respects swapped 2N7000 (S-G-D) vs BS170 (D-G-S) physical holes
    let mut topo = TopologyStore::new();
    let bb = topo.add_breadboard(BreadboardKind::Board400, GridPos::new(0, 0), Rotation::Deg0);
    let (e5, e10) = {
        let bb_inst = topo.breadboard(bb).unwrap();
        let e5_id = bb_inst.holes().iter().find(|h| h.label == "E5").unwrap().id;
        let e10_id = bb_inst.holes().iter().find(|h| h.label == "E10").unwrap().id;
        (bb_inst.hole_world_pos(e5_id).unwrap(), bb_inst.hole_world_pos(e10_id).unwrap())
    };
    let m2n7000 = topo.add_component("mosfet_n", e5, Rotation::Deg0, &catalog).unwrap();
    topo.set_component_variant(m2n7000, 1, &catalog); // 2N7000: S@col5, G@col6, D@col7
    let mbs170 = topo.add_component("mosfet_n", e10, Rotation::Deg0, &catalog).unwrap();
    topo.set_component_variant(mbs170, 3, &catalog); // BS170: D@col10, G@col11, S@col12

    let netlist = compile_netlist(&topo, &catalog);
    let col5 = topo.breadboard(bb).unwrap().holes().iter().find(|h| h.label == "A5").unwrap().id;
    let col10 = topo.breadboard(bb).unwrap().holes().iter().find(|h| h.label == "A10").unwrap().id;
    assert_eq!(
        netlist.net_of_hole(pixelcircuit::core::topology::BreadboardHoleRef::new(bb, col5)),
        netlist.net_of(TerminalRef::new(m2n7000, PinId(3))), // 2N7000 left leg = Source
    );
    assert_eq!(
        netlist.net_of_hole(pixelcircuit::core::topology::BreadboardHoleRef::new(bb, col10)),
        netlist.net_of(TerminalRef::new(mbs170, PinId(2))), // BS170 left leg = Drain
    );

    // .pxc persistence roundtrip across new variants + mosfet_p
    let mut save_topo = TopologyStore::new();
    let q_tip120 = save_topo.add_component("bjt_npn", GridPos::new(2, 2), Rotation::Deg90, &catalog).unwrap();
    save_topo.set_component_variant(q_tip120, 7, &catalog);
    let m_pfet = save_topo.add_component("mosfet_p", GridPos::new(10, 2), Rotation::Deg180, &catalog).unwrap();
    save_topo.set_component_variant(m_pfet, 1, &catalog);
    let json = serialize_topology(&save_topo);
    let loaded = deserialize_topology(&json, &catalog).unwrap();
    assert_eq!(loaded.component(q_tip120).unwrap().variant_index, Some(7));
    assert_eq!(loaded.component(m_pfet).unwrap().def_id, "mosfet_p");
    assert_eq!(loaded.component(m_pfet).unwrap().variant_index, Some(1));
}
