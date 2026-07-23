use crate::error::{OrbitalError, Result};
use crate::fixed_math::Vec3;
use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::SaltString,
};
use sha2::Sha256;

/// Derive a deterministic seed from password hash via Argon2id (§9.1).
pub fn derive_seed(password_hash: &[u8]) -> Result<[u8; 32]> {
    let salt = SaltString::encode_b64(b"orbitaldb_kdf_v1").map_err(|e| {
        OrbitalError::Internal(format!("salt encoding failed: {e}"))
    })?;

    let params = Params::new(19_456, 2, 1, Some(32)).map_err(|e| {
        OrbitalError::Internal(format!("argon2 params failed: {e}"))
    })?;

    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut output = [0u8; 32];
    argon2
        .hash_password_into(password_hash, salt.as_salt().as_str().as_bytes(), &mut output)
        .map_err(|e| OrbitalError::Internal(format!("argon2 hash failed: {e}")))?;
    Ok(output)
}

/// Obfuscate start coordinate into public access token (§9.2).
pub fn obfuscate_coordinate(coord: Vec3, seed: &[u8; 32]) -> Vec<u8> {
    let mask_bytes = derive_mask(seed);

    let x_mask = i64::from_le_bytes(mask_bytes[0..8].try_into().unwrap());
    let y_mask = i64::from_le_bytes(mask_bytes[8..16].try_into().unwrap());
    let z_mask = i64::from_le_bytes(mask_bytes[16..24].try_into().unwrap());

    let obfuscated = Vec3 {
        x: crate::fixed_math::Coord::from_bits(coord.x.to_bits() ^ x_mask),
        y: crate::fixed_math::Coord::from_bits(coord.y.to_bits() ^ y_mask),
        z: crate::fixed_math::Coord::from_bits(coord.z.to_bits() ^ z_mask),
    };

    let mut token = Vec::with_capacity(56);
    token.extend_from_slice(seed);
    token.extend_from_slice(&obfuscated.to_key_bytes());
    token
}

/// Reconstruct start coordinate from token and password hash (§9.3).
/// Валидация пароля НЕ производится на этом этапе — отсутствие градиента для хакера.
/// Ошибка доступа возникнет позже, при чтении ячейки по восстановленному ключу (§11.2).
pub fn deobfuscate_coordinate(token: &[u8], password_hash: &[u8]) -> Result<Vec3> {
    if token.len() != 56 {
        return Err(OrbitalError::AccessDenied);
    }

    let seed = derive_seed(password_hash)?;
    let obfuscated = Vec3::from_key_bytes(&token[32..56])?;
    let mask_bytes = derive_mask(&seed);

    let x_mask = i64::from_le_bytes(mask_bytes[0..8].try_into().unwrap());
    let y_mask = i64::from_le_bytes(mask_bytes[8..16].try_into().unwrap());
    let z_mask = i64::from_le_bytes(mask_bytes[16..24].try_into().unwrap());

    Ok(Vec3 {
        x: crate::fixed_math::Coord::from_bits(obfuscated.x.to_bits() ^ x_mask),
        y: crate::fixed_math::Coord::from_bits(obfuscated.y.to_bits() ^ y_mask),
        z: crate::fixed_math::Coord::from_bits(obfuscated.z.to_bits() ^ z_mask),
    })
}

fn derive_mask(seed: &[u8; 32]) -> [u8; 32] {
    use sha2::Digest;
    let mut hasher = Sha256::new();
    hasher.update(seed);
    hasher.update(b"orbitaldb_coord_mask");
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixed_math::Coord;

    #[test]
    fn obfuscate_roundtrip() {
        let password_hash = b"test_password_hash_32_bytes!!!!!";
        let coord = Vec3::new(Coord::from_num(100), Coord::from_num(200), Coord::from_num(300));
        let token = obfuscate_coordinate(coord, &derive_seed(password_hash).unwrap());
        let restored = deobfuscate_coordinate(&token, password_hash).unwrap();
        assert_eq!(coord, restored);
    }
}
