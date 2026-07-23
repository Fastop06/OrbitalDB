use crate::crystallization::{allocate_start_point, crystallize_address, occupied_in_zone};
use crate::crypto::{deobfuscate_coordinate, derive_seed, obfuscate_coordinate};
use crate::error::{OrbitalError, Result};
use crate::fixed_math::{SphericalAngle, Vec3};
use crate::geometry::DataCell;
use crate::geometry_lifecycle::suggest_satellite_center;
use crate::probe_cast::{default_max_bounces, default_probe_count, probe_cast};
use crate::storage::StorageEngine;

/// Write pipeline: build a fractal light chain (§10).
pub fn write_chain(
    storage: &StorageEngine,
    payloads: &[Vec<u8>],
    password_hash: &[u8],
    zone_names: &[String],
) -> Result<Vec<u8>> {
    if payloads.is_empty() {
        return Err(OrbitalError::Config("empty payload array".into()));
    }
    if payloads.len() != zone_names.len() {
        return Err(OrbitalError::Config(
            "payload count must match zone count".into(),
        ));
    }

    let geometry = storage
        .load_geometry()?
        .ok_or(OrbitalError::NotInitialized)?;

    let seed = derive_seed(password_hash)?;
    let seed_u64 = u64::from_le_bytes(seed[0..8].try_into().unwrap());

    let first_zone_name = &zone_names[0];
    let first_zone = geometry
        .zone_by_name(first_zone_name)
        .ok_or_else(|| OrbitalError::ZoneNotFound(first_zone_name.clone()))?
        .clone();

    let all_addresses = storage.list_all_addresses()?;
    let start_point;
    let mut current_point;

    // §13.3: auto-generate satellite on spatial overflow
    let mut sat_index = 0usize;
    let mut mut_zone = first_zone.clone();
    loop {
        let occupied = occupied_in_zone(&mut_zone, &all_addresses);
        match allocate_start_point(&mut_zone, &occupied) {
            Ok(p) => {
                start_point = p;
                current_point = p;
                break;
            }
            Err(OrbitalError::SpatialOverflow(_)) => {
                let sat_center = suggest_satellite_center(&mut_zone, sat_index);
                sat_index += 1;
                mut_zone.add_satellite(sat_center, mut_zone.radius);
                // Persist satellite in stored geometry
                let mut g = storage.load_geometry()?.ok_or(OrbitalError::NotInitialized)?;
                if let Some(z) = g.zone_by_name_mut(&mut_zone.column_id) {
                    z.add_satellite(sat_center, mut_zone.radius);
                }
                storage.save_geometry(&g)?;
            }
            Err(e) => return Err(e),
        }
    }

    for i in 0..payloads.len() {
        if i + 1 < payloads.len() {
            let next_zone_name = &zone_names[i + 1];
            let next_zone = geometry
                .zone_by_name(next_zone_name)
                .ok_or_else(|| OrbitalError::ZoneNotFound(next_zone_name.clone()))?
                .clone();

            let probe_seed = seed_u64
                .wrapping_add(i as u64)
                .wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let probe = probe_cast(
                current_point,
                &next_zone,
                &geometry.mirrors,
                probe_seed,
                default_probe_count(),
                default_max_bounces(),
            )
            .ok_or(OrbitalError::NoRouteFound)?;

            let addresses = storage.list_all_addresses()?;
            let occupied_next = occupied_in_zone(&next_zone, &addresses);
            let next_point = crystallize_address(
                probe.hit_point,
                probe.direction_at_hit,
                &next_zone,
                &occupied_next,
            )?;

            let mut cell = DataCell::new(
                current_point,
                payloads[i].clone(),
                Some(probe.direction),
            );
            cell.next_zone_name = Some(next_zone_name.clone());
            storage.put_cell(&cell)?;
            current_point = next_point;
        } else {
            let cell = DataCell::new(current_point, payloads[i].clone(), None);
            storage.put_cell(&cell)?;
        }
    }

    // Reload to pick up any satellites created during the loop (§13.3)
    let mut final_geo = storage.load_geometry()?.ok_or(OrbitalError::NotInitialized)?;
    if !final_geo.data_written {
        final_geo.mark_written();
        storage.save_geometry(&final_geo)?;
    }

    Ok(obfuscate_coordinate(start_point, &seed))
}

