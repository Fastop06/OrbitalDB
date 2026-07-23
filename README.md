# OrbitalDB

**Оптико-геометрическая СУБД** — расширение для PostgreSQL, в котором вместо классических индексов (B-Tree, Hash) и связующих таблиц используется трёхмерное виртуальное пространство с трассировкой лучей (Ray Tracing).

Данные хранятся как ячейки в 3D-координатах. Логические колонки — как прозрачные сферы (`Sphere_Data`). Маршрутизация между ними происходит через хаотичный массив зеркальных сфер (`Sphere_Mirror`).

> **Статус:** Research prototype / art project. Не предназначено для production.

---

## Содержание

- [Концепция](#концепция)
- [Архитектура](#архитектура)
- [Сборка и установка](#сборка-и-установка)
- [SQL API](#sql-api)
- [Полный пример](#полный-пример)
- [Как это работает (глубоко)](#как-это-работает-глубоко)
- [Структура проекта](#структура-проекта)
- [Зависимости](#зависимости)
- [Лицензия](#лицензия)

---

## Концепция

Традиционная СУБД хранит данные в строках и таблицах, связывая их через первичные/внешние ключи и индексы. **OrbitalDB предлагает альтернативу:**

| Традиционная СУБД | OrbitalDB |
|---|---|
| Таблица | `Sphere_Data` (прозрачная сфера-зона) |
| Индекс (B-Tree) | `Sphere_Mirror` (зеркальные сферы) |
| Строка / Row | `Data_Cell` (ячейка в 3D-координатах) |
| Foreign Key / JOIN | Трассировка луча (Ray Tracing) |
| Адрес строки | `(X, Y, Z)` — композитный первичный ключ |

Данные физически дефрагментированы: соседние по логике ячейки разбросаны по разным 3D-координатам. Связь между ними восстанавливается динамически — путём запуска луча через зеркальный лабиринт.

Это не более эффективно, чем классическая СУБД. Это — **иная парадигма**, исследующая пересечение геометрии, криптографии и хранения данных.

---

## Архитектура

```
┌─────────────────────────────────────────────────┐
│                   PostgreSQL                     │
│  ┌───────────────────────────────────────────┐   │
│  │           OrbitalDB Extension              │   │
│  │  ┌─────────┐  ┌──────────┐  ┌──────────┐  │   │
│  │  │  Probe   │  │ Crystal- │  │   Ray    │  │   │
│  │  │ Casting  │─▶│  lization │◀─│  Tracer  │  │   │
│  │  └─────────┘  └──────────┘  └──────────┘  │   │
│  │        │            │              │        │   │
│  │  ┌─────┴────────────┴──────────────┴─────┐  │   │
│  │  │           Pipeline (R/W)              │  │   │
│  │  └────────────────┬─────────────────────┘  │   │
│  │                   │                        │   │
│  │  ┌────────────────┴─────────────────────┐  │   │
│  │  │      Storage Engine (SPI)            │  │   │
│  │  └────────────────┬─────────────────────┘  │   │
│  └───────────────────┼───────────────────────┘   │
│                      │                          │
│  ┌───────────────────┴───────────────────────┐   │
│  │  orbital_kv_store │ orbital_meta           │   │
│  │  (address_x,      │ (geometry, seed)       │   │
│  │   address_y,      │                        │   │
│  │   address_z,      │                        │   │
│  │   payload_bincode)│                        │   │
│  └───────────────────────────────────────────┘   │
└─────────────────────────────────────────────────┘
```

### Компоненты

| Модуль | Файл | Назначение |
|--------|------|------------|
| Fixed-Point Math | `fixed_math.rs` | I32F32 + Vec3 + SphericalAngle + Ray |
| Physics Engine | `ray_tracer.rs` | Ray-Sphere intersection, отражение |
| Probe Casting | `probe_cast.rs` | Генерация 512 лучей, параллельный поиск пути |
| Crystallization | `crystallization.rs` | Преобразование точки входа в 3D-адрес |
| Pipeline | `pipeline.rs` | Write/Read цепочки, GC |
| Geometry | `geometry.rs` | SphereMirror, SphereData, DataCell, ProbeResult |
| Geometry Lifecycle | `geometry_lifecycle.rs` | Инициализация, создание зон, сателлиты |
| Crypto | `crypto.rs` | Argon2id KDF, XOR-маскировка |
| Storage | `storage.rs` | SPI: orbital_kv_store + orbital_meta |
| License | `license.rs` | Всегда PRO (открытый код) |

---

## Сборка и установка

### Требования

- Rust 1.92+ (`rustup default stable`)
- PostgreSQL 16
- `cargo-pgrx` 0.12.9

### Установка

```bash
# 1. Установить pgrx
cargo install cargo-pgrx --version 0.12.9

# 2. Инициализировать pgrx с PostgreSQL 16
cargo pgrx init --pg16 download

# 3. Клонировать и собрать
git clone https://github.com/Fastop06/OrbitalDB.git
cd OrbitalDB
cargo build

# 4. Запустить PostgreSQL с расширением
cargo pgrx run
```

### macOS (ARM)

На Apple Silicon дополнительных шагов не требуется — pgrx скачает и соберёт PG16 автоматически.

### Linux

Убедитесь, что установлены `libreadline-dev`, `flex`, `bison` и `zlib1g-dev`:
```bash
sudo apt install libreadline-dev flex bison zlib1g-dev
cargo pgrx init --pg16 download
```

### Windows

Рекомендуется использовать WSL2 с Linux-сборкой. Нативная сборка через MSVC требует ручной установки PostgreSQL SDK.

---

## SQL API

### `orbital_init(mirror_count integer, seed bigint) → boolean`

Инициализирует зеркальное ядро. Генерирует `mirror_count` непересекающихся зеркальных сфер, используя CSPRNG (ChaCha20) с заданным `seed`.

```sql
SELECT orbital_init(6, 12345);
```

**Параметры:**
- `mirror_count` — количество зеркальных сфер (по умолчанию 10)
- `seed` — сид для детерминированной генерации

**Возвращает:** `true` при успехе, ошибка если уже инициализировано.

---

### `orbital_create_zone(name text, radius double precision, center_x double precision, center_y double precision, center_z double precision) → boolean`

Создаёт логическую зону (`Sphere_Data`) — аналог таблицы или колонки.

```sql
SELECT orbital_create_zone('login', 400, 0, 0, 0);
SELECT orbital_create_zone('balance', 400, 0, 0, 0);
```

**Параметры:**
- `name` — уникальное имя зоны
- `radius` — радиус сферы (в единицах фиксированной точки)
- `center_x/y/z` — центр сферы; если все 0, центр подбирается автоматически

**Ограничения:**
- Зона не должна пересекаться с зеркальным ядром
- Имя должно быть уникальным

---

### `orbital_write(payload_hex text, password_hash bytea, zone_names text) → bytea`

Записывает цепочку данных. Payload разбивается на блоки по целевым зонам. Каждый блок сохраняется в отдельную `Data_Cell`. Ячейки соединяются ray-переходами.

```sql
SELECT orbital_write(
    '75736572406578616d706c652e636f6d,313030302e3030',
    'password_hash_32_bytes!!!!!!',
    'login,balance'
);
```

**Параметры:**
- `payload_hex` — hex-закодированные payload'ы, разделённые запятыми
- `password_hash` — хеш пароля (32 байта) для Argon2id KDF
- `zone_names` — имена целевых зон, разделённые запятыми

**Возвращает:** 56-байтовый токен доступа (32 байта seed + 24 байта замаскированной стартовой координаты)

**Протокол:**
1. Первая зона: поиск свободной стартовой координаты
2. Probe Casting (512 лучей) → нахождение пути к следующей зоне
3. Crystallization → вычисление 3D-адреса следующей ячейки
4. Сохранение `Data_Cell` в `orbital_kv_store`
5. Повтор для каждого блока
6. Последний блок: `Next_Ray_Angle = NULL`
7. Возврат токена

---

### `orbital_read(token bytea, password_hash bytea) → TABLE(payload bytea)`

Читает цепочку данных по токену и паролю.

```sql
SELECT * FROM orbital_read(token, 'password_hash_32_bytes!!!!!!');
```

**Параметры:**
- `token` — 56-байтовый токен из `orbital_write`
- `password_hash` — тот же хеш пароля, что использовался при записи

**Возвращает:** таблицу с payload'ами в порядке цепочки

**Протокол:**
1. Деобфускация стартовой координаты (XOR-маска)
2. Чтение ячейки из `orbital_kv_store`
3. Извлечение `Next_Ray_Angle` и `Next_Zone_Name`
4. Probe Casting → Crystallization → следующая ячейка
5. Повтор до `Next_Ray_Angle = NULL`
6. Склейка и возврат данных

**Безопасность:** Неверный пароль даёт математически корректную, но физически пустую координату → `AccessDenied` (Anti-Gradient Shield).

---

## Полный пример

```sql
-- 1. Создать расширение
CREATE EXTENSION orbitaldb;

-- 2. Инициализировать пространство
SELECT orbital_init(6, 12345);

-- 3. Создать зоны (логические колонки)
SELECT orbital_create_zone('login',    400, 0, 0, 0);
SELECT orbital_create_zone('balance',  400, 0, 0, 0);
SELECT orbital_create_zone('settings', 400, 0, 0, 0);

-- 4. Записать цепочку данных
--    payloads:  "user@example.com" → "1000.00" → "theme=dark"
--    hex:      75736572406578616d706c652e636f6d
--             313030302e3030
--             7468656d653d6461726b
SELECT orbital_write(
    '75736572406578616d706c652e636f6d,313030302e3030,7468656d653d6461726b',
    'password_hash_32_bytes!!!!!!',
    'login,balance,settings'
);
-- ↑ возвращает 56-байтовый токен, сохраните его

-- 5. Прочитать цепочку (используйте полученный токен)
SELECT * FROM orbital_read(
    '\x...56 байт токена...',
    'password_hash_32_bytes!!!!!!'
);
-- ↑ возвращает:  user@example.com
--                1000.00
--                theme=dark
```

---

## Как это работает (глубоко)

### §1 — Fixed-Point Math (`fixed_math.rs`)

Все вычисления используют `I32F32` (32 бита целой + 32 бита дробной части в i64). Числа с плавающей запятой (`f32`/`f64`) запрещены — только фиксированная точка и `cordic` для тригонометрии. Это гарантирует побитовую идентичность на любых архитектурах (x86, ARM).

### §2 — Ray-Sphere Intersection (`ray_tracer.rs`)

Пересечение луча и сферы решается через квадратное уравнение:
```
Δ = (D·(O-C))² - |O-C|² + R²
```
Где `Δ > 0` → два корня. Выбирается наименьший положительный.

При отражении от зеркала нормаль в точке удара `N` зеркально отражает направление:
```
D_new = D - 2(D·N)N
```

### §3 — Probe Casting (`probe_cast.rs`)

При записи: из текущей координаты генерируется 512 пробных направлений (равномерно по сфере, ChaCha20-детерминизм). Каждый луч трассируется параллельно (`rayon`) через зеркальный лабиринт до попадания в целевую зону или `MAX_BOUNCES` (15).

Выбирается луч с минимальным числом отскоков. Его направление сохраняется как `Next_Ray_Angle` в ячейке-источнике.

### §4 — Crystallization (`crystallization.rs`)

Определяет 3D-координату для записи внутри целевой сферы:

- **Rule A (Свободный путь):** Если траектория луча свободна — новая ячейка на противоположной внутренней границе сферы
- **Rule B (Конденсация):** Если на пути есть существующая ячейка — остановка на расстоянии `CRYSTALLIZATION_EPSILON` перед ней

При переполнении зоны автоматически создаётся сфера-сателлит (шардинг).

### §5 — Криптография (`crypto.rs`)

- **KDF:** `Argon2id` — 32-байтовый seed из пароля
- **Маскировка:** `SHA-256(seed + salt)` → XOR с 3D-координатой
- **Anti-Gradient Shield:** Деобфускация не валидирует пароль — неверный пароль даёт валидную, но пустую координату. Ошибка `AccessDenied` возникает только при чтении пустой ячейки, что скрывает правильный путь от атакующего.

---

## Структура проекта

```
orbitaldb/
├── .cargo/config.toml       # macOS linker flags для pgrx
├── orbitaldb.control        # Метаданные PG extension
├── Cargo.toml               # Rust-зависимости
├── README.md                # Этот файл
├── AGENTS.md                # Памятка для ИИ-агента
├── techtask.md              # Полное техзадание (94 строки)
├── LICENSE                  # MIT
└── src/
    ├── lib.rs               # Точка входа: 4 SQL-функции
    ├── license.rs           # Всегда PRO (открытый код)
    ├── storage.rs           # SPI: orbital_kv_store, orbital_meta
    ├── fixed_math.rs        # I32F32, Vec3, SphericalAngle, Ray
    ├── geometry.rs          # SphereMirror, SphereData, DataCell
    ├── geometry_lifecycle.rs# init_space, create_zone, сателлиты
    ├── ray_tracer.rs        # Ray-Sphere intersection, отражение
    ├── probe_cast.rs        # 512 лучей, параллельный поиск
    ├── crystallization.rs   # Rule A/B, alloc start point
    ├── pipeline.rs          # Write/Read chain, GC
    ├── crypto.rs            # Argon2id, XOR-маскировка
    └── error.rs             # OrbitalError
└── tests/
    └── integration_test.rs  # 3 интеграционных теста
```

---

## Зависимости

| Крейт | Версия | Назначение |
|-------|--------|------------|
| `pgrx` | 0.12.9 | Фреймворк для PG-расширений на Rust |
| `fixed` | 1.28.0 | I32F32 фиксированная точка |
| `cordic` | 0.1 | Тригонометрия (sin/cos/acos/atan2/sqrt) |
| `argon2` | 0.5 | Argon2id KDF |
| `sha2` | 0.10 | SHA-256 для масок |
| `hex` | 0.4 | Hex-кодирование |
| `rand` | 0.8 | CSPRNG |
| `rand_chacha` | 0.3 | Детерминированный ChaCha20 |
| `rayon` | 1.10 | Параллельные вычисления |
| `serde` | 1.0 | Сериализация |
| `bincode` | 1.3 | Бинарный формат |
| `thiserror` | 1.0 | Ошибки |

---

## Лицензия

MIT — делайте что хотите. См. [LICENSE](LICENSE).

---

**OrbitalDB** — исследование на стыке геометрии, криптографии и управления данными. Не пытайтесь использовать это вместо PostgreSQL — используйте *вместе* с ним.
