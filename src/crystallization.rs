use crate::fixed_math::constants::{CONTAINS_EPSILON, CRYSTALLIZATION_EPSILON, TANGENT_EPSILON};
use crate::fixed_math::{Coord, Ray, Vec3};
use crate::geometry::SphereData;

fn ctx_contains(sphere: &SphereData, point: Vec3) -> bool {
    point.distance_squared(sphere.center) <= sphere.radius * sphere.radius + CONTAINS_EPSILON
}

/// Apply crystallization rules A & B to determine the final write address (§8).
pub fn crystallize_address(
    entry_point: Vec3,
    direction: crate::fixed_math::SphericalAngle,
    target: &SphereData,
    occupied: &[Vec3],
) -> crate::error::Result<Vec3> {
    let sphere = target
        .all_spheres()
        .into_iter()
        .find(|s| ctx_contains(s, entry_point))
        .unwrap_or(target);

    let ray = Ray::from_angle(entry_point, direction);

    let entry_hit = match crate::ray_tracer::ray_sphere_intersect(ray, sphere.center, sphere.radius) {
        Some(h) => h,
        None => {
            // If the ray starts exactly on the boundary, t1 may be zero.
            // Compute the exit point directly as fallback.
            let exit = find_exit_point(ray, sphere.center, sphere.radius, Coord::ZERO);
            crate::ray_tracer::HitInfo {
                point: exit.point,
                distance: exit.distance,
                normal: exit.normal,
            }
        }
    };

    let exit_hit = find_exit_point(ray, sphere.center, sphere.radius, entry_hit.distance);

    let mut nearest_cell: Option<(Coord, Vec3)> = None;
    for cell in occupied {
        if !ctx_contains(sphere, *cell) {
            continue;
        }
        if let Some(t) = ray_cell_distance(ray, *cell) {
            if t > entry_hit.distance + TANGENT_EPSILON {
                let update = match nearest_cell {
                    None => true,
                    Some((best, _)) => t < best,
                };
                if update {
                    nearest_cell = Some((t, *cell));
                }
            }
        }
    }

    if let Some((t, _)) = nearest_cell {
        // Rule B: stop epsilon before existing cell.
        let stop_t = t - CRYSTALLIZATION_EPSILON;
        if stop_t > entry_hit.distance {
            return Ok(ray.point_at(stop_t));
        }
    }

    // Rule A: stop at inner boundary (exit point).
    Ok(exit_hit.point)
}

fn find_exit_point(ray: Ray, center: Vec3, radius: Coord, entry_t: Coord) -> crate::ray_tracer::HitInfo {
    let oc = ray.origin.sub(center);
    let a = ray.direction.dot(ray.direction);
    let b = ray.direction.dot(oc);
    let c = oc.length_squared() - radius * radius;
    let discriminant = b * b - a * c;
    let sqrt_d = discriminant.sqrt();
    let t_exit = (-b + sqrt_d) / a;

    let t = if t_exit > entry_t + TANGENT_EPSILON {
        t_exit
    } else {
        (-b - sqrt_d) / a
    };

    let point = ray.point_at(t);
    let normal = point.sub(center).scale(Coord::ONE / radius).normalize();
    crate::ray_tracer::HitInfo {
        point,
        distance: t,
        normal,
    }
}

/// Distance along ray to closest approach to a cell center within epsilon.
fn ray_cell_distance(ray: Ray, cell: Vec3) -> Option<Coord> {
    let oc = ray.origin.sub(cell);
    let t = -ray.direction.dot(oc);
    if t <= Coord::ZERO {
        return None;
    }
    let closest = ray.point_at(t);
    let dist_sq = closest.distance_squared(cell);
    if dist_sq <= CRYSTALLIZATION_EPSILON * CRYSTALLIZATION_EPSILON {
        Some(t)
    } else {
        None
    }
}

/// Find a free start point inside a zone for the first chain link.
/// Also checks satellite spheres if parent zone is full (§13.3).
pub fn allocate_start_point(
    zone: &SphereData,
    occupied: &[Vec3],
) -> crate::error::Result<Vec3> {
    let mut candidates = vec![
        zone.center,
        zone.center.add(Vec3::new(Coord::from_num(1), Coord::ZERO, Coord::ZERO)),
        zone.center.add(Vec3::new(Coord::ZERO, Coord::from_num(1), Coord::ZERO)),
        zone.center.add(Vec3::new(Coord::ZERO, Coord::ZERO, Coord::from_num(1))),
        zone.center.add(Vec3::new(
            zone.radius / Coord::from_num(4),
            Coord::ZERO,
            Coord::ZERO,
        )),
    ];

    for sat in &zone.satellites {
        candidates.push(sat.center);
        candidates.push(sat.center.add(Vec3::new(Coord::from_num(1), Coord::ZERO, Coord::ZERO)));
        candidates.push(sat.center.add(Vec3::new(Coord::ZERO, Coord::from_num(1), Coord::ZERO)));
    }

    for candidate in candidates {
        if zone.find_sphere_containing(candidate).is_none() {
            continue;
        }
        let too_close = occupied.iter().any(|o| {
            candidate.distance_squared(*o)
                <= CRYSTALLIZATION_EPSILON * CRYSTALLIZATION_EPSILON
        });
        if !too_close {
            return Ok(candidate);
        }
    }

    Err(crate::error::OrbitalError::SpatialOverflow(
        zone.column_id.clone(),
    ))
}

/// Collect all occupied coordinates inside a zone from the global set.
pub fn occupied_in_zone(zone: &SphereData, all_keys: &[Vec3]) -> Vec<Vec3> {
    all_keys
        .iter()
        .copied()
        .filter(|k| zone.find_sphere_containing(*k).is_some())
        .collect()
}
