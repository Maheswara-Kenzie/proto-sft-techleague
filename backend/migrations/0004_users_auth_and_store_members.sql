-- 0004_users_auth_and_store_members.sql
-- AXUM-04: memisahkan platform role dari store role, menyiapkan store_members,
-- dan mengarahkan ulang FK refresh_sessions ke tabel users baru.
--
-- Prasyarat khusus Supabase: tabel public.users lama (kolom `name`) harus sudah
-- di-rename ke public.users_supabase_legacy beserta constraint-nya. Langkah
-- satu kali itu didokumentasikan di backend/migrations/README.md dan tidak
-- dijalankan oleh runner karena 0001 membuat tabel users baru.

BEGIN;

-- Users: platform role dan status akun. `store_id` legacy dipertahankan agar
-- implementasi lama tetap berjalan, tetapi dibuat nullable; otoritas store
-- role yang baru berada di store_members.
ALTER TABLE users
    ADD COLUMN platform_role text NOT NULL DEFAULT 'user',
    ADD COLUMN is_active boolean NOT NULL DEFAULT true;

ALTER TABLE users
    ADD CONSTRAINT users_platform_role_check
    CHECK (platform_role IN ('user', 'admin'));

ALTER TABLE users
    ALTER COLUMN store_id DROP NOT NULL;

-- Store membership: sumber otoritas owner/staff per toko.
CREATE TABLE store_members (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    store_id    uuid NOT NULL REFERENCES stores (id) ON DELETE RESTRICT,
    role        text NOT NULL CHECK (role IN ('owner', 'staff')),
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT store_members_user_store_key UNIQUE (user_id, store_id)
);

CREATE INDEX store_members_store_id_idx ON store_members (store_id);

CREATE TRIGGER store_members_set_updated_at
    BEFORE UPDATE ON store_members
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Backfill hanya dari relasi legacy yang eksplisit (users.store_id + role).
INSERT INTO store_members (user_id, store_id, role)
SELECT id, store_id, role
FROM users
WHERE store_id IS NOT NULL
ON CONFLICT (user_id, store_id) DO NOTHING;

-- `refresh_sessions` berasal dari baseline Supabase, bukan migrasi repo. Jika
-- tabel itu ada, FK-nya harus menunjuk users baru; hentikan migrasi bila ada
-- user_id yatim agar tidak ada relasi yang dibuat berdasarkan asumsi.
DO $$
BEGIN
    IF to_regclass('public.refresh_sessions') IS NOT NULL THEN
        IF EXISTS (
            SELECT 1
            FROM refresh_sessions rs
            LEFT JOIN users u ON u.id = rs.user_id
            WHERE u.id IS NULL
        ) THEN
            RAISE EXCEPTION 'refresh_sessions memiliki user_id yang tidak ada di users; migrasi dihentikan';
        END IF;

        ALTER TABLE refresh_sessions
            DROP CONSTRAINT IF EXISTS refresh_sessions_user_id_fkey;

        ALTER TABLE refresh_sessions
            ADD CONSTRAINT refresh_sessions_user_id_fkey
            FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE;
    END IF;
END;
$$;

COMMIT;
