use crate::fixed_math::constants::CONTAINS_EPSILON;
use crate::fixed_math::{Coord, Vec3};
use serde::{Deserialize, Serialize};

/// Mirror sphere — static cryptographic core element (§3.1).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SphereMirror {
    pub center: Vec3,
    pub radius: Coord,
}

impl SphereMirror {
    pub fn new(center: Vec3, radius: Coord) -> Self {
        Self { center, radius }
    }

    pub fn contains(&self, point: Vec3) -> bool {
        point.distance_squared(self.center) <= self.radius * self.radius + CONTAINS_EPSILON
    }
}

/// Data sphere — logical column container (§3.2).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SphereData {
    pub column_id: String,
    pub center: Vec3,
    pub radius: Coord,
    /// Satellite spheres for spatial overflow sharding (§13.3).
    pub satellites: Vec<SphereData>,
}

impl SphereData {
    pub fn new(column_id: impl Into<String>, center: Vec3, radius: Coord) -> Self {
        Self {
            column_id: column_id.into(),
            center,
            radius,
            satellites: Vec::new(),
        }
    }

    pub fn all_spheres(&self) -> Vec<&SphereData> {
        let mut result = vec![self];
        for sat in &self.satellites {
            result.push(sat);
        }
        result
    }

    pub fn find_sphere_containing(&self, point: Vec3) -> Option<&SphereData> {
        let epsilon = CONTAINS_EPSILON;
        if point.distance_squared(self.center) <= self.radius * self.radius + epsilon {
            return Some(self);
        }
        self.satellites.iter().find(|sat| {
            point.distance_squared(sat.center) <= sat.radius * sat.radius + epsilon
        })
    }

    pub fn add_satellite(&mut self, center: Vec3, radius: Coord) {
        let part = self.satellites.len() + 2;
        let name = format!("{}_Part{}", self.column_id, part);
        self.satellites.push(SphereData::new(name, center, radius));
    }
}

/// Master geometry configuration — «Geometric DNA» (§12.1).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MasterGeometry {
    pub mirrors: Vec<SphereMirror>,
    pub zones: Vec<SphereData>,
    pub geometry_seed: u64,
    pub data_written: bool,
}

impl MasterGeometry {
    pub fn new(mirrors: Vec<SphereMirror>, geometry_seed: u64) -> Self {
        Self {
            mirrors,
            zones: Vec::new(),
            geometry_seed,
            data_written: false,
        }
    }

    pub fn mark_written(&mut self) {
        self.data_written = true;
    }

    pub fn zone_by_name(&self, name: &str) -> Option<&SphereData> {
        self.zones.iter().find(|z| z.column_id == name)
    }

    pub fn zone_by_name_mut(&mut self, name: &str) -> Option<&mut SphereData> {
        self.zones.iter_mut().find(|z| z.column_id == name)
    }
}

/// Minimal storage unit (§3.4).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataCell {
    pub address: Vec3,
    pub payload: Vec<u8>,
    pub next_ray_angle: Option<crate::fixed_math::SphericalAngle>,
    /// Zone containing the next cell (mandatory when next_ray_angle is Some).
    /// Overlapping zones (§3.2) make this necessary — trace_to_data_zone must
    /// target the correct single zone, not scan all zones.
    pub next_zone_name: Option<String>,
}

impl DataCell {
    pub fn new(
        address: Vec3,
        payload: Vec<u8>,
        next_ray_angle: Option<crate::fixed_math::SphericalAngle>,
    ) -> Self {
        Self {
            address,
            payload,
            next_ray_angle,
            next_zone_name: None,
        }
    }

    pub fn serialize_value(&self) -> crate::error::Result<Vec<u8>> {
        bincode::serialize(self)
            .map_err(|e| crate::error::OrbitalError::Serialization(e.to_string()))
    }

    pub fn deserialize_value(bytes: &[u8]) -> crate::error::Result<Self> {
        bincode::deserialize(bytes)
            .map_err(|e| crate::error::OrbitalError::Serialization(e.to_string()))
    }
}

/// Result of a successful probe cast.
#[derive(Clone, Debug)]
pub struct ProbeResult {
    pub direction: crate::fixed_math::SphericalAngle,
    pub direction_at_hit: crate::fixed_math::SphericalAngle,
    pub hit_point: Vec3,
    pub bounces: u32,
}
