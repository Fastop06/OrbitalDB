pub mod crypto;
pub mod crystallization;
pub mod error;
pub mod fixed_math;
pub mod geometry;
pub mod geometry_lifecycle;
pub mod license;
pub mod pipeline;
pub mod probe_cast;
pub mod ray_tracer;
pub mod storage;

pub use error::{OrbitalError, Result};
pub use geometry::{DataCell, MasterGeometry, SphereData, SphereMirror};
pub use storage::StorageEngine;

use fixed_math::{Coord, Vec3};
use pgrx::prelude::*;

pgrx::pg_module_magic!();

#[pg_extern]
fn orbital_init(mirror_count: i32, seed: i64) -> bool {
    let storage = StorageEngine::open("").unwrap();
    crate::geometry_lifecycle::init_space(&storage, mirror_count as usize, seed as u64).is_ok()
}

#[pg_extern]
fn orbital_create_zone(
    name: &str,
    radius: f64,
    center_x: f64,
    center_y: f64,
    center_z: f64,
) -> bool {
    let storage = StorageEngine::open("").unwrap();
    let rad = Coord::from_num(radius);
    let center = if center_x == 0.0 && center_y == 0.0 && center_z == 0.0 {
        let idx = storage.load_geometry().ok().flatten().map(|g| g.zones.len()).unwrap_or(0);
        crate::geometry_lifecycle::suggest_zone_center(idx)
    } else {
        Vec3::new(Coord::from_num(center_x), Coord::from_num(center_y), Coord::from_num(center_z))
    };

    crate::geometry_lifecycle::create_zone(&storage, name, rad, center).is_ok()
}

#[pg_extern]
fn orbital_write(
    payload_hex: &str,
    password_hash: &[u8],
    zone_names: &str,
) -> Option<Vec<u8>> {
    let storage = StorageEngine::open("").unwrap();

    // payload_hex: comma-separated hex payloads
    // zone_names: comma-separated zone names
    let pl: Vec<Vec<u8>> = payload_hex.split(',')
        .map(|s| hex::decode(s.trim()).unwrap_or_default())
        .filter(|b| !b.is_empty())
        .collect();
    if pl.is_empty() {
        pgrx::error!("at least one hex-encoded payload is required");
    }

    let zn: Vec<String> = zone_names.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if zn.is_empty() {
        pgrx::error!("at least one zone name is required");
    }

    match crate::pipeline::write_chain(&storage, &pl, password_hash, &zn) {
        Ok(token) => Some(token),
        Err(e) => {
            pgrx::error!("OrbitalDB Write Error: {e}");
        }
    }
}

#[pg_extern]
fn orbital_read(
    token: &[u8],
    password_hash: &[u8],
) -> TableIterator<'static, (name!(payload, Vec<u8>),)> {
    let storage = StorageEngine::open("").unwrap();
    match crate::pipeline::read_chain(&storage, token, password_hash) {
        Ok(payloads) => {
            let results = payloads.into_iter().map(|p| (p,));
            TableIterator::new(results)
        }
        Err(e) => {
            pgrx::error!("OrbitalDB Read Error: {e}");
        }
    }
}

#[cfg(any(test, feature = "pg_test"))]
pub mod pg_test {
    pub fn setup(_options: Vec<&str>) {
        // Perform one-off initialization when database starts
    }
}
