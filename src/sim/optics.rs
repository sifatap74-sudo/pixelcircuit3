use std::collections::HashMap;

use crate::core::catalog::ComponentCatalog;
use crate::core::coord::Rotation;
use crate::core::electrical::{ElectricalModelKind, TransducerKind};
use crate::core::topology::{ComponentId, ComponentInstance, TopologyStore};
use crate::core::variants::{resolve_component_footprint, resolve_variant};

/// 1 breadboard grid pitch = 2.54 mm = 0.00254 m
pub const GRID_PITCH_METERS: f64 = 0.00254;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LdrOpticalReading {
    /// Total illuminance arriving at the LDR surface from energized workspace LEDs (lux)
    pub incident_lux: f64,
    /// Equivalent normalized optical illumination contribution (0..100%)
    pub optical_pct: f64,
    /// Number of energized LEDs that have clear unoccluded line-of-sight
    pub visible_led_count: usize,
    /// Number of energized LEDs blocked by opaque component bodies
    pub occluded_led_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct OpticalFieldResult {
    pub ldr_readings: HashMap<ComponentId, LdrOpticalReading>,
    pub ldr_optical_pct: HashMap<ComponentId, f64>,
    pub motion_detected: HashMap<ComponentId, bool>,
}

/// Returns the normalized 2D world emission/sensing forward unit vector (dx, dy)
/// for directional optical and motion-sensing components.
pub fn component_forward_dir(def_id: &str, rotation: Rotation) -> (f64, f64) {
    // Base facing direction in Deg0:
    // - LEDs and Optical IR module point East (+1, 0)
    // - PIR Fresnel module with 3 pins on South edge looks forward North (0, -1)
    let (bx, by) = if def_id == "motion_pir" {
        (0.0, -1.0)
    } else {
        (1.0, 0.0)
    };
    match rotation {
        Rotation::Deg0 => (bx, by),
        Rotation::Deg90 => (-by, bx),
        Rotation::Deg180 => (-bx, -by),
        Rotation::Deg270 => (by, -bx),
    }
}

/// Returns the continuous grid-space center (cx, cy) of a placed component.
pub fn component_world_center(
    comp: &ComponentInstance,
    catalog: &ComponentCatalog,
) -> (f64, f64) {
    let Some(def) = catalog.by_id(comp.def_id) else {
        return (comp.origin.x as f64, comp.origin.y as f64);
    };
    let resolved = resolve_component_footprint(
        comp.def_id,
        def.footprint,
        comp.variant_index,
        comp.size_scale,
    );
    let (cx, cy) = resolved
        .world_body_bounds_f(comp.origin, comp.rotation)
        .center();
    (cx as f64, cy as f64)
}

fn is_opaque_obstacle(def_id: &str, body_height_px: u16) -> bool {
    body_height_px >= 18
        || matches!(
            def_id,
            "arduino_uno_r3"
                | "bench_power_supply"
                | "battery_9v"
                | "transformer"
                | "dc_motor"
                | "voltmeter"
                | "ammeter"
                | "multimeter"
                | "bridge_rectifier"
                | "breadboard"
        )
}

fn segment_intersects_aabb(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
) -> bool {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let mut t_min = 0.02_f64;
    let mut t_max = 0.98_f64;

    for (p0, d, bmin, bmax) in [(x0, dx, min_x, max_x), (y0, dy, min_y, max_y)] {
        if d.abs() < 1e-9 {
            if p0 < bmin || p0 > bmax {
                return false;
            }
        } else {
            let inv_d = 1.0 / d;
            let mut t1 = (bmin - p0) * inv_d;
            let mut t2 = (bmax - p0) * inv_d;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            t_min = t_min.max(t1);
            t_max = t_max.min(t2);
            if t_min > t_max {
                return false;
            }
        }
    }
    t_min <= t_max
}

fn has_line_of_sight(
    topology: &TopologyStore,
    catalog: &ComponentCatalog,
    ignore_a: ComponentId,
    ignore_b: ComponentId,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
) -> bool {
    for obs in topology.components() {
        if obs.id == ignore_a || obs.id == ignore_b || obs.damaged {
            continue;
        }
        let Some(def) = catalog.by_id(obs.def_id) else {
            continue;
        };
        let resolved = resolve_component_footprint(
            obs.def_id,
            def.footprint,
            obs.variant_index,
            obs.size_scale,
        );
        if !is_opaque_obstacle(obs.def_id, resolved.body_height_px) {
            continue;
        }
        let b = resolved.world_body_bounds_f(obs.origin, obs.rotation);
        let min_x = b.min_x as f64;
        let max_x = b.max_x as f64;
        let min_y = b.min_y as f64;
        let max_y = b.max_y as f64;
        if segment_intersects_aabb(x0, y0, x1, y1, min_x, min_y, max_x, max_y) {
            return false;
        }
    }
    true
}

/// Computes photometric illuminance arriving at all Photoresistors (LDRs) from energized LEDs,
/// using each LED's active variant luminous intensity (`luminous_mcd`), `viewing_angle_deg`,
/// inverse-square distance (`1 grid = 2.54 mm`), and 2D line-of-sight occlusion.
pub fn compute_optical_field(
    topology: &TopologyStore,
    catalog: &ComponentCatalog,
    led_currents: &HashMap<ComponentId, f64>,
) -> OpticalFieldResult {
    let mut result = OpticalFieldResult::default();

    // Gather energized LED emitters
    struct Emitter {
        id: ComponentId,
        cx: f64,
        cy: f64,
        dir_x: f64,
        dir_y: f64,
        peak_cd: f64,
        beam_exp: f64,
    }

    let mut emitters = Vec::new();
    for comp in topology.components() {
        if comp.damaged {
            continue;
        }
        let Some(def) = catalog.by_id(comp.def_id) else {
            continue;
        };
        if !matches!(def.electrical.model, ElectricalModelKind::Led(_)) {
            continue;
        }
        let i_f = led_currents.get(&comp.id).copied().unwrap_or(0.0);
        if i_f <= 1e-4 {
            continue;
        }
        let i_nom = comp.param("i_nom").unwrap_or(0.02).max(1e-4);
        let drive_ratio = (i_f / i_nom).clamp(0.0, 2.0);
        let variant = resolve_variant(comp.def_id, comp.variant_index, comp.size_scale);
        let mcd = variant.and_then(|v| v.luminous_mcd).unwrap_or(250.0);
        let full_angle_deg = variant
            .and_then(|v| v.viewing_angle_deg)
            .unwrap_or(60.0)
            .clamp(8.0, 170.0) as f64;
        let half_rad = (0.5 * full_angle_deg).to_radians().min(1.50);
        let cos_half = half_rad.cos().clamp(0.05, 0.999);
        let beam_exp = (-std::f64::consts::LN_2 / cos_half.ln()).clamp(0.5, 48.0);

        let (cx, cy) = component_world_center(comp, catalog);
        let (dir_x, dir_y) = component_forward_dir(comp.def_id, comp.rotation);
        emitters.push(Emitter {
            id: comp.id,
            cx,
            cy,
            dir_x,
            dir_y,
            peak_cd: (mcd / 1000.0) * drive_ratio,
            beam_exp,
        });
    }

    // Evaluate irradiance at every LDR
    for comp in topology.components() {
        if comp.damaged {
            continue;
        }
        let Some(def) = catalog.by_id(comp.def_id) else {
            continue;
        };
        if !matches!(
            def.electrical.model,
            ElectricalModelKind::SensorActuator(TransducerKind::Photoresistor)
        ) {
            continue;
        }
        let (rx, ry) = component_world_center(comp, catalog);
        let mut total_lux = 0.0;
        let mut visible_count = 0usize;
        let mut occluded_count = 0usize;

        for em in &emitters {
            let vx = rx - em.cx;
            let vy = ry - em.cy;
            let dist_grid = (vx * vx + vy * vy).sqrt().max(0.75);
            let dist_m = dist_grid * GRID_PITCH_METERS;
            let ux = vx / dist_grid;
            let uy = vy / dist_grid;
            let cos_theta = ux * em.dir_x + uy * em.dir_y;

            let angular_gain = if cos_theta > 0.0 {
                0.04 + 0.96 * cos_theta.powf(em.beam_exp)
            } else {
                0.015
            };

            let unoccluded =
                has_line_of_sight(topology, catalog, em.id, comp.id, em.cx, em.cy, rx, ry);
            if unoccluded {
                visible_count += 1;
                total_lux += (em.peak_cd * angular_gain) / (dist_m * dist_m);
            } else {
                occluded_count += 1;
                // Opaque obstruction attenuates direct ray by 98% (stray room bounce only)
                total_lux += 0.02 * (em.peak_cd * angular_gain) / (dist_m * dist_m);
            }
        }

        // Logarithmic CdS cell perceptual response curve: ~30% @ 10 lx, ~78% @ 100 lx, 100% @ >= 400 lx
        let optical_pct = if total_lux > 0.01 {
            (22.0 * (1.0 + total_lux / 3.0).ln()).clamp(0.0, 100.0)
        } else {
            0.0
        };
        result.ldr_readings.insert(
            comp.id,
            LdrOpticalReading {
                incident_lux: total_lux,
                optical_pct,
                visible_led_count: visible_count,
                occluded_led_count: occluded_count,
            },
        );
        result.ldr_optical_pct.insert(comp.id, optical_pct);
    }

    result
}

/// Evaluates whether Optical Motion (`motion_optical`) and PIR Motion (`motion_pir`) sensors
/// detect an active stimulus inside their physical sensing field.
///
/// - `motion_optical` (FC-51 IR Reflective): responds to moving mechanical objects
///   (e.g., rotating DC motors >= 30 RPM) in its narrow 40-deg IR beam cone, independent of heat.
/// - `motion_pir` (HC-SR501 Pyroelectric IR): responds strictly to dynamic thermal infrared
///   contrast (components significantly warmer than ambient whose temperature or rotor motion
///   creates changing IR flux) inside its wide 110-deg Fresnel cone, ignoring unheated motion.
pub fn evaluate_motion_sensors(
    topology: &TopologyStore,
    catalog: &ComponentCatalog,
    motor_rpms: &HashMap<ComponentId, f64>,
    prev_temps: &HashMap<ComponentId, f64>,
    dt_sec: f64,
    pir_hold_remaining: &mut HashMap<ComponentId, f64>,
) -> HashMap<ComponentId, bool> {
    let mut detected = HashMap::new();
    let ambient = topology.ambient_temp_c();

    for sensor in topology.components() {
        if sensor.damaged {
            pir_hold_remaining.remove(&sensor.id);
            detected.insert(sensor.id, false);
            continue;
        }
        let Some(s_def) = catalog.by_id(sensor.def_id) else {
            continue;
        };
        match s_def.electrical.model {
            ElectricalModelKind::SensorActuator(TransducerKind::OpticalMotion) => {
                let range_grid = sensor.param("range_grid").unwrap_or(14.0).clamp(3.0, 40.0);
                let manual_trigger = sensor.param("motion_test").unwrap_or(0.0) >= 0.5;
                let (sx, sy) = component_world_center(sensor, catalog);
                let (fx, fy) = component_forward_dir(sensor.def_id, sensor.rotation);
                let half_cos = 20.0_f64.to_radians().cos(); // 40-deg narrow IR cone

                let mut hit = manual_trigger;
                if !hit {
                    for target in topology.components() {
                        if target.id == sensor.id || target.damaged {
                            continue;
                        }
                        let Some(t_def) = catalog.by_id(target.def_id) else {
                            continue;
                        };
                        if !matches!(t_def.electrical.model, ElectricalModelKind::DcMotor) {
                            continue;
                        }
                        let rpm = motor_rpms.get(&target.id).copied().unwrap_or(0.0).abs();
                        if rpm < 30.0 {
                            continue;
                        }
                        let (tx, ty) = component_world_center(target, catalog);
                        let dx = tx - sx;
                        let dy = ty - sy;
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist > range_grid || dist < 1e-4 {
                            continue;
                        }
                        let cos_a = (dx * fx + dy * fy) / dist;
                        if cos_a < half_cos {
                            continue;
                        }
                        if has_line_of_sight(topology, catalog, sensor.id, target.id, sx, sy, tx, ty)
                        {
                            hit = true;
                            break;
                        }
                    }
                }
                detected.insert(sensor.id, hit);
            }
            ElectricalModelKind::SensorActuator(TransducerKind::PirMotion) => {
                let range_grid = sensor.param("range_grid").unwrap_or(20.0).clamp(4.0, 60.0);
                let hold_sec = sensor.param("hold_time").unwrap_or(1.5).clamp(0.1, 30.0);
                let manual_warm = sensor.param("warm_motion").unwrap_or(0.0) >= 0.5;
                let (sx, sy) = component_world_center(sensor, catalog);
                let (fx, fy) = component_forward_dir(sensor.def_id, sensor.rotation);
                let half_cos = 55.0_f64.to_radians().cos(); // 110-deg wide HC-SR501 Fresnel lobe

                let mut instant_warm_motion = manual_warm;
                if !instant_warm_motion {
                    for target in topology.components() {
                        if target.id == sensor.id || target.damaged {
                            continue;
                        }
                        let Some(t_def) = catalog.by_id(target.def_id) else {
                            continue;
                        };
                        let temp_above_amb = target.temp_c - ambient;
                        if temp_above_amb < 5.0 {
                            continue;
                        }
                        let prev_t = prev_temps.get(&target.id).copied().unwrap_or(ambient);
                        let thermal_delta = (target.temp_c - prev_t).abs() >= 0.05;
                        let is_warm_moving_motor =
                            matches!(t_def.electrical.model, ElectricalModelKind::DcMotor)
                                && motor_rpms.get(&target.id).copied().unwrap_or(0.0).abs() >= 30.0;
                        if !thermal_delta && !is_warm_moving_motor {
                            continue;
                        }

                        let (tx, ty) = component_world_center(target, catalog);
                        let dx = tx - sx;
                        let dy = ty - sy;
                        let dist = (dx * dx + dy * dy).sqrt();
                        if dist > range_grid || dist < 1e-4 {
                            continue;
                        }
                        let cos_a = (dx * fx + dy * fy) / dist;
                        if cos_a < half_cos {
                            continue;
                        }
                        if has_line_of_sight(topology, catalog, sensor.id, target.id, sx, sy, tx, ty)
                        {
                            instant_warm_motion = true;
                            break;
                        }
                    }
                }

                let prev_hold = pir_hold_remaining.get(&sensor.id).copied().unwrap_or(0.0);
                let next_hold = if instant_warm_motion {
                    hold_sec
                } else {
                    (prev_hold - dt_sec.max(0.0)).max(0.0)
                };
                pir_hold_remaining.insert(sensor.id, next_hold);
                detected.insert(sensor.id, instant_warm_motion || next_hold > 0.0);
            }
            _ => {}
        }
    }

    detected
}
