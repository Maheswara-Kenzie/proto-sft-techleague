# Migrasi PostgreSQL

Skema PostgreSQL untuk backend TechLeague (`docs/api.md`). Target: PostgreSQL 13+.

## File
- `0001_init_schema.sql` — tabel: `store_categories`, `stores`, `users`, `user_sessions`, `products`, `inventory`, `stock_movements`, `orders`, `order_items`, `qc_sops`, `qc_sop_items`, `qc_inspections`, `qc_inspection_checks`; indeks, constraint, trigger `updated_at`.
- `0002_seed_store_categories.sql` — seed 6 kategori toko sesuai `frontend/src/data/categories.ts`.

## Menerapkan
Jalankan berurutan dari root proyek (atau path absolut file):

```sh
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f backend/migrations/0001_init_schema.sql
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f backend/migrations/0002_seed_store_categories.sql
```

Di dalam transaksi (`BEGIN`/`COMMIT`) per file; jika gagal, tidak ada yang tersimpan sebagian.

## Aturan
- File migrasi yang sudah diterapkan **jangan diubah**. Perubahan skema = file baru bernomor urut (`0003_...sql`).
- Semua perubahan skema lewat migrasi SQL; tidak ada ORM.
- Waktu disimpan sebagai `timestamptz`; uang sebagai `bigint` rupiah (tanpa desimal); ID sebagai `uuid` (`gen_random_uuid()`).
