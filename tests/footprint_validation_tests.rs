use std::collections::HashSet;

use pixelcircuit::core::breadboard::BreadboardKind;
use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::electrical::size_scale_bounds;
use pixelcircuit::core::geometry::{PinId, GRID_PITCH_MM};
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{deserialize_topology, serialize_topology};
use pixelcircuit::core::topology::{Endpoint, PlacementIssue, TerminalRef, TopologyStore};
use pixelcircuit::core::variants::{
    fixed_dimensions_mm, resolve_component_footprint, variants_for_def,
};
use pixelcircuit::sim::dc::solve_dc;
use pixelcircuit::sim::workspace::SolverWorkspace;

#[test]
fn all_catalog_and_variant_footprints_have_valid_dimensions_and_unique_pins() {
    let catalog = ComponentCatalog::new();
    let origin = GridPos::new(20, 20);

    for def in catalog.all() {
        let variants = variants_for_def(def.id);
        if variants.is_empty() {
            let dims = fixed_dimensions_mm(def.id);
            assert!(dims.body_length_mm > 0.0, "{} length <= 0", def.id);
            assert!(dims.body_width_mm > 0.0, "{} width <= 0", def.id);
            assert!(dims.body_height_mm > 0.0, "{} height <= 0", def.id);

            let (min_s, max_s) =
                size_scale_bounds(def.electrical.model, def.footprint.pins.len())
                    .unwrap_or((1.0, 1.0));
            let mut s = min_s;
            while s <= max_s + 1e-4 {
                for rot in Rotation::ALL {
                    let rf = resolve_component_footprint(def.id, def.footprint, None, s);
                    let wpins = rf.world_pins(origin, rot);
                    let unique: HashSet<GridPos> = wpins.iter().map(|p| p.pos).collect();
                    assert_eq!(
                        unique.len(),
                        rf.pins.len(),
                        "{} collapsed pins at rot={rot:?}, scale={s}",
                        def.id
                    );
                    assert_eq!(rf.hole_count(), rf.pins.len());
                    assert!(rf.body_height_px > 0);
                    let pin_bounds = rf.world_pin_bounds(origin, rot);
                    let total_bounds = rf.world_total_bounds_f(origin, rot);
                    for p in &wpins {
                        assert!(pin_bounds.contains(p.pos));
                        assert!(total_bounds.contains_f(p.pos.x as f32, p.pos.y as f32));
                    }
                }
                s += 0.25;
            }
        } else {
            for (vi, v) in variants.iter().enumerate() {
                assert!(v.dimensions_mm.body_length_mm > 0.0, "{}::{}", def.id, v.code);
                assert!(v.dimensions_mm.body_width_mm > 0.0, "{}::{}", def.id, v.code);
                assert!(v.dimensions_mm.body_height_mm > 0.0, "{}::{}", def.id, v.code);

                for rot in Rotation::ALL {
                    let rf = resolve_component_footprint(
                        def.id,
                        def.footprint,
                        Some(vi),
                        v.size_scale,
                    );
                    let wpins = rf.world_pins(origin, rot);
                    let unique: HashSet<GridPos> = wpins.iter().map(|p| p.pos).collect();
                    assert_eq!(
                        unique.len(),
                        rf.pins.len(),
                        "{}::{} collapsed pins at rot={rot:?}",
                        def.id,
                        v.code
                    );
                    assert_eq!(rf.hole_count(), rf.pins.len());
                    assert!(rf.body_height_px > 0);
                    let pin_bounds = rf.world_pin_bounds(origin, rot);
                    let total_bounds = rf.world_total_bounds_f(origin, rot);
                    for p in &wpins {
                        assert!(pin_bounds.contains(p.pos));
                        assert!(total_bounds.contains_f(p.pos.x as f32, p.pos.y as f32));
                    }
                }
            }
        }
    }
}

