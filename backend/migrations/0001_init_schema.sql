-- 0001_init_schema.sql
-- Skema awal TechLeague untuk PostgreSQL 13+ (gen_random_uuid() bawaan).
-- Terapkan dengan: psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f backend/migrations/0001_init_schema.sql
-- Jangan ubah file migrasi yang sudah pernah diterapkan; buat file migrasi baru.

BEGIN;

CREATE FUNCTION set_updated_at() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$;

-- ============================================================
-- Toko, kategori, pengguna, sesi
-- ============================================================

CREATE TABLE store_categories (
    id          smallint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    code        text NOT NULL UNIQUE,
    name        text NOT NULL UNIQUE,
    sort_order  smallint NOT NULL UNIQUE
);

CREATE TABLE stores (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name         text NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 120),
    category_id  smallint NOT NULL REFERENCES store_categories (id) ON DELETE RESTRICT,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE users (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    store_id       uuid NOT NULL REFERENCES stores (id) ON DELETE RESTRICT,
    full_name      text NOT NULL CHECK (char_length(btrim(full_name)) BETWEEN 1 AND 120),
    email          text NOT NULL CHECK (
                       char_length(email) BETWEEN 3 AND 254
                       AND position('@' in email) > 1
                       AND position('@' in email) < char_length(email)
                   ),
    username       text CHECK (username IS NULL OR username ~ '^[a-z0-9][a-z0-9_.-]{2,31}$'),
    password_hash  text NOT NULL CHECK (char_length(password_hash) > 0),
    role           text NOT NULL DEFAULT 'owner' CHECK (role IN ('owner', 'staff')),
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX users_email_lower_key ON users (lower(email));
CREATE UNIQUE INDEX users_username_key ON users (username) WHERE username IS NOT NULL;
CREATE INDEX users_store_id_idx ON users (store_id);

CREATE TABLE user_sessions (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash  text NOT NULL UNIQUE CHECK (char_length(token_hash) > 0),
    expires_at  timestamptz NOT NULL,
    revoked_at  timestamptz,
    created_at  timestamptz NOT NULL DEFAULT now(),
    CHECK (expires_at > created_at)
);

CREATE INDEX user_sessions_user_id_idx ON user_sessions (user_id);
CREATE INDEX user_sessions_expires_at_idx ON user_sessions (expires_at);

-- ============================================================
-- Produk & inventori
-- ============================================================

CREATE TABLE products (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    store_id     uuid NOT NULL REFERENCES stores (id) ON DELETE RESTRICT,
    sku          text NOT NULL CHECK (sku ~ '^[A-Z0-9][A-Z0-9._-]{1,39}$'),
    name         text NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 160),
    description  text,
    price        bigint NOT NULL DEFAULT 0 CHECK (price >= 0), -- rupiah (integer)
    is_active    boolean NOT NULL DEFAULT true,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (store_id, sku)
);

CREATE INDEX products_store_id_idx ON products (store_id);
CREATE INDEX products_store_active_idx ON products (store_id, is_active);

