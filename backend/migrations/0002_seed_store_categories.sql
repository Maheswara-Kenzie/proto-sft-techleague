-- 0002_seed_store_categories.sql
-- Data kategori toko sesuai frontend/src/data/categories.ts.
-- Terapkan dengan: psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f backend/migrations/0002_seed_store_categories.sql

BEGIN;

INSERT INTO store_categories (code, name, sort_order) VALUES
    ('fashion', 'Fashion', 1),
    ('elektronik', 'Elektronik', 2),
    ('makanan-minuman', 'Makanan & Minuman', 3),
    ('kecantikan', 'Kecantikan', 4),
    ('rumah-tangga', 'Rumah Tangga', 5),
    ('lainnya', 'Lainnya', 6)
ON CONFLICT (code) DO NOTHING;

COMMIT;
