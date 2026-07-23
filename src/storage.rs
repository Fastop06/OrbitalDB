use crate::error::{OrbitalError, Result};
use crate::fixed_math::Vec3;
use crate::fixed_math::Coord;
use crate::geometry::{DataCell, MasterGeometry};
use std::path::Path;
use pgrx::prelude::*;

/// PostgreSQL SPI-based storage engine for OrbitalDB.
pub struct StorageEngine;

fn ensure_tables_exist() -> Result<()> {
    Spi::connect(|mut client| {
        client.update(
            "CREATE TABLE IF NOT EXISTS orbital_kv_store (
                address_x bigint NOT NULL, address_y bigint NOT NULL, address_z bigint NOT NULL,
                payload_bincode bytea NOT NULL,
                PRIMARY KEY (address_x, address_y, address_z)
            );",
            None, None,
        ).map_err(|e| OrbitalError::Storage(e.to_string()))?;

        client.update(
            "CREATE TABLE IF NOT EXISTS orbital_meta (
                key text NOT NULL, value bytea NOT NULL, PRIMARY KEY (key)
            );",
            None, None,
        ).map_err(|e| OrbitalError::Storage(e.to_string()))?;

        Ok(())
    })
}

impl StorageEngine {
    pub fn open(_path: impl AsRef<Path>) -> Result<Self> {
        ensure_tables_exist()?;
        Ok(Self)
    }

    pub fn put_cell(&self, cell: &DataCell) -> Result<()> {
        let key_x = cell.address.x.to_bits();
        let key_y = cell.address.y.to_bits();
        let key_z = cell.address.z.to_bits();
        let value_bytes = cell.serialize_value()?;

        Spi::connect(|mut client| {
            client.update(
                "INSERT INTO orbital_kv_store (address_x, address_y, address_z, payload_bincode)
                 VALUES ($1, $2, $3, $4)
                 ON CONFLICT (address_x, address_y, address_z)
                 DO UPDATE SET payload_bincode = EXCLUDED.payload_bincode",
                None,
                Some(vec![
                    (PgOid::from(pg_sys::INT8OID), key_x.into_datum()),
                    (PgOid::from(pg_sys::INT8OID), key_y.into_datum()),
                    (PgOid::from(pg_sys::INT8OID), key_z.into_datum()),
                    (PgOid::from(pg_sys::BYTEAOID), value_bytes.into_datum()),
                ]),
            ).map_err(|e| OrbitalError::Storage(e.to_string()))?;

            Ok(())
        })
    }

    pub fn get_cell(&self, address: Vec3) -> Result<Option<DataCell>> {
        let key_x = address.x.to_bits();
        let key_y = address.y.to_bits();
        let key_z = address.z.to_bits();

        Spi::connect(|client| {
            let mut rows = client
                .select(
                    "SELECT payload_bincode FROM orbital_kv_store
                     WHERE address_x = $1 AND address_y = $2 AND address_z = $3",
                    None,
                    Some(vec![
                        (PgOid::from(pg_sys::INT8OID), key_x.into_datum()),
                        (PgOid::from(pg_sys::INT8OID), key_y.into_datum()),
                        (PgOid::from(pg_sys::INT8OID), key_z.into_datum()),
                    ]),
                ).map_err(|e| OrbitalError::Storage(e.to_string()))?;

            match rows.next() {
                Some(row) => {
                    let bytes: Option<Vec<u8>> = row["payload_bincode"]
                        .value()
                        .map_err(|e| OrbitalError::Storage(e.to_string()))?;

                    match bytes {
                        Some(b) => Ok(Some(DataCell::deserialize_value(&b)?)),
                        None => Ok(None),
                    }
                }
                None => Ok(None),
            }
        })
    }