#[test]
fn motor_variants_separate_body_terminals_breadboard_footprint_and_shaft() {
    let catalog = ComponentCatalog::new();
    let motor_def = catalog.by_id("dc_motor").expect("dc_motor exists");

    // 1. Smallest motor (MTR-MICRO) occupies 2 adjacent holes (2.54mm), not 3 holes
    let micro = resolve_component_footprint("dc_motor", motor_def.footprint, Some(0), 0.75);
    assert_eq!(micro.hole_count(), 2);
    assert_eq!(micro.pins[0].local_pos, GridPos::new(0, 0));
    assert_eq!(micro.pins[1].local_pos, GridPos::new(1, 0));
    assert_eq!(micro.size.width, 2);
    assert!((micro.dimensions_mm.body_length_mm - 6.0).abs() < 1e-4);
    assert!((micro.dimensions_mm.pin_pitch_mm - 2.54).abs() < 1e-4);
    let micro_shaft = micro.dimensions_mm.shaft.expect("micro motor has shaft");
    assert!((micro_shaft.diameter_mm - 0.8).abs() < 1e-4);
    assert!((micro_shaft.length_mm - 4.0).abs() < 1e-4);

    // 2. FA-130 (MTR-130) has 5.08mm terminal spacing (span=2) while body spans 20.4x15.4mm (~8.0x6.1 grid)
    let m130 = resolve_component_footprint("dc_motor", motor_def.footprint, Some(1), 1.0);
    assert_eq!(m130.hole_count(), 2);
    assert_eq!(m130.pins[0].local_pos, GridPos::new(0, 0));
    assert_eq!(m130.pins[1].local_pos, GridPos::new(2, 0));
    assert!((m130.dimensions_mm.body_length_mm - 20.4).abs() < 1e-4);
    assert!((m130.dimensions_mm.body_width_mm - 15.4).abs() < 1e-4);
    assert!((m130.dimensions_mm.body_height_mm - 25.0).abs() < 1e-4);
    assert!((m130.local_body_bounds.width() - (20.4 / GRID_PITCH_MM)).abs() < 1e-3);
    assert!(m130.local_body_bounds.width() > 7.5);
    let s130 = m130.dimensions_mm.shaft.expect("130 motor has shaft");
    assert!((s130.diameter_mm - 2.0).abs() < 1e-4);
    assert!((s130.length_mm - 9.5).abs() < 1e-4);

    // 3. RS-775 (MTR-775) has 15.24mm terminal spacing (span=6) & 42x42x66.5mm case
    let m775 = resolve_component_footprint("dc_motor", motor_def.footprint, Some(5), 2.0);
    assert_eq!(m775.hole_count(), 2);
    assert_eq!(m775.pins[1].local_pos, GridPos::new(6, 0));
    assert!((m775.dimensions_mm.body_length_mm - 42.0).abs() < 1e-4);
    assert!((m775.local_body_bounds.width() - (42.0 / GRID_PITCH_MM)).abs() < 1e-3);
    let s775 = m775.dimensions_mm.shaft.expect("775 motor has shaft");
    assert!((s775.diameter_mm - 5.0).abs() < 1e-4);
    assert!((s775.length_mm - 17.0).abs() < 1e-4);

    // 4. MTR-MICRO inserts into two adjacent breadboard holes (E5 & E6) on distinct nets
    let mut topo = TopologyStore::new();
    let bb_id = topo.add_breadboard(BreadboardKind::Board400, GridPos::new(0, 0), Rotation::Deg0);
    let bb = topo.breadboard(bb_id).unwrap().clone();
    let e5 = bb.holes().iter().find(|h| h.label == "E5").unwrap();
    let e6 = bb.holes().iter().find(|h| h.label == "E6").unwrap();
    let e5_world = bb.hole_world_pos(e5.id).unwrap();
    let e6_world = bb.hole_world_pos(e6.id).unwrap();
    assert_eq!(e6_world, e5_world.offset(1, 0));

    topo.validate_component_placement("dc_motor", e5_world, Rotation::Deg0, Some(0), 0.75, None, &catalog)
        .expect("MTR-MICRO fits into adjacent breadboard holes E5 and E6");
    let mtr = topo
        .add_component("dc_motor", e5_world, Rotation::Deg0, &catalog)
        .unwrap();
    assert!(topo.try_set_component_variant(mtr, 0, &catalog).unwrap());

    let nl = compile_netlist(&topo, &catalog);
    assert_eq!(nl.inserted_into[&TerminalRef::new(mtr, PinId(1))].hole, e5.id);
    assert_eq!(nl.inserted_into[&TerminalRef::new(mtr, PinId(2))].hole, e6.id);
    assert_ne!(
        nl.net_of(TerminalRef::new(mtr, PinId(1))),
        nl.net_of(TerminalRef::new(mtr, PinId(2)))
    );
}

