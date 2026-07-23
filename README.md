# OrbitalDB

**Оптико-геометрическая СУБД** — расширение для PostgreSQL, в котором вместо традиционных индексов (B-Tree) и табличных связей используется трёхмерное виртуальное пространство с трассировкой лучей (ray tracing).

Данные хранятся как ячейки в 3D-координатах, логические колонки — как прозрачные сферы (`Sphere_Data`), а маршрутизация между ними происходит через хаотичный массив зеркальных сфер (`Sphere_Mirror`).

Это **art-project / research prototype**, а не production-инструмент.

---

## Стек

- **Язык:** Rust 2021, `pgrx` 0.12.9
- **Математика:** `fixed::I32F32` (фиксированная запятая) + `cordic` (sin/cos/acos/atan2/sqrt)
- **Хранение:** PostgreSQL SPI (таблицы `orbital_kv_store`, `orbital_meta`)
- **Криптография:** Argon2id (KDF), SHA-256 (XOR-маскировка), ChaCha20 (CSPRNG направлений)

---

## Возможности

| Функция | Описание |
|---------|----------|
| `orbital_init(mirror_count, seed)` | Инициализация пространства: генерация зеркального ядра |
| `orbital_create_zone(name, radius, cx, cy, cz)` | Создание логической зоны (аналог таблицы/колонки) |
| `orbital_write(payload_hex, password, zones)` | Запись цепочки данных с возвратом 56-байтового токена |
| `orbital_read(token, password)` | Чтение цепочки по токену и паролю |

Весь функционал доступен без ограничений — никаких LITE/PRO тарифов.

---

## Сборка

```bash
# Установить pgrx и PostgreSQL 16
cargo install cargo-pgrx --version 0.12.9
cargo pgrx init --pg16 download

# Собрать расширение
cargo build

# Запустить PostgreSQL с расширением
cargo pgrx run
```

В psql:

```sql
CREATE EXTENSION orbitaldb;

-- Инициализировать зеркальное ядро (6 зеркал, seed 12345)
SELECT orbital_init(6, 12345);

-- Создать логические зоны
SELECT orbital_create_zone('login',    400, 0, 0, 0);
SELECT orbital_create_zone('balance',  400, 0, 0, 0);
SELECT orbital_create_zone('settings', 400, 0, 0, 0);

-- Записать цепочку данных (hex-закодированные payload'ы)
SELECT orbital_write(
    '75736572406578616d706c652e636f6d,313030302e3030,7468656d653d6461726b',
    'password_hash_32_bytes!!!!!!',
    'login,balance,settings'
);

-- Прочитать по токену
SELECT orbital_read(<token>, 'password_hash_32_bytes!!!!!!');
```

---

## Как это работает (коротко)

1. **Probe Casting** (§7): из точки генерируется 512 лучей, каждый отражается от зеркал до попадания в целевую зону
2. **Crystallization** (§8): точка входа в зону конвертируется в 3D-координату записи
3. **Write Chain** (§10): данные записываются как цепочка ячеек, соединённых ray-переходами
4. **Read Chain** (§11): чтение повторяет трассировку луча по цепочке

Полное описание — в `techtask.md`.

---

## Лицензия

MIT — делайте что хотите. Подробнее в [LICENSE](LICENSE).