CREATE TABLE inventory (
    product_id     uuid PRIMARY KEY REFERENCES products (id) ON DELETE RESTRICT,
    quantity       integer NOT NULL DEFAULT 0 CHECK (quantity >= 0),
    reorder_level  integer NOT NULL DEFAULT 0 CHECK (reorder_level >= 0),
    updated_at     timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE stock_movements (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    product_id      uuid NOT NULL REFERENCES products (id) ON DELETE RESTRICT,
    delta           integer NOT NULL CHECK (delta <> 0),
    reason          text NOT NULL CHECK (reason IN ('inbound', 'outbound', 'sale', 'return', 'adjustment', 'other')),
    reference_type  text CHECK (reference_type IS NULL OR reference_type IN ('order', 'qc_inspection', 'manual')),
    reference_id    uuid,
    note            text,
    created_by      uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    CHECK ((reference_type IS NULL) = (reference_id IS NULL))
);

CREATE INDEX stock_movements_product_created_idx ON stock_movements (product_id, created_at DESC);

-- ============================================================
-- Pesanan
-- ============================================================

CREATE TABLE orders (
    id                uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    store_id          uuid NOT NULL REFERENCES stores (id) ON DELETE RESTRICT,
    order_number      text NOT NULL CHECK (order_number ~ '^[A-Z0-9][A-Z0-9-]{2,39}$'),
    customer_name     text NOT NULL CHECK (char_length(btrim(customer_name)) BETWEEN 1 AND 120),
    customer_phone    text CHECK (customer_phone IS NULL OR char_length(btrim(customer_phone)) BETWEEN 5 AND 30),
    customer_address  text,
    status            text NOT NULL DEFAULT 'pending' CHECK (
                          status IN ('pending', 'waiting_qc', 'processing', 'shipped', 'completed', 'cancelled')
                      ),
    payment_status    text NOT NULL DEFAULT 'unpaid' CHECK (payment_status IN ('unpaid', 'paid', 'refunded')),
    total_amount      bigint NOT NULL DEFAULT 0 CHECK (total_amount >= 0),
    notes             text,
    paid_at           timestamptz,
    created_at        timestamptz NOT NULL DEFAULT now(),
    updated_at        timestamptz NOT NULL DEFAULT now(),
    UNIQUE (store_id, order_number),
    CHECK (payment_status = 'unpaid' OR paid_at IS NOT NULL)
);

CREATE INDEX orders_store_status_idx ON orders (store_id, status);
CREATE INDEX orders_store_paid_at_idx ON orders (store_id, paid_at);
CREATE INDEX orders_store_created_at_idx ON orders (store_id, created_at DESC);

CREATE TABLE order_items (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    order_id    uuid NOT NULL REFERENCES orders (id) ON DELETE CASCADE,
    product_id  uuid NOT NULL REFERENCES products (id) ON DELETE RESTRICT,
    quantity    integer NOT NULL CHECK (quantity > 0),
    unit_price  bigint NOT NULL CHECK (unit_price >= 0),
    line_total  bigint GENERATED ALWAYS AS (quantity::bigint * unit_price) STORED,
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX order_items_order_id_idx ON order_items (order_id);
CREATE INDEX order_items_product_id_idx ON order_items (product_id);

-- ============================================================
-- SOP QC & inspeksi QC
-- ============================================================

CREATE TABLE qc_sops (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    store_id     uuid NOT NULL REFERENCES stores (id) ON DELETE RESTRICT,
    product_id   uuid REFERENCES products (id) ON DELETE SET NULL,
    title        text NOT NULL CHECK (char_length(btrim(title)) BETWEEN 1 AND 160),
    description  text,
    is_active    boolean NOT NULL DEFAULT true,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX qc_sops_store_id_idx ON qc_sops (store_id);
CREATE INDEX qc_sops_product_id_idx ON qc_sops (product_id);

CREATE TABLE qc_sop_items (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    sop_id       uuid NOT NULL REFERENCES qc_sops (id) ON DELETE CASCADE,
    position     integer NOT NULL CHECK (position > 0),
    instruction  text NOT NULL CHECK (char_length(btrim(instruction)) BETWEEN 1 AND 500),
    UNIQUE (sop_id, position)
);

CREATE TABLE qc_inspections (
    id                      uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    store_id                uuid NOT NULL REFERENCES stores (id) ON DELETE RESTRICT,
    product_id              uuid NOT NULL REFERENCES products (id) ON DELETE RESTRICT,
    sop_id                  uuid NOT NULL REFERENCES qc_sops (id) ON DELETE RESTRICT,
    order_id                uuid REFERENCES orders (id) ON DELETE SET NULL,
    order_item_id           uuid REFERENCES order_items (id) ON DELETE SET NULL,
    previous_inspection_id  uuid REFERENCES qc_inspections (id) ON DELETE SET NULL,
    status                  text NOT NULL DEFAULT 'pending' CHECK (
                                status IN ('pending', 'in_progress', 'passed', 'failed')
                            ),
    notes                   text,
    inspected_by            uuid REFERENCES users (id) ON DELETE SET NULL,
    started_at              timestamptz,
    completed_at            timestamptz,
    created_at              timestamptz NOT NULL DEFAULT now(),
    updated_at              timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX qc_inspections_store_status_idx ON qc_inspections (store_id, status);
CREATE INDEX qc_inspections_product_created_idx ON qc_inspections (product_id, created_at DESC);
CREATE INDEX qc_inspections_order_id_idx ON qc_inspections (order_id);

-- Snapshot checklist saat inspeksi dibuat (tidak terpengaruh perubahan SOP di kemudian hari).
CREATE TABLE qc_inspection_checks (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    inspection_id  uuid NOT NULL REFERENCES qc_inspections (id) ON DELETE CASCADE,
    sop_item_id    uuid REFERENCES qc_sop_items (id) ON DELETE SET NULL,
    position       integer NOT NULL CHECK (position > 0),
    instruction    text NOT NULL CHECK (char_length(btrim(instruction)) BETWEEN 1 AND 500),
    passed         boolean,
    note           text,
    checked_at     timestamptz,
    UNIQUE (inspection_id, position),
    CHECK ((passed IS NULL) = (checked_at IS NULL))
);

CREATE INDEX qc_inspection_checks_inspection_id_idx ON qc_inspection_checks (inspection_id);

-- ============================================================
-- Trigger updated_at
-- ============================================================

CREATE TRIGGER stores_set_updated_at
    BEFORE UPDATE ON stores
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TRIGGER users_set_updated_at
    BEFORE UPDATE ON users
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TRIGGER products_set_updated_at
    BEFORE UPDATE ON products
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TRIGGER inventory_set_updated_at
    BEFORE UPDATE ON inventory
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TRIGGER orders_set_updated_at
    BEFORE UPDATE ON orders
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TRIGGER qc_sops_set_updated_at
    BEFORE UPDATE ON qc_sops
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TRIGGER qc_inspections_set_updated_at
    BEFORE UPDATE ON qc_inspections
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

COMMIT;
