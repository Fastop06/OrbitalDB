//! Integration tests for OrbitalDB PostgreSQL SPI pipelines.

use orbitaldb::fixed_math::{Coord, Vec3};
use orbitaldb::geometry_lifecycle::{create_zone, init_space, suggest_zone_center};
use orbitaldb::pipeline::{read_chain, write_chain};
use orbitaldb::storage::StorageEngine;
use pgrx::prelude::*;

fn test_storage() -> StorageEngine {
    StorageEngine::open("").unwrap()
}

#[pg_test]
fn full_write_read_cycle() {
    let storage = test_storage();
    init_space(&storage, 6, 0xDEAD_BEEF).unwrap();

    create_zone(
        &storage,
        "login",
        Coord::from_num(400),
        suggest_zone_center(0),
    )
    .unwrap();
    create_zone(
        &storage,
        "balance",
        Coord::from_num(400),
        suggest_zone_center(1),
    )
    .unwrap();
    create_zone(
        &storage,
        "settings",
        Coord::from_num(400),
        suggest_zone_center(2),
    )
    .unwrap();

    let password_hash = b"client_sha256_password_hash!!";
    let payloads = vec![
        b"user@example.com".to_vec(),
        b"1000.00".to_vec(),
        b"theme=dark".to_vec(),
    ];
    let zones = vec![
        "login".to_string(),
        "balance".to_string(),
        "settings".to_string(),
    ];

    let token = write_chain(&storage, &payloads, password_hash, &zones).unwrap();
    assert_eq!(token.len(), 56);

    let read_back = read_chain(&storage, &token, password_hash).unwrap();
    assert_eq!(read_back, payloads);
}

#[pg_test]
fn wrong_password_denied() {
    let storage = test_storage();
    init_space(&storage, 4, 12345).unwrap();
    create_zone(
        &storage,
        "data",
        Coord::from_num(400),
        Vec3::new(Coord::from_num(2000), Coord::ZERO, Coord::ZERO),
    )
    .unwrap();

    let password_hash = b"correct_hash___________________";
    let token = write_chain(
        &storage,
        &[b"secret".to_vec()],
        password_hash,
        &["data".to_string()],
    )
    .unwrap();

    let wrong = read_chain(&storage, &token, b"wrong_hash_____________________");
    assert!(wrong.is_err());
}

#[pg_test]
fn unlimited_zones_and_auto_satellites() {
    let storage = test_storage();
    init_space(&storage, 4, 12345).unwrap();

    // Можно создать больше 3 зон — никаких LITE-ограничений
    for i in 0..10 {
        create_zone(
            &storage,
            &format!("z{i}"),
            Coord::from_num(10),
            suggest_zone_center(i),
        )
        .unwrap();
    }

    // Spatial overflow автоматически создаёт сателлит
    let mini_storage = test_storage();
    create_zone(
        &mini_storage,
        "mini",
        Coord::from_bits(10_000),
        suggest_zone_center(20),
    )
    .unwrap();

    let password_hash = b"my_password";

    // Первая запись — ок (центр зоны свободен)
    let _token = write_chain(
        &mini_storage,
        &[b"data1".to_vec()],
        password_hash,
        &["mini".to_string()],
    )
    .unwrap();

    // Вторая запись в ту же зону — создаётся сателлит, ошибки нет
    let token2 = write_chain(
        &mini_storage,
        &[b"data1".to_vec(), b"data2".to_vec()],
        password_hash,
        &["mini".to_string(), "mini".to_string()],
    );
    assert!(token2.is_ok());
}
