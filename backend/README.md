# Backend TechLeague

Backend Rust (edition 2024, `#![forbid(unsafe_code)]`) dengan HTTP server Axum dan PostgreSQL 13+.
Seluruh endpoint dan kontrak API v1 ada di `docs/api.md`.

## Konfigurasi environment

Salin `.env.example` di root repo menjadi `.env`, lalu isi nilainya. File `.env` sudah di-gitignore;
jangan commit kredensial atau secret.

| Variable | Wajib | Default | Keterangan |
| --- | --- | --- | --- |
| `DATABASE_URL` | ya | – | URL PostgreSQL, mis. `postgres://user:pass@host:5432/db`. Pool SQLx membutuhkan format URL (bukan `key=value` libpq). Kredensial tidak pernah dicetak ke log/error. |
| `DATABASE_SSL_ROOT_CERT` | wajib untuk pool SQLx / koneksi TLS | – | Path sertifikat CA root database, mis. `cert/prod-ca-2021.crt`. Path relatif dicari dari working directory lalu folder `backend/` (`CARGO_MANIFEST_DIR`). |
| `DATABASE_POOL_SIZE` | tidak | `8` | Jumlah maksimum koneksi pool (1–64). |
| `DATABASE_ACQUIRE_TIMEOUT_MS` | tidak | `5000` | Batas waktu menunggu koneksi dari pool (100–120000 ms). |
| `JWT_SECRET` | ya | – | Secret JWT minimal 32 byte; jangan pakai nilai contoh. |
| `HOST` / `PORT` | tidak | `127.0.0.1` / `8080` | Alamat bind server HTTP. |
| `ALLOWED_ORIGINS` | tidak | `http://localhost:5173,http://127.0.0.1:5173` | Origin CORS dev, dipisah koma; tanpa wildcard/path. |
| `JWT_TTL_HOURS` | tidak | `720` | Masa berlaku JWT (jam). |
| `HTTP_MAX_CONNECTIONS` / `HTTP_QUEUE_SIZE` | tidak | `64` / `64` | Batas koneksi/antrean server HTTP. |
| `AUTH_RATE_LIMIT_MAX` / `AUTH_RATE_LIMIT_WINDOW_SECS` | tidak | `10` / `60` | Rate limit endpoint auth per IP. |
| `LOG_LEVEL` | tidak | `info` | `error` \| `warn` \| `info` \| `debug`. |
| `TEST_DATABASE_URL` | tidak (test) | – | Database khusus test integrasi; jangan arahkan test destruktif ke produksi. |
| `TEST_DATABASE_SSL_ROOT_CERT` | tidak (test) | – | CA root untuk server database test yang dipakai `tests/sqlx_pool.rs`. |

Detail tambahan ada di komentar `.env.example`.

## TLS database (AXUM-05)

Modul `backend/src/db/sqlx_pool.rs` menyediakan pool `sqlx::PgPool` asinkron dengan aturan keamanan:

- TLS selalu aktif; mode koneksi dipaksa `VerifyFull` (enkripsi + verifikasi rantai sertifikat
  terhadap CA + verifikasi hostname) memakai rustls.
- Tidak ada fallback otomatis ke koneksi tanpa TLS. URL dengan `sslmode=disable` ditolak.
- Sertifikat CA dibaca dari `DATABASE_SSL_ROOT_CERT`; file harus ada dan berisi blok PEM
  `CERTIFICATE` yang valid. Jika tidak, koneksi gagal dengan error eksplisit.
- Error koneksi/pool disanitasi: `DATABASE_URL` dan password tidak pernah muncul di pesan error
  atau output `Debug`.
- Untuk Supabase Session Pooler (port 5432), set `DATABASE_SSL_ROOT_CERT=cert/prod-ca-2021.crt`.
  File `backend/cert/` bersifat lokal (gitignored), jadi sediakan CA tersebut di environment
  yang menjalankan backend. Jangan mengganti target koneksi ke Direct Connection/Transaction Pooler.

Contoh pemakaian modul (belum diintegrasikan ke `AppState`; itu scope AXUM-06):

```rust
use tech_league_backend::config::Config;
use tech_league_backend::db::sqlx_pool::{SqlxPool, SqlxPoolConfig};

let config = Config::from_env()?;
let pool_config = SqlxPoolConfig::from_config(&config)?; // DATABASE_SSL_ROOT_CERT wajib
let pool = SqlxPool::connect(pool_config).await?;
pool.health_check().await?; // menjalankan SELECT 1 melalui pool
```

`SqlxPool` belum di-wire ke `AppState`, repository user, atau route mana pun (AXUM-05 out of scope);
server utama masih memakai lapisan `postgres` sinkron yang sudah ada.

## Menjalankan backend

```sh
cp .env.example .env   # isi nilai; jangan commit .env
cd backend
cargo run --bin migrate
cargo run
```

`cargo run` memeriksa koneksi dan kesiapan skema lewat `DATABASE_URL` + `DATABASE_SSL_ROOT_CERT`,
lalu menjalankan server Axum (`GET /health` mengembalikan `{"status":"ok"}` tanpa mengubah kontrak).
Untuk database kosong, terapkan migrasi lebih dahulu (lihat `backend/migrations/README.md`).

## Menjalankan test

Unit test (offline, tanpa database):

```sh
cd backend
cargo test --offline --lib db::sqlx_pool
```

Integration test pool SQLx (`tests/sqlx_pool.rs`) membutuhkan database test yang mendukung TLS
beserta CA root yang menandatangani sertifikat server test:

```sh
cd backend
TEST_DATABASE_URL='postgres://user:pass@db-test.internal:5432/techleague_test' \
TEST_DATABASE_SSL_ROOT_CERT='/path/ke/ca-test.crt' \
cargo test --offline --test sqlx_pool
```

Test tersebut hanya menjalankan `SELECT 1`, memeriksa acquire timeout, dan memastikan CA yang tidak
dipercaya/koneksi TLS tidak valid ditolak dengan aman; tidak ada operasi destruktif. Bila
`TEST_DATABASE_URL` atau `TEST_DATABASE_SSL_ROOT_CERT` tidak di-set, test database dilewati.
Test integrasi lama tetap memakai `TEST_DATABASE_URL` saja.

Verifikasi lengkap:

```sh
cd backend
cargo fmt --check
cargo test --offline
cargo build --offline
cargo clippy --all-targets --offline -- -D warnings
```

Catatan: Clippy saat ini masih gagal pada 2 lint legacy `too_many_arguments`
(`src/domain/qc/service.rs`, `src/domain/sales/service.rs`) yang berada di luar scope AXUM-05.