    pub fn list_all_addresses(&self) -> Result<Vec<Vec3>> {
        Spi::connect(|client| {
            let rows = client
                .select("SELECT address_x, address_y, address_z FROM orbital_kv_store", None, None)
                .map_err(|e| OrbitalError::Storage(e.to_string()))?;

            let mut results = Vec::new();
            for row in rows {
                let x: i64 = row["address_x"]
                    .value()
                    .map_err(|e| OrbitalError::Storage(e.to_string()))?
                    .unwrap_or(0);
                let y: i64 = row["address_y"]
                    .value()
                    .map_err(|e| OrbitalError::Storage(e.to_string()))?
                    .unwrap_or(0);
                let z: i64 = row["address_z"]
                    .value()
                    .map_err(|e| OrbitalError::Storage(e.to_string()))?
                    .unwrap_or(0);

                results.push(Vec3::new(
                    Coord::from_bits(x),
                    Coord::from_bits(y),
                    Coord::from_bits(z),
                ));
            }
            Ok(results)
        })
    }

    pub fn save_geometry(&self, geometry: &MasterGeometry) -> Result<()> {
        let bytes = bincode::serialize(geometry)
            .map_err(|e| OrbitalError::Serialization(e.to_string()))?;

        Spi::connect(|mut client| {
            client.update(
                "INSERT INTO orbital_meta (key, value) VALUES ($1, $2)
                 ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value",
                None,
                Some(vec![
                    (PgOid::from(pg_sys::TEXTOID), "master_geometry".into_datum()),
                    (PgOid::from(pg_sys::BYTEAOID), bytes.into_datum()),
                ]),
            ).map_err(|e| OrbitalError::Storage(e.to_string()))?;

            Ok(())
        })
    }

    pub fn load_geometry(&self) -> Result<Option<MasterGeometry>> {
        Spi::connect(|client| {
            let mut rows = client
                .select(
                    "SELECT value FROM orbital_meta WHERE key = $1",
                    None,
                    Some(vec![
                        (PgOid::from(pg_sys::TEXTOID), "master_geometry".into_datum()),
                    ]),
                ).map_err(|e| OrbitalError::Storage(e.to_string()))?;

            match rows.next() {
                Some(row) => {
                    let bytes: Option<Vec<u8>> = row["value"]
                        .value()
                        .map_err(|e| OrbitalError::Storage(e.to_string()))?;

                    match bytes {
                        Some(b) => {
                            let geom: MasterGeometry = bincode::deserialize(&b)
                                .map_err(|e| OrbitalError::Serialization(e.to_string()))?;
                            Ok(Some(geom))
                        }
                        None => Ok(None),
                    }
                }
                None => Ok(None),
            }
        })
    }

    pub fn delete_cell(&self, address: Vec3) -> Result<bool> {
        let key_x = address.x.to_bits();
        let key_y = address.y.to_bits();
        let key_z = address.z.to_bits();

        let deleted = Spi::connect(|client| {
            // Use a raw SPI query to check if the row exists first.
            // This avoids the lifetime issue with returning SpiTupleTable.
            let mut rows = client
                .select(
                    "SELECT 1 FROM orbital_kv_store
                     WHERE address_x = $1 AND address_y = $2 AND address_z = $3",
                    None,
                    Some(vec![
                        (PgOid::from(pg_sys::INT8OID), key_x.into_datum()),
                        (PgOid::from(pg_sys::INT8OID), key_y.into_datum()),
                        (PgOid::from(pg_sys::INT8OID), key_z.into_datum()),
                    ]),
                ).map_err(|e| OrbitalError::Storage(e.to_string()))?;

            let exists = rows.next().is_some();
            Ok(exists)
        })?;

        if deleted {
            Spi::connect(|mut client| {
                client.update(
                    "DELETE FROM orbital_kv_store
                     WHERE address_x = $1 AND address_y = $2 AND address_z = $3",
                    None,
                    Some(vec![
                        (PgOid::from(pg_sys::INT8OID), key_x.into_datum()),
                        (PgOid::from(pg_sys::INT8OID), key_y.into_datum()),
                        (PgOid::from(pg_sys::INT8OID), key_z.into_datum()),
                    ]),
                ).map_err(|e| OrbitalError::Storage(e.to_string()))?;
                Ok(())
            })?;
        }

        Ok(deleted)
    }
}
