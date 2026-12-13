use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::electrical::component_ratings_for_variant;
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{deserialize_topology, serialize_topology};
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::core::variants::{
    resolve_variant, variants_for_def, LED_VARIANTS, RESISTOR_VARIANTS, TRANSFORMER_VARIANTS,
};
use pixelcircuit::sim::transient::TransientEngine;
use pixelcircuit::sim::workspace::SolverWorkspace;

#[test]
fn resistor_variants_enforce_real_power_ratings_in_simulation() {
    let catalog = ComponentCatalog::new();

    // 10V across 100 Ohm => P = V^2 / R = 1.0 W dissipation
    // Case A: 1/8 W resistor (variant 0) overheats and fails, while 5 W ceramic (variant 5) survives safely.
    let run_with_variant = |variant_idx: usize| -> (bool, f64, f64) {
        let mut topo = TopologyStore::new();
        let psu = topo.ensure_bench_supply(&catalog);
        topo.set_component_param(psu, "enabled", 1.0);
        topo.set_component_param(psu, "voltage", 10.0);
        topo.set_component_param(psu, "i_limit", 2.0);

        let r = topo
            .add_component("resistor", GridPos::new(0, 0), Rotation::Deg0, &catalog)
            .unwrap();
        assert!(topo.set_component_variant(r, variant_idx, &catalog));
        topo.set_component_param(r, "resistance", 100.0);

        topo.add_wire(
            Endpoint::Terminal(TerminalRef::new(psu, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(r, PinId(1))),
            vec![],
        )
        .unwrap();
        topo.add_wire(
            Endpoint::Terminal(TerminalRef::new(r, PinId(2))),
            Endpoint::Terminal(TerminalRef::new(psu, PinId(1))),
            vec![],
        )
        .unwrap();

        let nl = compile_netlist(&topo, &catalog);
        let mut ws = SolverWorkspace::new();
        let mut engine = TransientEngine::new();
        for _ in 0..80 {
            let _ = engine.step_with_thermal(0.01, 0.25, &mut topo, &nl, &catalog, &mut ws, None);
        }
        let comp = topo.component(r).unwrap();
        (comp.damaged, comp.damage, comp.temp_c)
    };

    assert_eq!(RESISTOR_VARIANTS[0].max_power_watts, Some(0.125));
    assert_eq!(RESISTOR_VARIANTS[5].max_power_watts, Some(5.0));

    let (damaged_small, dmg_small, temp_small) = run_with_variant(0);
    let (damaged_large, dmg_large, temp_large) = run_with_variant(5);

    assert!(
        damaged_small || dmg_small > 0.5,
        "1/8W resistor dissipating 1.0W should stress/fail; dmg={dmg_small} temp={temp_small}"
    );
    assert!(
        !damaged_large && dmg_large < 0.05,
        "5W resistor dissipating 1.0W should remain undamaged; dmg={dmg_large} temp={temp_large}"
    );
}

#[test]
fn led_transformer_motor_variants_sync_datasheet_ratings_and_persist() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    // LED variants: 3mm 80mcd vs 5mm UHB 6000mcd vs 1W High-Power 350mA
    let led = topo
        .add_component("led_red", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    assert!(topo.set_component_variant(led, 2, &catalog));
    let v_uhb = resolve_variant("led_red", topo.component(led).unwrap().variant_index, 1.0).unwrap();
    assert_eq!(v_uhb.code, "LED-5MM-UHB");
    assert_eq!(v_uhb.luminous_mcd, Some(6000.0));
    assert_eq!(v_uhb.viewing_angle_deg, Some(20.0));

    assert!(topo.set_component_variant(led, 4, &catalog));
    let led_comp = topo.component(led).unwrap();
    assert!((led_comp.param("i_nom").unwrap() - 0.35).abs() < 1e-6);
    assert_eq!(LED_VARIANTS[4].luminous_mcd, Some(45000.0));

    // Transformer step-down vs step-up variants
    let xfmr = topo
        .add_component("transformer", GridPos::new(4, 0), Rotation::Deg0, &catalog)
        .unwrap();
    assert_eq!(TRANSFORMER_VARIANTS[0].default_turns_ratio, Some(10.0));
    assert!(topo.set_component_variant(xfmr, 5, &catalog)); // 1:5 step-up
    let xf_comp = topo.component(xfmr).unwrap();
    assert!((xf_comp.param("turns_ratio").unwrap() - 0.2).abs() < 1e-6);
    let xf_ratings = component_ratings_for_variant(
        catalog.by_id("transformer").unwrap().electrical.model,
        "transformer",
        xf_comp.variant_index,
        xf_comp.size_scale,
        &xf_comp.params,
        None,
    )
    .unwrap();
    assert_eq!(xf_ratings.max_power_watts, Some(25.0));

    // DC motor micro vs RS-775 variants
    let motor = topo
        .add_component("dc_motor", GridPos::new(10, 0), Rotation::Deg0, &catalog)
        .unwrap();
    assert!(topo.set_component_variant(motor, 5, &catalog));
    let m_comp = topo.component(motor).unwrap();
    assert!((m_comp.param("v_nominal").unwrap() - 24.0).abs() < 1e-6);
    assert!((m_comp.param("rpm_nominal").unwrap() - 12000.0).abs() < 1e-6);

    // Every non-empty variant table should resolve cleanly
    for def in catalog.all() {
        let variants = variants_for_def(def.id);
        if !variants.is_empty() {
            assert!(
                resolve_variant(def.id, Some(0), 1.0).is_some(),
                "Failed resolving variant 0 for {}",
                def.id
            );
        }
    }

    // Persistence roundtrip preserves exact variant_index values
    let json = serialize_topology(&topo);
    let restored = deserialize_topology(&json, &catalog).unwrap();
    assert_eq!(
        restored.component(led).unwrap().variant_index,
        Some(4)
    );
    assert_eq!(
        restored.component(xfmr).unwrap().variant_index,
        Some(5)
    );
    assert_eq!(
        restored.component(motor).unwrap().variant_index,
        Some(5)
    );
}
