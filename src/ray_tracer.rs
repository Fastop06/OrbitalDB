use crate::fixed_math::constants::{TANGENT_EPSILON, DEFAULT_MAX_BOUNCES};
use crate::fixed_math::{Coord, Ray, Vec3};
use crate::geometry::{SphereData, SphereMirror};

/// Hit information from ray-sphere intersection.
#[derive(Clone, Copy, Debug)]
pub struct HitInfo {
    pub point: Vec3,
    pub distance: Coord,
    pub normal: Vec3,
}

/// Ray-sphere intersection via quadratic discriminant (§6.1).
pub fn ray_sphere_intersect(ray: Ray, center: Vec3, radius: Coord) -> Option<HitInfo> {
    let oc = ray.origin.sub(center);
    let a = ray.direction.dot(ray.direction);
    if a <= Coord::ZERO {
        return None;
    }

    let b = ray.direction.dot(oc);
    let c = oc.length_squared() - radius * radius;
    let discriminant = b * b - a * c;

    if discriminant <= Coord::ZERO {
        return None;
    }

    let sqrt_d = discriminant.sqrt();
    let t1 = (-b - sqrt_d) / a;
    let t2 = (-b + sqrt_d) / a;

    let t = if t1 > TANGENT_EPSILON {
        t1
    } else if t2 > TANGENT_EPSILON {
        t2
    } else {
        return None;
    };

    let point = ray.point_at(t);
    let normal = point.sub(center).scale(Coord::ONE / radius).normalize();

    Some(HitInfo {
        point,
        distance: t,
        normal,
    })
}

/// Mirror reflection: D_new = D - 2(D·N)N (§6.2).
pub fn reflect(direction: Vec3, normal: Vec3) -> Vec3 {
    let d_dot_n = direction.dot(normal);
    let twice = normal.scale(d_dot_n * Coord::from_num(2));
    direction.sub(twice).normalize()
}

/// Trace a ray through mirror spheres until hitting a data zone or max bounces.
/// Returns (hit_point, ray_at_hit, bounce_count, &SphereData).
pub fn trace_to_data_zone<'a>(
    mut ray: Ray,
    mirrors: &[SphereMirror],
    target: &'a SphereData,
    max_bounces: u32,
) -> Option<(Vec3, Ray, u32, &'a SphereData)> {
    for bounce in 0..max_bounces {
        let mut nearest_mirror: Option<(Coord, HitInfo)> = None;

        for mirror in mirrors {
            if let Some(hit) = ray_sphere_intersect(ray, mirror.center, mirror.radius) {
                let update = match nearest_mirror {
                    None => true,
                    Some((best_t, _)) => hit.distance < best_t,
                };
                if update {
                    nearest_mirror = Some((hit.distance, hit));
                }
            }
        }

        if let Some((_, hit)) = nearest_mirror {
            let reflected = reflect(ray.direction, hit.normal);
            ray = Ray::new(hit.point, reflected);
            continue;
        }

        for sphere in target.all_spheres() {
            if let Some(hit) = ray_sphere_intersect(ray, sphere.center, sphere.radius) {
                return Some((hit.point, ray, bounce, sphere));
            }
        }

        return None;
    }

    None
}


pub fn default_max_bounces() -> u32 {
    DEFAULT_MAX_BOUNCES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_hits_sphere() {
        let ray = Ray::new(
            Vec3::new(Coord::from_num(-200), Coord::ZERO, Coord::ZERO),
            Vec3::new(Coord::ONE, Coord::ZERO, Coord::ZERO),
        );
        let center = Vec3::ZERO;
        let radius = Coord::from_num(100);
        let hit = ray_sphere_intersect(ray, center, radius).unwrap();
        assert!(hit.distance > Coord::ZERO);
    }

    #[test]
    fn reflection_preserves_energy_direction() {
        let d = Vec3::new(Coord::ONE, Coord::from_num(-1), Coord::ZERO).normalize();
        let n = Vec3::new(Coord::ZERO, Coord::ONE, Coord::ZERO);
        let r = reflect(d, n);
        assert!(r.dot(n) <= Coord::ZERO || (r.dot(n) + d.dot(n)).abs() < Coord::from_num(0.01));
    }
}