#[test]
fn family_footprints_match_datasheets_and_differ_across_variants() {
    let catalog = ComponentCatalog::new();

    // Resistors: R-5W (idx 5) vs R-10W (idx 6) must have distinct physical spans and sizes
    let r_def = catalog.by_id("resistor").unwrap();
    let r5w = resolve_component_footprint("resistor", r_def.footprint, Some(5), 1.75);
    let r10w = resolve_component_footprint("resistor", r_def.footprint, Some(6), 2.0);
    assert_eq!(r5w.pins[1].local_pos.x, 10);
    assert_eq!(r10w.pins[1].local_pos.x, 20);
    assert!(r10w.dimensions_mm.body_length_mm > r5w.dimensions_mm.body_length_mm);

    // Transistors & MOSFETs use inline 3-pin layout; TO-247 widens pitch to 5.08mm (step=2)
    for id in ["bjt_npn", "bjt_pnp", "mosfet_n"] {
        let def = catalog.by_id(id).unwrap();
        let rf = resolve_component_footprint(id, def.footprint, Some(0), 1.0);
        assert_eq!(rf.pins.len(), 3);
        assert_eq!(rf.pins[0].local_pos, GridPos::new(0, 0));
        assert_eq!(rf.pins[1].local_pos, GridPos::new(1, 0));
        assert_eq!(rf.pins[2].local_pos, GridPos::new(2, 0));
    }
    let mos_def = catalog.by_id("mosfet_n").unwrap();
    let to220 = resolve_component_footprint("mosfet_n", mos_def.footprint, Some(0), 1.5);
    let to92 = resolve_component_footprint("mosfet_n", mos_def.footprint, Some(1), 1.0);
    let to247 = resolve_component_footprint("mosfet_n", mos_def.footprint, Some(2), 2.0);
    assert!(to92.dimensions_mm.body_length_mm < to220.dimensions_mm.body_length_mm);
    assert!(to220.dimensions_mm.body_length_mm < to247.dimensions_mm.body_length_mm);
    assert_eq!(to247.pins[2].local_pos, GridPos::new(4, 0));

    // DO-41 diodes share unified 7.62mm (span 3) across standard, Schottky, and Zener
    let d4001 = resolve_component_footprint(
        "diode",
        catalog.by_id("diode").unwrap().footprint,
        Some(1), // DO-41-4001
        1.25,
    );
    let d5819 = resolve_component_footprint(
        "diode_schottky",
        catalog.by_id("diode_schottky").unwrap().footprint,
        Some(2), // DO-41-1N5819
        1.25,
    );
    let dz1w = resolve_component_footprint(
        "zener_diode",
        catalog.by_id("zener_diode").unwrap().footprint,
        Some(1), // DO-41-1W
        1.25,
    );
    assert_eq!(d4001.pins[1].local_pos.x, 3);
    assert_eq!(d5819.pins[1].local_pos.x, 3);
    assert_eq!(dz1w.pins[1].local_pos.x, 3);

    // Motion modules keep fixed 2.54mm 3-pin header while PCB body envelope scales by variant
    let opt_def = catalog.by_id("motion_optical").unwrap();
    let opt0 = resolve_component_footprint("motion_optical", opt_def.footprint, Some(0), 1.0);
    let opt1 = resolve_component_footprint("motion_optical", opt_def.footprint, Some(1), 1.25);
    assert_eq!(opt0.pins, opt1.pins);
    assert!(opt1.local_body_bounds.width() > opt0.local_body_bounds.width());

    let pir_def = catalog.by_id("motion_pir").unwrap();
    let pir0 = resolve_component_footprint("motion_pir", pir_def.footprint, Some(0), 1.0);
    let pir1 = resolve_component_footprint("motion_pir", pir_def.footprint, Some(1), 1.25);
    assert_eq!(pir0.pins, pir1.pins);
    assert!(pir1.local_body_bounds.width() > pir0.local_body_bounds.width());

    // Transformers: EI-35 (5VA) smaller than EI-48 (15VA) and EI-76 (30VA)
    let x_def = catalog.by_id("transformer").unwrap();
    let x5va = resolve_component_footprint("transformer", x_def.footprint, Some(1), 0.75);
    let x15va = resolve_component_footprint("transformer", x_def.footprint, Some(0), 1.0);
    let x30va = resolve_component_footprint("transformer", x_def.footprint, Some(6), 2.0);
    assert!(x5va.size.width < x15va.size.width && x15va.size.width < x30va.size.width);
    assert!(x5va.dimensions_mm.body_length_mm < x15va.dimensions_mm.body_length_mm);
}

