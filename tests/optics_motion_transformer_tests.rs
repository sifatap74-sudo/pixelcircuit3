use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::transient::TransientEngine;
use pixelcircuit::sim::workspace::SolverWorkspace;

fn wire_pins(
    topo: &mut TopologyStore,
    a_comp: pixelcircuit::core::topology::ComponentId,
    a_pin: u16,
    b_comp: pixelcircuit::core::topology::ComponentId,
    b_pin: u16,
) {
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(a_comp, PinId(a_pin))),
        Endpoint::Terminal(TerminalRef::new(b_comp, PinId(b_pin))),
        vec![],
    )
    .unwrap();
}

#[test]
fn transformer_step_up_isolation_dc_collapse_and_va_overload() {
    let catalog = ComponentCatalog::new();

    // 1. Step-Up 1:5 (turns_ratio = 0.2) & 1:10 (turns_ratio = 0.1) + Galvanic Isolation
    let run_step_up = |variant_idx: usize, r_load_ohms: f64| -> (f64, usize) {
        let mut topo = TopologyStore::new();
        let ac = topo
            .add_component("ac_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
            .unwrap();
        topo.set_component_param(ac, "v_peak", 10.0);
        topo.set_component_param(ac, "freq_hz", 50.0);
        topo.set_component_param(ac, "r_internal", 0.05);

        let xfmr = topo
            .add_component("transformer", GridPos::new(6, 0), Rotation::Deg0, &catalog)
            .unwrap();
        assert!(topo.set_component_variant(xfmr, variant_idx, &catalog));

        let r_load = topo
            .add_component("resistor", GridPos::new(12, 0), Rotation::Deg0, &catalog)
            .unwrap();
        topo.set_component_param(r_load, "resistance", r_load_ohms);

        // Primary island (Pin 1/2)
        wire_pins(&mut topo, ac, 1, xfmr, 1);
        wire_pins(&mut topo, ac, 2, xfmr, 2);
        // Secondary island (Pin 3/4) — no galvanic wire between primary & secondary
        wire_pins(&mut topo, xfmr, 3, r_load, 1);
        wire_pins(&mut topo, xfmr, 4, r_load, 2);

        let nl = compile_netlist(&topo, &catalog);
        let mut ws = SolverWorkspace::new();
        let mut engine = TransientEngine::new();

        let mut peak_sec = 0.0_f64;
        // Simulate 3 cycles at 50 Hz (60 ms) so magnetizing transient settles
        for _ in 0..120 {
            let sol = engine
                .step(0.0005, &topo, &nl, &catalog, &mut ws, None)
                .unwrap();
            let v_load = sol.component_readings[&r_load].voltage_drop.abs();
            if v_load > peak_sec {
                peak_sec = v_load;
            }
        }
        (peak_sec, nl.islands.len())
    };

    // Variant 5: 1:5 Step-Up (ratio = 0.2), 10 Vpk primary -> ~50 Vpk secondary
    let (v_peak_1_5, islands_1_5) = run_step_up(5, 2_000.0);
    assert!(
        islands_1_5 >= 2,
        "Primary and secondary must be galvanically isolated islands, got {islands_1_5}"
    );
    assert!(
        (44.0..=52.0).contains(&v_peak_1_5),
        "Expected ~50V secondary peak for 1:5 step-up from 10Vpk, got {v_peak_1_5}"
    );

    // Variant 6: 1:10 Step-Up (ratio = 0.1), 10 Vpk primary -> ~100 Vpk secondary
    let (v_peak_1_10, _) = run_step_up(6, 5_000.0);
    assert!(
        (85.0..=104.0).contains(&v_peak_1_10),
        "Expected ~100V secondary peak for 1:10 step-up from 10Vpk, got {v_peak_1_10}"
    );

    // 2. Steady DC primary produces 0V induced output in DC solve and collapses in transient
    let mut dc_topo = TopologyStore::new();
    let psu = dc_topo.ensure_bench_supply(&catalog);
    dc_topo.set_component_param(psu, "enabled", 1.0);
    dc_topo.set_component_param(psu, "voltage", 12.0);
    dc_topo.set_component_param(psu, "i_limit", 5.0);

    let xfmr_dc = dc_topo
        .add_component("transformer", GridPos::new(6, 0), Rotation::Deg0, &catalog)
        .unwrap();
    dc_topo.set_component_variant(xfmr_dc, 4, &catalog); // 1:2 step-up

    let r_dc = dc_topo
        .add_component("resistor", GridPos::new(12, 0), Rotation::Deg0, &catalog)
        .unwrap();
    dc_topo.set_component_param(r_dc, "resistance", 1_000.0);

    wire_pins(&mut dc_topo, psu, 2, xfmr_dc, 1);
    wire_pins(&mut dc_topo, psu, 1, xfmr_dc, 2);
    wire_pins(&mut dc_topo, xfmr_dc, 3, r_dc, 1);
    wire_pins(&mut dc_topo, xfmr_dc, 4, r_dc, 2);

    let dc_nl = compile_netlist(&dc_topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let dc_sol = solve_dc(&dc_topo, &dc_nl, &catalog, &mut ws).unwrap();
    assert!(
        dc_sol.component_readings[&r_dc].voltage_drop.abs() < 1e-4,
        "Steady DC solve must yield 0V on transformer secondary"
    );

    let mut dc_engine = TransientEngine::new();
    let mut initial_v = 0.0;
    let mut late_v = 0.0;
    for step in 0..80 {
        let sol = dc_engine
            .step(0.5, &dc_topo, &dc_nl, &catalog, &mut ws, None)
            .unwrap();
        let v = sol.component_readings[&r_dc].voltage_drop.abs();
        if step == 0 {
            initial_v = v;
        }
        late_v = v;
    }
    assert!(
        late_v < initial_v * 0.2 && late_v < 2.0,
        "DC excitation on transformer primary should collapse induced secondary EMF over time (initial={initial_v}, late={late_v})"
    );

    // 3. VA overload vs safe VA thermal behavior
    let run_va_thermal = |r_load_ohms: f64| -> (bool, f64) {
        let mut topo = TopologyStore::new();
        let ac = topo
            .add_component("ac_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
            .unwrap();
        topo.set_component_param(ac, "v_peak", 50.0);
        topo.set_component_param(ac, "freq_hz", 50.0);
        topo.set_component_param(ac, "r_internal", 0.05);

        let xfmr = topo
            .add_component("transformer", GridPos::new(6, 0), Rotation::Deg0, &catalog)
            .unwrap();
        topo.set_component_variant(xfmr, 1, &catalog); // 5:1 5VA -> ~10V secondary, r_w=1.2

        let r_load = topo
            .add_component("resistor", GridPos::new(12, 0), Rotation::Deg0, &catalog)
            .unwrap();
        topo.set_component_param(r_load, "resistance", r_load_ohms);
        topo.set_component_variant(r_load, 6, &catalog); // 10W resistor so load doesn't fail first

        wire_pins(&mut topo, ac, 1, xfmr, 1);
        wire_pins(&mut topo, ac, 2, xfmr, 2);
        wire_pins(&mut topo, xfmr, 3, r_load, 1);
        wire_pins(&mut topo, xfmr, 4, r_load, 2);

        let nl = compile_netlist(&topo, &catalog);
        let mut ws = SolverWorkspace::new();
        let mut engine = TransientEngine::new();
        for _ in 0..240 {
            let _ = engine.step_with_thermal(0.002, 1.0, &mut topo, &nl, &catalog, &mut ws, None);
        }
        let c = topo.component(xfmr).unwrap();
        (c.damaged, c.damage)
    };

    let (safe_damaged, safe_dmg) = run_va_thermal(50.0); // ~1.0VA < 5VA
    let (over_damaged, over_dmg) = run_va_thermal(1.0); // ~20VA >> 5VA while I_pri < 1.0A
    assert!(
        !safe_damaged && safe_dmg < 0.05,
        "Lightly loaded 5VA transformer should stay healthy: damaged={safe_damaged}, dmg={safe_dmg}"
    );
    assert!(
        over_damaged || over_dmg > 0.25,
        "Heavily overloaded 5VA transformer should accumulate VA/thermal damage: damaged={over_damaged}, dmg={over_dmg}"
    );
}

#[test]
fn optical_field_couples_energized_leds_to_ldr_with_distance_angle_and_occlusion() {
    let catalog = ComponentCatalog::new();

    let eval_ldr = |led_pos: Option<(GridPos, Rotation, usize, f64)>,
                    blocker_pos: Option<GridPos>|
     -> (f64, f64, usize, usize) {
        let mut topo = TopologyStore::new();
        let psu = topo.ensure_bench_supply(&catalog);
        topo.set_component_param(psu, "enabled", 1.0);
        topo.set_component_param(psu, "voltage", 5.0);
        topo.set_component_param(psu, "i_limit", 1.0);

        let ldr = topo
            .add_component("ldr_sensor", GridPos::new(10, 0), Rotation::Deg0, &catalog)
            .unwrap();
        // Dark ambient so ONLY optical LED irradiance illuminates the LDR
        topo.set_component_param(ldr, "illumination", 0.0);

        wire_pins(&mut topo, psu, 2, ldr, 1);
        wire_pins(&mut topo, psu, 1, ldr, 2);

        if let Some((pos, rot, var_idx, r_ser_ohms)) = led_pos {
            let led = topo.add_component("led_red", pos, rot, &catalog).unwrap();
            let _ = topo.set_component_variant(led, var_idx, &catalog);
            let r_lim = topo
                .add_component("resistor", GridPos::new(pos.x, pos.y + 4), Rotation::Deg0, &catalog)
                .unwrap();
            topo.set_component_param(r_lim, "resistance", r_ser_ohms);
            wire_pins(&mut topo, psu, 2, r_lim, 1);
            wire_pins(&mut topo, r_lim, 2, led, 1);
            wire_pins(&mut topo, led, 2, psu, 1);
        }

        if let Some(b_pos) = blocker_pos {
            let _blocker = topo
                .add_component("transformer", b_pos, Rotation::Deg0, &catalog)
                .unwrap();
        }

        let nl = compile_netlist(&topo, &catalog);
        let mut ws = SolverWorkspace::new();
        let mut engine = TransientEngine::new();
        let sol = engine
            .step(0.01, &topo, &nl, &catalog, &mut ws, None)
            .unwrap();
        let r = &sol.component_readings[&ldr];
        let r_ldr_ohms = if r.current_amps.abs() > 1e-12 {
            (r.voltage_drop / r.current_amps).abs()
        } else {
            1e9
        };
        let reading = engine
            .optical_field
            .ldr_readings
            .get(&ldr)
            .copied()
            .unwrap_or_default();
        (
            r_ldr_ohms,
            reading.incident_lux,
            reading.visible_led_count,
            reading.occluded_led_count,
        )
    };

    // A. Dark baseline (no LED)
    let (r_dark, lux_dark, vis_dark, _) = eval_ldr(None, None);
    assert_eq!(vis_dark, 0);
    assert!(lux_dark < 1e-6);
    assert!(r_dark > 100_000.0, "Dark LDR should be >100k Ohm, got {r_dark}");

    // B. Bright narrow-beam 5mm UHB LED (variant 2, 6000 mcd) aimed East at LDR (10, 0) from (2, 0)
    let (r_near, lux_near, vis_near, occ_near) =
        eval_ldr(Some((GridPos::new(2, 0), Rotation::Deg0, 2, 150.0)), None);
    assert_eq!(vis_near, 1);
    assert_eq!(occ_near, 0);
    assert!(lux_near > 50.0, "Expected high lux from close 6000 mcd LED, got {lux_near}");
    assert!(
        r_near < r_dark * 0.1,
        "LDR resistance should drop sharply under LED illumination (near={r_near}, dark={r_dark})"
    );

    // C. Inverse-square distance falloff: compare 250mcd standard 5mm LED close vs far (un-saturated)
    let (r_std_near, lux_std_near, _, _) =
        eval_ldr(Some((GridPos::new(2, 0), Rotation::Deg0, 1, 150.0)), None);
    let (r_std_far, lux_std_far, _, _) =
        eval_ldr(Some((GridPos::new(-30, 0), Rotation::Deg0, 1, 150.0)), None);
    assert!(
        lux_std_far < lux_std_near * 0.25 && r_std_far > r_std_near * 1.5,
        "Moving LED further away should reduce lux & raise LDR resistance (far={lux_std_far}/{r_std_far}, near={lux_std_near}/{r_std_near})"
    );

    // D. Beam aiming: rotate LED 180 deg (pointing West away from LDR)
    let (r_away, lux_away, _, _) =
        eval_ldr(Some((GridPos::new(2, 0), Rotation::Deg180, 2, 150.0)), None);
    assert!(
        lux_away < lux_near * 0.1 && r_away > r_near * 2.0,
        "Aiming narrow LED away from LDR must slash incident lux (away={lux_away}, near={lux_near})"
    );

    // E. Variant differential: 3mm Std (80 mcd, var 0) vs 1W Power (45000 mcd, var 4)
    let (_, lux_3mm, _, _) =
        eval_ldr(Some((GridPos::new(2, 0), Rotation::Deg0, 0, 300.0)), None);
    let (_, lux_1w, _, _) =
        eval_ldr(Some((GridPos::new(2, 0), Rotation::Deg0, 4, 8.0)), None);
    assert!(
        lux_1w > lux_near && lux_near > lux_3mm,
        "Higher luminous mcd variants must yield higher incident lux (3mm={lux_3mm}, UHB={lux_near}, 1W={lux_1w})"
    );

    // F. Line-of-sight occlusion: tall transformer placed directly between 250mcd LED (2,0) and LDR (10,0)
    let (r_occ, lux_occ, vis_occ, occ_cnt) = eval_ldr(
        Some((GridPos::new(2, 0), Rotation::Deg0, 1, 150.0)),
        Some(GridPos::new(5, -1)),
    );
    assert_eq!(vis_occ, 0);
    assert_eq!(occ_cnt, 1);
    assert!(
        lux_occ < lux_std_near * 0.05 && r_occ > r_std_near * 3.0,
        "Opaque enclosure blocking line of sight must attenuate beam & raise LDR resistance (occ={lux_occ}/{r_occ}, near={lux_std_near}/{r_std_near})"
    );
}

#[test]
fn motion_optical_vs_motion_pir_differential_physics_and_power() {
    let catalog = ComponentCatalog::new();

    let mut topo = TopologyStore::new();
    let psu = topo.ensure_bench_supply(&catalog);
    topo.set_component_param(psu, "enabled", 1.0);
    topo.set_component_param(psu, "voltage", 5.0);
    topo.set_component_param(psu, "i_limit", 5.0);

    // Optical IR sensor at (0, 0) Deg0 -> narrow 40-deg cone faces East (+X)
    let opt = topo
        .add_component("motion_optical", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(opt, "range_grid", 16.0);
    let r_opt = topo
        .add_component("resistor", GridPos::new(0, 5), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_opt, "resistance", 10_000.0);
    wire_pins(&mut topo, psu, 2, opt, 1); // VCC
    wire_pins(&mut topo, psu, 1, opt, 2); // GND
    wire_pins(&mut topo, opt, 3, r_opt, 1); // OUT -> load -> GND
    wire_pins(&mut topo, r_opt, 2, psu, 1);

    // PIR thermal sensor at (8, 6) Deg0 -> wide 110-deg Fresnel cone faces North (-Y)
    let pir = topo
        .add_component("motion_pir", GridPos::new(8, 6), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(pir, "range_grid", 18.0);
    topo.set_component_param(pir, "hold_time", 0.5);
    let r_pir = topo
        .add_component("resistor", GridPos::new(8, 10), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(r_pir, "resistance", 10_000.0);
    wire_pins(&mut topo, psu, 2, pir, 1); // VCC
    wire_pins(&mut topo, psu, 1, pir, 3); // GND
    wire_pins(&mut topo, pir, 2, r_pir, 1); // OUT -> load -> GND
    wire_pins(&mut topo, r_pir, 2, psu, 1);

    // DC motor target at (8, 0) — directly in front of BOTH sensors!
    let motor = topo
        .add_component("dc_motor", GridPos::new(8, 0), Rotation::Deg0, &catalog)
        .unwrap();
    wire_pins(&mut topo, psu, 2, motor, 1);
    wire_pins(&mut topo, psu, 1, motor, 2);

    let nl = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let mut engine = TransientEngine::new();

    // 1. Room-temperature spinning motor: triggers Optical IR ONLY, PIR stays IDLE!
    let mut opt_hi = false;
    let mut opt_v = 0.0;
    let mut pir_hi = true;
    let mut pir_v = 0.0;
    for _ in 0..5 {
        let sol = engine
            .step(0.02, &topo, &nl, &catalog, &mut ws, None)
            .unwrap();
        opt_hi = sol.component_readings[&opt].logic_high;
        opt_v = sol.component_readings[&r_opt].voltage_drop.abs();
        pir_hi = sol.component_readings[&pir].logic_high;
        pir_v = sol.component_readings[&r_pir].voltage_drop.abs();
    }
    assert!(
        opt_hi && opt_v > 4.5,
        "Spinning motor in optical beam must trigger motion_optical (hi={opt_hi}, v={opt_v})"
    );
    assert!(
        !pir_hi && pir_v < 0.2,
        "Room-temp spinning motor must NOT trigger PIR thermal sensor (hi={pir_hi}, v={pir_v})"
    );

    // 2. Place opaque blocker between Optical sensor (0,0) and motor (8,0) -> Optical drops IDLE
    let blocker = topo
        .add_component("transformer", GridPos::new(4, -1), Rotation::Deg0, &catalog)
        .unwrap();
    let nl_blk = compile_netlist(&topo, &catalog);
    let sol_blk = engine
        .step(0.02, &topo, &nl_blk, &catalog, &mut ws, None)
        .unwrap();
    assert!(
        !sol_blk.component_readings[&opt].logic_high,
        "Opaque enclosure blocking beam must stop motion_optical detection"
    );
    topo.remove_component(blocker);

    // 3. Heat a target inside PIR's wide Fresnel cone (offset 45 deg at (12, 1), rising temp >= +10C)
    //    and confirm PIR triggers (~3.3V) & latches for hold_time while optical sensor stays unaffected.
    let warm_target = topo
        .add_component("resistor", GridPos::new(12, 1), Rotation::Deg0, &catalog)
        .unwrap();
    if let Some(c) = topo.component_mut(warm_target) {
        c.temp_c = 42.0; // rising delta vs previous ambient 25C
    }
    // Disconnect motor so optical has no spinning object
    topo.remove_component(motor);
    let nl_warm = compile_netlist(&topo, &catalog);
    let sol_pir = engine
        .step(0.02, &topo, &nl_warm, &catalog, &mut ws, None)
        .unwrap();
    let pir_out_hi = sol_pir.component_readings[&pir].logic_high;
    let pir_out_v = sol_pir.component_readings[&r_pir].voltage_drop.abs();
    let opt_idle_on_heat = !sol_pir.component_readings[&opt].logic_high;
    assert!(
        pir_out_hi && (2.7..=3.4).contains(&pir_out_v),
        "Warm changing IR body in 110-deg Fresnel cone must trigger HC-SR501 PIR (~3.3V via 1k/10k divider), got hi={pir_out_hi}, v={pir_out_v}"
    );
    assert!(
        opt_idle_on_heat,
        "Optical IR sensor must ignore stationary warm resistor heat"
    );

    // Hold timer keeps PIR OUT HIGH on next small dt even with stationary temp_c (delta=0),
    // then expires after > hold_time (0.5 s).
    let sol_hold = engine
        .step(0.1, &topo, &nl_warm, &catalog, &mut ws, None)
        .unwrap();
    assert!(
        sol_hold.component_readings[&pir].logic_high,
        "PIR hold timer should keep OUT HIGH during hold_time"
    );
    let sol_expired = engine
        .step(0.6, &topo, &nl_warm, &catalog, &mut ws, None)
        .unwrap();
    assert!(
        !sol_expired.component_readings[&pir].logic_high,
        "Stationary heat after hold_time expiration must return PIR OUT LOW"
    );

    // 4. Unpowered sensors stay OFF even if manual triggers are enabled
    topo.set_component_param(psu, "enabled", 0.0);
    topo.set_component_param(opt, "motion_test", 1.0);
    topo.set_component_param(pir, "warm_motion", 1.0);
    let sol_off = engine
        .step(0.02, &topo, &nl_warm, &catalog, &mut ws, None)
        .unwrap();
    assert!(
        !sol_off.component_readings[&opt].logic_high
            && sol_off.component_readings[&r_opt].voltage_drop.abs() < 0.05,
        "Unpowered Optical motion sensor must stay OFF"
    );
    assert!(
        !sol_off.component_readings[&pir].logic_high
            && sol_off.component_readings[&r_pir].voltage_drop.abs() < 0.05,
        "Unpowered PIR motion sensor must stay OFF"
    );
}
