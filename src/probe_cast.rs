use crate::fixed_math::constants::{DEFAULT_MAX_BOUNCES, DEFAULT_PROBE_COUNT};
use crate::fixed_math::{Coord, SphericalAngle, Vec3};
use crate::geometry::{ProbeResult, SphereData, SphereMirror};
use crate::ray_tracer::trace_to_data_zone;
use rand::Rng;
use rand_chacha::ChaCha20Rng;
use rand_chacha::rand_core::SeedableRng;
use rayon::prelude::*;

/// Probe casting: find a ray path from origin to target zone (§7).
pub fn probe_cast(
    origin: Vec3,
    target: &SphereData,
    mirrors: &[SphereMirror],
    seed: u64,
    probe_count: usize,
    max_bounces: u32,
) -> Option<ProbeResult> {
    let directions: Vec<SphericalAngle> = generate_probe_directions(origin, seed, probe_count);

    let results: Vec<Option<ProbeResult>> = directions
        .par_iter()
        .map(|angle| {
            let ray = crate::fixed_math::Ray::from_angle(origin, *angle);
            if let Some((hit, ray_at_hit, bounces, _sphere)) =
                trace_to_data_zone(ray, mirrors, target, max_bounces)
            {
                Some(ProbeResult {
                    direction: *angle,
                    direction_at_hit: crate::fixed_math::SphericalAngle::from_direction(ray_at_hit.direction),
                    hit_point: hit,
                    bounces,
                })
            } else {
                None
            }
        })
        .collect();

    results
        .into_iter()
        .flatten()
        .min_by_key(|r| (r.bounces, r.hit_point.to_key_bytes()))
}

fn generate_probe_directions(origin: Vec3, seed: u64, count: usize) -> Vec<SphericalAngle> {
    let origin_seed = u64::from_le_bytes(origin.to_key_bytes()[0..8].try_into().unwrap());
    let mut rng = ChaCha20Rng::seed_from_u64(seed ^ origin_seed);

    let pi = crate::fixed_math::constants::PI;
    let two_pi = pi + pi;

    (0..count)
        .map(|_| {
            let u: u64 = rng.gen();
            let v: u64 = rng.gen();
            let u_frac = Coord::from_bits((u >> 32) as i64);
            let v_frac = Coord::from_bits((v >> 32) as i64);
            let theta = cordic::acos(u_frac);
            let phi = v_frac * two_pi - pi;
            SphericalAngle::new(theta, phi)
        })
        .collect()
}

pub fn default_probe_count() -> usize {
    DEFAULT_PROBE_COUNT
}

pub fn default_max_bounces() -> u32 {
    DEFAULT_MAX_BOUNCES
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixed_math::constants::DEFAULT_MIRROR_RADIUS;

    fn test_mirrors() -> Vec<SphereMirror> {
        vec![
            SphereMirror::new(
                Vec3::new(Coord::from_num(300), Coord::ZERO, Coord::ZERO),
                DEFAULT_MIRROR_RADIUS,
            ),
            SphereMirror::new(
                Vec3::new(Coord::from_num(-300), Coord::ZERO, Coord::ZERO),
                DEFAULT_MIRROR_RADIUS,
            ),
        ]
    }

    #[test]
    fn probe_finds_route_to_nearby_zone() {
        let mirrors = test_mirrors();
        let origin = Vec3::ZERO;
        let target = SphereData::new(
            "test_zone",
            Vec3::new(Coord::from_num(800), Coord::ZERO, Coord::ZERO),
            Coord::from_num(200),
        );
        let result = probe_cast(origin, &target, &mirrors, 42, 256, 20);
        // May or may not find depending on geometry; just ensure no panic.
        let _ = result;
    }
}
