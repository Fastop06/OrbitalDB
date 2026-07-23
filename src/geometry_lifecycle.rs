use crate::error::{OrbitalError, Result};
use crate::fixed_math::constants::{
    CORE_SPACE_EXTENT, DEFAULT_DATA_RADIUS, DEFAULT_MIRROR_COUNT, DEFAULT_MIRROR_RADIUS,
    MIRROR_MIN_GAP,
};
use crate::fixed_math::{Coord, Vec3};
use crate::geometry::{MasterGeometry, SphereData, SphereMirror};
use rand::Rng;
use rand_chacha::ChaCha20Rng;
use rand_chacha::rand_core::SeedableRng;

/// Initialize mirror core with CSPRNG (§12.1).
pub fn generate_mirror_core(count: usize, seed: u64) -> Result<Vec<SphereMirror>> {
    let mut rng = ChaCha20Rng::seed_from_u64(seed);
    let mut mirrors = Vec::with_capacity(count);
    let radius = DEFAULT_MIRROR_RADIUS;
    let max_attempts = count * 200;
    let mut attempts = 0usize;

    while mirrors.len() < count && attempts < max_attempts {
        attempts += 1;
        let center = random_point_in_core(&mut rng);
        if mirrors
            .iter()
            .all(|m: &SphereMirror| !spheres_overlap(center, radius, m.center, m.radius))
        {
            mirrors.push(SphereMirror::new(center, radius));
        }
    }

    if mirrors.len() < count {
        return Err(OrbitalError::Config(format!(
            "could only place {} of {} mirrors",
            mirrors.len(),
            count
        )));
    }

    Ok(mirrors)
}

fn random_point_in_core(rng: &mut ChaCha20Rng) -> Vec3 {
    let extent = CORE_SPACE_EXTENT.to_bits();
    let x = Coord::from_bits(rng.gen_range(-extent..=extent));
    let y = Coord::from_bits(rng.gen_range(-extent..=extent));
    let z = Coord::from_bits(rng.gen_range(-extent..=extent));
    Vec3::new(x, y, z)
}

fn spheres_overlap(c1: Vec3, r1: Coord, c2: Vec3, r2: Coord) -> bool {
    let min_dist = r1 + r2 + MIRROR_MIN_GAP;
    c1.distance_squared(c2) < min_dist * min_dist
}

pub fn init_space(
    storage: &crate::storage::StorageEngine,
    mirror_count: usize,
    geometry_seed: u64,
) -> Result<MasterGeometry> {
    if storage.load_geometry()?.is_some() {
        return Err(OrbitalError::AlreadyInitialized);
    }

    let count = if mirror_count == 0 {
        DEFAULT_MIRROR_COUNT
    } else {
        mirror_count
    };

    let mirrors = generate_mirror_core(count, geometry_seed)?;
    let geometry = MasterGeometry::new(mirrors, geometry_seed);
    storage.save_geometry(&geometry)?;
    Ok(geometry)
}

/// Create a new logical column zone (§12.2).
pub fn create_zone(
    storage: &crate::storage::StorageEngine,
    name: &str,
    radius: Coord,
    center: Vec3,
) -> Result<SphereData> {
    let mut geometry = storage
        .load_geometry()?
        .ok_or(OrbitalError::NotInitialized)?;

    if geometry.zone_by_name(name).is_some() {
        return Err(OrbitalError::ZoneExists(name.to_string()));
    }

    for mirror in &geometry.mirrors {
        if spheres_overlap(center, radius, mirror.center, mirror.radius) {
            return Err(OrbitalError::Config(
                "zone overlaps with mirror core".into(),
            ));
        }
    }

    let zone = SphereData::new(name, center, radius);
    geometry.zones.push(zone.clone());
    storage.save_geometry(&geometry)?;
    Ok(zone)
}

/// Suggest default placement for a new zone around the core.
pub fn suggest_zone_center(index: usize) -> Vec3 {
    let dist = DEFAULT_DATA_RADIUS * Coord::from_num(3);
    let offset = Coord::from_num((index as i64 + 1) * 200);
    Vec3::new(
        dist + offset,
        Coord::from_num(index as i64 * 150),
        Coord::from_num(index as i64 * 100),
    )
}

pub fn default_zone_radius() -> Coord {
    DEFAULT_DATA_RADIUS
}

/// Suggest a non-overlapping position for a satellite sphere (§13.3).
pub fn suggest_satellite_center(parent: &SphereData, index: usize) -> Vec3 {
    let spacing = parent.radius * Coord::from_num(2) + Coord::from_num(100);
    let dir = match index % 6 {
        0 => Vec3::new(spacing, Coord::ZERO, Coord::ZERO),
        1 => Vec3::new(Coord::ZERO, spacing, Coord::ZERO),
        2 => Vec3::new(Coord::ZERO, Coord::ZERO, spacing),
        3 => Vec3::new(-spacing, Coord::ZERO, Coord::ZERO),
        4 => Vec3::new(Coord::ZERO, -spacing, Coord::ZERO),
        _ => Vec3::new(Coord::ZERO, Coord::ZERO, -spacing),
    };
    parent.center.add(dir)
}