#[test]
fn breadboard_validation_snapping_collision_and_3d_elevation_clearance() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();
    let bb_id = topo.add_breadboard(BreadboardKind::Board400, GridPos::new(0, 0), Rotation::Deg0);
    let bb = topo.breadboard(bb_id).unwrap().clone();

    let hole_pos = |label: &str| {
        let h = bb.holes().iter().find(|h| h.label == label).unwrap();
        bb.hole_world_pos(h.id).unwrap()
    };

    let a2 = hole_pos("A2");
    let e5 = hole_pos("E5");
    let f5 = hole_pos("F5");
    // Verify trench sits between E5 and F5 (gap >= 2 rows)
    assert!(f5.y - e5.y >= 2);
    let trench_mid = GridPos::new(e5.x, (e5.y + f5.y) / 2);
    assert!(bb.hole_at_world_pos(trench_mid).is_none());

    // 1. Placing resistor pin in center trench (invalid breadboard hole) is rejected
    let err_trench = topo
        .validate_component_placement(
            "resistor",
            trench_mid,
            Rotation::Deg0,
            Some(1),
            1.0,
            None,
            &catalog,
        )
        .unwrap_err();
    assert!(matches!(err_trench, PlacementIssue::BreadboardInvalidHole { .. }));

    // 2. DIP-8 (ic_555) placed rotated Deg90 at E5 straddles trench (E5..E8 and F5..F8)
    topo.validate_component_placement("ic_555", e5, Rotation::Deg90, None, 1.0, None, &catalog)
        .expect("DIP-8 at E5 Deg90 straddles trench cleanly");

    // Shifting it 1 row up lands pins on trench or shorts strips -> rejected, and snap_placement_origin snaps back to E5
    let shifted = e5.offset(0, -1);
    assert!(topo
        .validate_component_placement("ic_555", shifted, Rotation::Deg90, None, 1.0, None, &catalog)
        .is_err());
    let snapped = topo.snap_placement_origin("ic_555", shifted, Rotation::Deg90, None, 1.0, &catalog);
    assert_eq!(snapped, e5);

    // 3. Inline BJT placed vertically along one 5-hole strip (A2..C2) shorts all 3 pins -> rejected
    let err_strip = topo
        .validate_component_placement("bjt_npn", a2, Rotation::Deg90, Some(0), 1.0, None, &catalog)
        .unwrap_err();
    assert!(matches!(err_strip, PlacementIssue::DipShortedStrip { .. }));

    // Horizontal along row A (A2..A4) puts pins on columns 2, 3, 4 -> valid, and try_rotate_component blocks Deg90
    let bjt = topo
        .add_component("bjt_npn", a2, Rotation::Deg0, &catalog)
        .unwrap();
    let rot_err = topo
        .try_rotate_component(bjt, Rotation::Deg90, &catalog)
        .unwrap_err();
    assert!(matches!(rot_err, PlacementIssue::DipShortedStrip { .. }));
    assert_eq!(topo.component(bjt).unwrap().rotation, Rotation::Deg0);

    // 4. Occupied hole conflict: placing another part on A2 is rejected
    let err_occ = topo
        .validate_component_placement("resistor", a2, Rotation::Deg90, Some(1), 1.0, None, &catalog)
        .unwrap_err();
    assert!(matches!(err_occ, PlacementIssue::HoleOccupied { .. }));

    // 5. Try changing resistor variant into an occupied pin/body fails cleanly
    let c10 = hole_pos("C10");
    let c15 = hole_pos("C15");
    let r_small = topo
        .add_component("resistor", c10, Rotation::Deg0, &catalog)
        .unwrap();
    let _led_blocker = topo
        .add_component("led_red", c15, Rotation::Deg0, &catalog)
        .unwrap();
    // R-10W spans 20 holes (from x=C10 to x=C30), intersecting led_red at C15!
    let var_err = topo
        .try_set_component_variant(r_small, 6, &catalog)
        .unwrap_err();
    assert!(matches!(var_err, PlacementIssue::HoleOccupied { .. } | PlacementIssue::ComponentBodyOverlap { .. }));
    assert_eq!(topo.component(r_small).unwrap().variant_index, Some(1));

    // 6. 3D Body collision & vertical elevation clearance off-breadboard
    // Crossing two flat 1/4W resistors at (40, 20) horizontal and (41, 19) vertical -> pins distinct, bodies collide!
    let _r_flat = topo
        .add_component("resistor", GridPos::new(40, 20), Rotation::Deg0, &catalog)
        .unwrap();
    let err_body = topo
        .validate_component_placement(
            "resistor",
            GridPos::new(41, 19),
            Rotation::Deg90,
            Some(1),
            1.0,
            None,
            &catalog,
        )
        .unwrap_err();
    assert!(matches!(err_body, PlacementIssue::ComponentBodyOverlap { .. }));

    // Crossing an elevated radial LDR-GL12528 (lead_clearance_mm = 3.0mm) over flat R-025W (height 2.3mm) clears in Z!
    topo.validate_component_placement(
        "ldr_sensor",
        GridPos::new(41, 19),
        Rotation::Deg90,
        Some(2), // LDR-GL12528 (span 3: pins at (41,19) and (41,22), body hovers at z=3.0..6.2mm over (41,20))
        1.5,
        None,
        &catalog,
    )
    .expect("elevated LDR leads should clear flat 1/4W resistor underneath");
}

