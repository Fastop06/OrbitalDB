use serde::{Deserialize, Serialize};

/// Q32.32 fixed-point coordinate (32 integer + 32 fractional bits in i64).
pub type Coord = fixed::types::I32F32;

/// System-wide constants for the physics engine.
pub mod constants {
    use super::Coord;

    pub const DEFAULT_MIRROR_COUNT: usize = 10;
    pub const DEFAULT_MAX_BOUNCES: u32 = 15;
    pub const DEFAULT_PROBE_COUNT: usize = 512;
    pub const TANGENT_EPSILON: Coord = Coord::from_bits(1_000);
    pub const CRYSTALLIZATION_EPSILON: Coord = Coord::from_bits(10_000);
    pub const CONTAINS_EPSILON: Coord = Coord::from_bits(1_000);

    pub const DEFAULT_MIRROR_RADIUS: Coord = Coord::from_bits(100 << 32);
    pub const DEFAULT_DATA_RADIUS: Coord = Coord::from_bits(500 << 32);
    pub const CORE_SPACE_EXTENT: Coord = Coord::from_bits(1000 << 32);
    pub const MIRROR_MIN_GAP: Coord = Coord::from_bits(10 << 32);
    pub const PI: Coord = Coord::from_bits(0x0000_0003_243F_6A89); // π as I32F32
}

/// 3D vector in fixed-point space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: Coord,
    pub y: Coord,
    pub z: Coord,
}

// `add`/`sub` — имена для удобства в физическом движке, не трейты std::ops.
#[allow(clippy::should_implement_trait)]
impl Vec3 {
    pub const ZERO: Self = Self {
        x: Coord::ZERO,
        y: Coord::ZERO,
        z: Coord::ZERO,
    };

    pub fn new(x: Coord, y: Coord, z: Coord) -> Self {
        Self { x, y, z }
    }

    pub fn from_i64(x: i64, y: i64, z: i64) -> Self {
        Self {
            x: Coord::from_num(x),
            y: Coord::from_num(y),
            z: Coord::from_num(z),
        }
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn scale(self, s: Coord) -> Self {
        Self {
            x: self.x * s,
            y: self.y * s,
            z: self.z * s,
        }
    }

    pub fn dot(self, other: Self) -> Coord {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn length_squared(self) -> Coord {
        self.dot(self)
    }

    /// Truncate-based normalization per spec §5.
    pub fn normalize(self) -> Self {
        let len_sq = self.length_squared();
        if len_sq <= Coord::ZERO {
            return Self::new(Coord::ONE, Coord::ZERO, Coord::ZERO);
        }
        let len = len_sq.sqrt();
        if len <= Coord::ZERO {
            return Self::new(Coord::ONE, Coord::ZERO, Coord::ZERO);
        }
        Self {
            x: self.x / len,
            y: self.y / len,
            z: self.z / len,
        }
    }

    pub fn distance_squared(self, other: Self) -> Coord {
        self.sub(other).length_squared()
    }

    pub fn to_key_bytes(self) -> [u8; 24] {
        let mut buf = [0u8; 24];
        buf[0..8].copy_from_slice(&self.x.to_bits().to_le_bytes());
        buf[8..16].copy_from_slice(&self.y.to_bits().to_le_bytes());
        buf[16..24].copy_from_slice(&self.z.to_bits().to_le_bytes());
        buf
    }

    pub fn from_key_bytes(bytes: &[u8]) -> crate::error::Result<Self> {
        if bytes.len() != 24 {
            return Err(crate::error::OrbitalError::Serialization(
                "coordinate key must be 24 bytes".into(),
            ));
        }
        Ok(Self {
            x: Coord::from_bits(i64::from_le_bytes(bytes[0..8].try_into().unwrap())),
            y: Coord::from_bits(i64::from_le_bytes(bytes[8..16].try_into().unwrap())),
            z: Coord::from_bits(i64::from_le_bytes(bytes[16..24].try_into().unwrap())),
        })
    }
}

/// Spherical direction angles (θ, φ) stored as fixed-point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SphericalAngle {
    pub theta: Coord,
    pub phi: Coord,
}

impl SphericalAngle {
    pub fn new(theta: Coord, phi: Coord) -> Self {
        Self { theta, phi }
    }

    /// Convert spherical angles to a normalized direction vector.
    pub fn to_direction(self) -> Vec3 {
        let sin_theta = cordic::sin(self.theta);
        let cos_theta = cordic::cos(self.theta);
        let cos_phi = cordic::cos(self.phi);
        let sin_phi = cordic::sin(self.phi);
        Vec3::new(sin_theta * cos_phi, sin_theta * sin_phi, cos_theta).normalize()
    }

    pub fn from_direction(dir: Vec3) -> Self {
        let d = dir.normalize();
        let theta = cordic::acos(d.z);
        let phi = cordic::atan2(d.y, d.x);
        Self { theta, phi }
    }

    pub fn to_bytes(self) -> [u8; 16] {
        let mut buf = [0u8; 16];
        buf[0..8].copy_from_slice(&self.theta.to_bits().to_le_bytes());
        buf[8..16].copy_from_slice(&self.phi.to_bits().to_le_bytes());
        buf
    }

    pub fn from_bytes(bytes: &[u8]) -> crate::error::Result<Self> {
        if bytes.len() != 16 {
            return Err(crate::error::OrbitalError::Serialization(
                "angle must be 16 bytes".into(),
            ));
        }
        Ok(Self {
            theta: Coord::from_bits(i64::from_le_bytes(bytes[0..8].try_into().unwrap())),
            phi: Coord::from_bits(i64::from_le_bytes(bytes[8..16].try_into().unwrap())),
        })
    }
}

/// Directed ray: origin + normalized direction.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

impl Ray {
    pub fn new(origin: Vec3, direction: Vec3) -> Self {
        Self {
            origin,
            direction: direction.normalize(),
        }
    }

    pub fn from_angle(origin: Vec3, angle: SphericalAngle) -> Self {
        Self::new(origin, angle.to_direction())
    }

    pub fn point_at(self, t: Coord) -> Vec3 {
        self.origin.add(self.direction.scale(t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vec3_roundtrip_key() {
        let v = Vec3::new(Coord::from_num(42), Coord::from_num(-7), Coord::from_num(1000));
        let bytes = v.to_key_bytes();
        let restored = Vec3::from_key_bytes(&bytes).unwrap();
        assert_eq!(v, restored);
    }

    #[test]
    fn normalize_is_unit_length() {
        let v = Vec3::new(Coord::from_num(3), Coord::from_num(4), Coord::ZERO);
        let n = v.normalize();
        let len_sq = n.length_squared();
        let diff = (len_sq - Coord::ONE).abs();
        assert!(diff < Coord::from_num(0.001));
    }
}