/// Read pipeline: billiard execution through the ray graph (§11).
pub fn read_chain(
    storage: &StorageEngine,
    token: &[u8],
    password_hash: &[u8],
) -> Result<Vec<Vec<u8>>> {
    let geometry = storage
        .load_geometry()?
        .ok_or(OrbitalError::NotInitialized)?;

    let start = deobfuscate_coordinate(token, password_hash)?;
    let mut payloads = Vec::new();
    let mut current = start;

    loop {
        let cell = storage
            .get_cell(current)?
            .ok_or(OrbitalError::AccessDenied)?;

        payloads.push(cell.payload.clone());

        let angle = match cell.next_ray_angle {
            Some(a) => a,
            None => break,
        };

        let next_zone = cell
            .next_zone_name
            .as_ref()
            .and_then(|n| geometry.zone_by_name(n))
            .ok_or(OrbitalError::ChainBroken)?;
        let (hit_point, ray_at_hit, _bounces, zone) =
            crate::ray_tracer::trace_to_data_zone(
                crate::fixed_math::Ray::from_angle(current, angle),
                &geometry.mirrors,
                next_zone,
                default_max_bounces(),
            )
            .ok_or(OrbitalError::ChainBroken)?;

        let all_addresses = storage.list_all_addresses()?;
        let next = crystallize_address(
            hit_point,
            SphericalAngle::from_direction(ray_at_hit.direction),
            zone,
            &all_addresses,
        )?;

        if storage.get_cell(next)?.is_none() {
            payloads.clear();
            return Err(OrbitalError::ChainBroken);
        }

        current = next;
    }

    Ok(payloads)
}

/// Copy-on-write update: create new chain, return new token (§14.1).
pub fn update_chain(
    storage: &StorageEngine,
    new_payloads: &[Vec<u8>],
    password_hash: &[u8],
    zone_names: &[String],
) -> Result<Vec<u8>> {
    write_chain(storage, new_payloads, password_hash, zone_names)
}

/// Hard delete: remove orphaned cells by address list (§14.2).
pub fn garbage_collect(storage: &StorageEngine, active_starts: &[Vec3]) -> Result<usize> {
    let active_cells = collect_reachable_cells(storage, active_starts)?;
    let all = storage.list_all_addresses()?;
    let mut removed = 0usize;

    for addr in all {
        if !active_cells.contains(&addr) && storage.delete_cell(addr)? {
            removed += 1;
        }
    }

    Ok(removed)
}

fn collect_reachable_cells(storage: &StorageEngine, starts: &[Vec3]) -> Result<Vec<Vec3>> {
    let geometry = storage
        .load_geometry()?
        .ok_or(OrbitalError::NotInitialized)?;

    let mut visited = Vec::new();

    for &start in starts {
        let mut current = start;
        loop {
            if visited.contains(&current) {
                break;
            }
            visited.push(current);

            let cell = match storage.get_cell(current)? {
                Some(c) => c,
                None => break,
            };

            let angle = match cell.next_ray_angle {
                Some(a) => a,
                None => break,
            };

            let next_zone = cell
                .next_zone_name
                .as_ref()
                .and_then(|n| geometry.zone_by_name(n));
            let result = match next_zone {
                Some(target) => {
                    crate::ray_tracer::trace_to_data_zone(
                        crate::fixed_math::Ray::from_angle(current, angle),
                        &geometry.mirrors,
                        target,
                        default_max_bounces(),
                    )
                    .map(|(hit_point, ray_at_hit, _bounces, zone)| {
                        (hit_point, ray_at_hit.direction, zone)
                    })
                }
                None => None,
            };

            current = match result {
                Some((hit_point, dir_at_hit, zone)) => {
                    let all_addr = storage.list_all_addresses()?;
                    crystallize_address(
                        hit_point,
                        SphericalAngle::from_direction(dir_at_hit),
                        zone,
                        &all_addr,
                    )?
                }
                None => break,
            };
        }
    }

    Ok(visited)
}