#[test]
fn update3_variants_and_footprints_persist_without_changing_electrical_behavior() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 10.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    // R1 = 1/8W (variant 0, span 1), R2 = 10W (variant 6, span 20) — placed clear of 35x22mm DC source housing!
    let r1 = topo
        .add_component("resistor", GridPos::new(15, 0), Rotation::Deg0, &catalog)
        .unwrap();
    assert!(topo.try_set_component_variant(r1, 0, &catalog).unwrap());
    topo.set_component_param(r1, "resistance", 1000.0);

    let r2 = topo
        .add_component("resistor", GridPos::new(15, 8), Rotation::Deg0, &catalog)
        .unwrap();
    assert!(topo.try_set_component_variant(r2, 6, &catalog).unwrap());
    topo.set_component_param(r2, "resistance", 1000.0);

    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r1, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r1, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(r2, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(r2, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(1))),
        Endpoint::Terminal(TerminalRef::new(gnd, PinId(1))),
        vec![],
    )
    .unwrap();

    let nl = compile_netlist(&topo, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&topo, &nl, &catalog, &mut ws).unwrap();
    // Voltage divider 1k / 1k at 10V => 5mA and 5.0V midpoint regardless of physical resistor package
    assert!((sol.component_readings[&r1].current_amps - 0.005).abs() < 1e-6);
    assert!((sol.component_readings[&r2].voltage_drop - 5.0).abs() < 1e-5);

    // Save/load roundtrip preserves footprints, variants, and DC solution
    let json = serialize_topology(&topo);
    let restored = deserialize_topology(&json, &catalog).unwrap();
    let r1_rf = restored.component_resolved_footprint(r1, &catalog).unwrap();
    let r2_rf = restored.component_resolved_footprint(r2, &catalog).unwrap();
    assert_eq!(r1_rf.pins[1].local_pos.x, 1);
    assert_eq!(r2_rf.pins[1].local_pos.x, 20);

    let nl_res = compile_netlist(&restored, &catalog);
    let sol_res = solve_dc(&restored, &nl_res, &catalog, &mut ws).unwrap();
    assert!((sol_res.component_readings[&r1].current_amps - 0.005).abs() < 1e-6);
}
