-- 0005_refresh_sessions.sql
-- AXUM-06: menyediakan tabel refresh session di database repo agar perilakunya
-- sama dengan baseline Supabase (yang sudah memiliki tabel ini).
--
-- `IF NOT EXISTS` dipakai supaya migrasi aman diterapkan pada Supabase yang
-- tabelnya sudah ada; bentuk kolom/constraint mengikuti baseline tersebut.

BEGIN;

CREATE TABLE IF NOT EXISTS refresh_sessions (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash  char(64) NOT NULL,
    expires_at  timestamptz NOT NULL,
    revoked_at  timestamptz,
    created_at  timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT refresh_sessions_token_hash_key UNIQUE (token_hash)
);

CREATE INDEX IF NOT EXISTS idx_refresh_sessions_user_id
    ON refresh_sessions (user_id);

CREATE INDEX IF NOT EXISTS idx_refresh_sessions_expires_at
    ON refresh_sessions (expires_at);

CREATE INDEX IF NOT EXISTS idx_refresh_sessions_active
    ON refresh_sessions (user_id, expires_at)
    WHERE revoked_at IS NULL;

COMMIT;
