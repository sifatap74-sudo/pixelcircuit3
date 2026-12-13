use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{GridPos, Rotation};
use pixelcircuit::core::electrical::{format_engineering, parse_engineering, ParamUnit};
use pixelcircuit::core::geometry::PinId;
use pixelcircuit::core::netlist::compile_netlist;
use pixelcircuit::core::persistence::{
    deserialize_topology, load_project_from_file, save_project_to_file, serialize_topology,
};
use pixelcircuit::core::topology::{Endpoint, TerminalRef, TopologyStore};
use pixelcircuit::sim::dc::{measure_equivalent_resistance, solve_dc, ResistanceMeasureResult};
use pixelcircuit::sim::workspace::SolverWorkspace;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn potentiometer_default_params_and_percent_formatting_agree() {
    let catalog = ComponentCatalog::new();
    let def = catalog.by_id("potentiometer").expect("potentiometer exists");
    let wiper_spec = def
        .electrical
        .params
        .iter()
        .find(|p| p.key == "wiper")
        .expect("wiper spec exists");

    assert_eq!(wiper_spec.unit, ParamUnit::Percent);
    assert_eq!(wiper_spec.min_value, 0.0);
    assert_eq!(wiper_spec.max_value, 100.0);
    assert_eq!(wiper_spec.default_value, 50.0);

    let mut topo = TopologyStore::new();
    let pot = topo
        .add_component("potentiometer", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    assert_eq!(topo.component(pot).unwrap().param("wiper"), Some(50.0));
    assert_eq!(topo.component(pot).unwrap().param("resistance"), Some(10_000.0));

    assert_eq!(format_engineering(0.0, ParamUnit::Percent), "0%");
    assert_eq!(format_engineering(25.0, ParamUnit::Percent), "25%");
    assert_eq!(format_engineering(50.0, ParamUnit::Percent), "50%");
    assert_eq!(format_engineering(75.0, ParamUnit::Percent), "75%");
    assert_eq!(format_engineering(100.0, ParamUnit::Percent), "100%");

    assert_eq!(parse_engineering("0%", ParamUnit::Percent), Some(0.0));
    assert_eq!(parse_engineering("25%", ParamUnit::Percent), Some(25.0));
    assert_eq!(parse_engineering("75", ParamUnit::Percent), Some(75.0));
    assert_eq!(parse_engineering("100%", ParamUnit::Percent), Some(100.0));
}

#[test]
fn potentiometer_resistance_and_voltage_division_across_wiper_range() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 10.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    let pot = topo
        .add_component("potentiometer", GridPos::new(6, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(pot, "resistance", 10_000.0);

    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    // Pin 1 = End A (10V), Pin 2 = Wiper (open-circuit divider tap), Pin 3 = End B (0V)
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(pot, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(pot, PinId(3))),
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

    // Separate floating potentiometer for direct ohmmeter resistance division checks
    let pot_ohm = topo
        .add_component("potentiometer", GridPos::new(14, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(pot_ohm, "resistance", 10_000.0);

    // At 0%: wiper is at End A (Pin 1 -> 10V, R_1W ~ 0.1%, R_W3 ~ 99.9%)
    // At 50%: midpoint (5.0V, R_1W = 5k, R_W3 = 5k)
    // At 100%: wiper is at opposite extreme End B (Pin 3 -> 0V, R_1W ~ 99.9%, R_W3 ~ 0.1%)
    let cases = [
        (0.0, 9.99, 10.0, 9_990.0),
        (25.0, 7.50, 2_500.0, 7_500.0),
        (50.0, 5.00, 5_000.0, 5_000.0),
        (75.0, 2.50, 7_500.0, 2_500.0),
        (100.0, 0.01, 9_990.0, 10.0),
    ];

    let mut ws = SolverWorkspace::new();
    for (wiper_pct, expected_vw, expected_r1w, expected_rw3) in cases {
        topo.set_component_param(pot, "wiper", wiper_pct);
        topo.set_component_param(pot_ohm, "wiper", wiper_pct);

        assert_eq!(topo.component(pot).unwrap().param("resistance"), Some(10_000.0));

        let nl = compile_netlist(&topo, &catalog);
        let sol = solve_dc(&topo, &nl, &catalog, &mut ws).expect("DC solve succeeds");
        let wiper_net = nl.net_of(TerminalRef::new(pot, PinId(2))).unwrap();
        let vw = sol.net_voltage(wiper_net);
        assert!(
            approx_eq(vw, expected_vw, 1e-3),
            "wiper {wiper_pct}%: expected V_W={expected_vw:.3}V, got {vw:.4}V"
        );

        let n1 = nl.net_of(TerminalRef::new(pot_ohm, PinId(1))).unwrap();
        let nw = nl.net_of(TerminalRef::new(pot_ohm, PinId(2))).unwrap();
        let n3 = nl.net_of(TerminalRef::new(pot_ohm, PinId(3))).unwrap();

        match measure_equivalent_resistance(&topo, &nl, &catalog, &mut ws, n1, nw, None) {
            ResistanceMeasureResult::Ohms(r1w) => assert!(
                approx_eq(r1w, expected_r1w, 1e-3),
                "wiper {wiper_pct}%: expected R_1W={expected_r1w} ohm, got {r1w} ohm"
            ),
            other => panic!("expected Ohms for R_1W, got {other:?}"),
        }
        match measure_equivalent_resistance(&topo, &nl, &catalog, &mut ws, nw, n3, None) {
            ResistanceMeasureResult::Ohms(rw3) => assert!(
                approx_eq(rw3, expected_rw3, 1e-3),
                "wiper {wiper_pct}%: expected R_W3={expected_rw3} ohm, got {rw3} ohm"
            ),
            other => panic!("expected Ohms for R_W3, got {other:?}"),
        }
    }
}

#[test]
fn potentiometer_non_default_wiper_persists_through_save_and_load() {
    let catalog = ComponentCatalog::new();
    let mut topo = TopologyStore::new();

    let vdc = topo
        .add_component("dc_source", GridPos::new(0, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(vdc, "voltage", 12.0);
    topo.set_component_param(vdc, "r_internal", 0.0);

    let pot = topo
        .add_component("potentiometer", GridPos::new(5, 0), Rotation::Deg0, &catalog)
        .unwrap();
    topo.set_component_param(pot, "resistance", 50_000.0);
    topo.set_component_param(pot, "wiper", 75.0);

    let gnd = topo
        .add_component("ground", GridPos::new(0, 4), Rotation::Deg0, &catalog)
        .unwrap();

    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(vdc, PinId(2))),
        Endpoint::Terminal(TerminalRef::new(pot, PinId(1))),
        vec![],
    )
    .unwrap();
    topo.add_wire(
        Endpoint::Terminal(TerminalRef::new(pot, PinId(3))),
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

    let tmp_path = std::env::temp_dir().join("pixelcircuit_pot_wiper_test.pxc");
    save_project_to_file(&tmp_path, &topo).expect("write pxc");
    let loaded = load_project_from_file(&tmp_path, &catalog).expect("read pxc");
    let _ = std::fs::remove_file(&tmp_path);

    let loaded_pot = loaded.component(pot).unwrap();
    assert_eq!(loaded_pot.param("wiper"), Some(75.0));
    assert_eq!(loaded_pot.param("resistance"), Some(50_000.0));

    let nl = compile_netlist(&loaded, &catalog);
    let mut ws = SolverWorkspace::new();
    let sol = solve_dc(&loaded, &nl, &catalog, &mut ws).unwrap();
    let wiper_net = nl.net_of(TerminalRef::new(pot, PinId(2))).unwrap();
    // 12V across End A -> End B, 75% down from End A => 12 * (1 - 0.75) = 3.0V
    assert!(approx_eq(sol.net_voltage(wiper_net), 3.0, 1e-4));

    // Legacy compatibility: omitted wiper defaults to 50%, and explicit 1.0 remains 1.0% (not rescaled)
    let legacy_json = r#"{
        "version": 1,
        "breadboards": [],
        "components": [
            {"id": 1, "def_id": "potentiometer", "origin": [0, 0], "rotation": 0, "designator": "RV1", "params": {"resistance": 10000}},
            {"id": 2, "def_id": "potentiometer", "origin": [5, 0], "rotation": 0, "designator": "RV2", "params": {"resistance": 10000, "wiper": 1.0}}
        ],
        "junctions": [],
        "wires": []
    }"#;
    let legacy_topo = deserialize_topology(legacy_json, &catalog).expect("legacy loads");
    assert_eq!(legacy_topo.components()[0].param("wiper"), Some(50.0));
    assert_eq!(legacy_topo.components()[1].param("wiper"), Some(1.0));
    let roundtrip = deserialize_topology(&serialize_topology(&legacy_topo), &catalog).unwrap();
    assert_eq!(roundtrip.components()[0].param("wiper"), Some(50.0));
    assert_eq!(roundtrip.components()[1].param("wiper"), Some(1.0));
}
