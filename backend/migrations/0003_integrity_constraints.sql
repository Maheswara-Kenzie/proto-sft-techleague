-- 0003_integrity_constraints.sql
-- Memperkuat invariant lintas toko/relasi, batas panjang teks, dan indeks query.
-- File ini tidak mengubah data; pastikan data lama tidak melanggar invariant sebelum menerapkan.
-- Disarankan menerapkan lewat migration runner: `cargo run --bin migrate`.

BEGIN;

-- ============================================================
-- Trigger invariant lintas tabel/toko
-- ============================================================

CREATE FUNCTION enforce_order_item_store() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    order_store uuid;
    product_store uuid;
BEGIN
    SELECT store_id INTO order_store FROM orders WHERE id = NEW.order_id;
    IF order_store IS NULL THEN
        RAISE EXCEPTION USING ERRCODE = '23503', MESSAGE = 'order item merujuk pesanan yang tidak ada';
    END IF;

    SELECT store_id INTO product_store FROM products WHERE id = NEW.product_id;
    IF product_store IS NULL THEN
        RAISE EXCEPTION USING ERRCODE = '23503', MESSAGE = 'order item merujuk produk yang tidak ada';
    END IF;

    IF product_store IS DISTINCT FROM order_store THEN
        RAISE EXCEPTION USING ERRCODE = '23514',
            MESSAGE = 'order_items: produk dan pesanan harus berasal dari toko yang sama';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER order_items_store_integrity
    BEFORE INSERT OR UPDATE OF order_id, product_id ON order_items
    FOR EACH ROW EXECUTE FUNCTION enforce_order_item_store();

CREATE FUNCTION enforce_qc_sop_store() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    product_store uuid;
BEGIN
    IF NEW.product_id IS NOT NULL THEN
        SELECT store_id INTO product_store FROM products WHERE id = NEW.product_id;
        IF product_store IS NULL THEN
            RAISE EXCEPTION USING ERRCODE = '23503', MESSAGE = 'SOP QC merujuk produk yang tidak ada';
        END IF;
        IF product_store IS DISTINCT FROM NEW.store_id THEN
            RAISE EXCEPTION USING ERRCODE = '23514',
                MESSAGE = 'qc_sops: produk dan SOP harus berasal dari toko yang sama';
        END IF;
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER qc_sops_store_integrity
    BEFORE INSERT OR UPDATE OF store_id, product_id ON qc_sops
    FOR EACH ROW EXECUTE FUNCTION enforce_qc_sop_store();

CREATE FUNCTION enforce_qc_inspection_integrity() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    product_store uuid;
    sop_store uuid;
    sop_product uuid;
    order_store uuid;
    item_store uuid;
    item_product uuid;
    previous_store uuid;
    previous_product uuid;
    inspector_store uuid;
BEGIN
    SELECT store_id INTO product_store FROM products WHERE id = NEW.product_id;
    IF product_store IS NULL THEN
        RAISE EXCEPTION USING ERRCODE = '23503', MESSAGE = 'inspeksi QC merujuk produk yang tidak ada';
    END IF;
    IF product_store IS DISTINCT FROM NEW.store_id THEN
        RAISE EXCEPTION USING ERRCODE = '23514',
            MESSAGE = 'qc_inspections: produk dan inspeksi harus berasal dari toko yang sama';
    END IF;

    SELECT store_id, product_id INTO sop_store, sop_product
    FROM qc_sops WHERE id = NEW.sop_id;
    IF sop_store IS NULL THEN
        RAISE EXCEPTION USING ERRCODE = '23503', MESSAGE = 'inspeksi QC merujuk SOP yang tidak ada';
    END IF;
    IF sop_store IS DISTINCT FROM NEW.store_id THEN
        RAISE EXCEPTION USING ERRCODE = '23514',
            MESSAGE = 'qc_inspections: SOP dan inspeksi harus berasal dari toko yang sama';
    END IF;
    IF sop_product IS NOT NULL AND sop_product IS DISTINCT FROM NEW.product_id THEN
        RAISE EXCEPTION USING ERRCODE = '23514',
            MESSAGE = 'qc_inspections: SOP khusus produk tidak cocok dengan produk inspeksi';
    END IF;

    IF NEW.order_id IS NOT NULL THEN
        SELECT store_id INTO order_store FROM orders WHERE id = NEW.order_id;
        IF order_store IS NULL THEN
            RAISE EXCEPTION USING ERRCODE = '23503', MESSAGE = 'inspeksi QC merujuk pesanan yang tidak ada';
        END IF;
        IF order_store IS DISTINCT FROM NEW.store_id THEN
            RAISE EXCEPTION USING ERRCODE = '23514',
                MESSAGE = 'qc_inspections: pesanan dan inspeksi harus berasal dari toko yang sama';
        END IF;
    END IF;

    IF NEW.order_item_id IS NOT NULL THEN
        IF NEW.order_id IS NULL THEN
            RAISE EXCEPTION USING ERRCODE = '23514',
                MESSAGE = 'qc_inspections: order_item_id memerlukan order_id';
        END IF;
        SELECT o.store_id, oi.product_id INTO item_store, item_product
        FROM order_items oi
        JOIN orders o ON o.id = oi.order_id
        WHERE oi.id = NEW.order_item_id AND oi.order_id = NEW.order_id;
        IF item_store IS NULL THEN
            RAISE EXCEPTION USING ERRCODE = '23514',
                MESSAGE = 'qc_inspections: item pesanan tidak cocok dengan pesanan';
        END IF;
        IF item_store IS DISTINCT FROM NEW.store_id OR item_product IS DISTINCT FROM NEW.product_id THEN
            RAISE EXCEPTION USING ERRCODE = '23514',
                MESSAGE = 'qc_inspections: item pesanan harus sesuai toko dan produk inspeksi';
        END IF;
    END IF;

    IF NEW.previous_inspection_id IS NOT NULL THEN
        SELECT store_id, product_id INTO previous_store, previous_product
        FROM qc_inspections WHERE id = NEW.previous_inspection_id;
        IF previous_store IS NULL THEN
            RAISE EXCEPTION USING ERRCODE = '23503',
                MESSAGE = 'inspeksi QC merujuk inspeksi sebelumnya yang tidak ada';
        END IF;
        IF previous_store IS DISTINCT FROM NEW.store_id OR previous_product IS DISTINCT FROM NEW.product_id THEN
            RAISE EXCEPTION USING ERRCODE = '23514',
                MESSAGE = 'qc_inspections: inspeksi sebelumnya harus dari toko dan produk yang sama';
        END IF;
    END IF;

    IF NEW.inspected_by IS NOT NULL THEN
        SELECT store_id INTO inspector_store FROM users WHERE id = NEW.inspected_by;
        IF inspector_store IS NULL OR inspector_store IS DISTINCT FROM NEW.store_id THEN
            RAISE EXCEPTION USING ERRCODE = '23514',
                MESSAGE = 'qc_inspections: pemeriksa harus pengguna dari toko yang sama';
        END IF;
    END IF;

    RETURN NEW;
END;
$$;

CREATE TRIGGER qc_inspections_integrity
    BEFORE INSERT OR UPDATE OF store_id, product_id, sop_id, order_id, order_item_id,
        previous_inspection_id, inspected_by
    ON qc_inspections
    FOR EACH ROW EXECUTE FUNCTION enforce_qc_inspection_integrity();

CREATE FUNCTION enforce_stock_movement_integrity() RETURNS trigger
LANGUAGE plpgsql AS $$
DECLARE
    product_store uuid;
    actor_store uuid;
    reference_store uuid;
BEGIN
    SELECT store_id INTO product_store FROM products WHERE id = NEW.product_id;
    IF product_store IS NULL THEN
        RAISE EXCEPTION USING ERRCODE = '23503', MESSAGE = 'pergerakan stok merujuk produk yang tidak ada';
    END IF;

    IF NEW.created_by IS NOT NULL THEN
        SELECT store_id INTO actor_store FROM users WHERE id = NEW.created_by;
        IF actor_store IS NULL OR actor_store IS DISTINCT FROM product_store THEN
            RAISE EXCEPTION USING ERRCODE = '23514',
                MESSAGE = 'stock_movements: pembuat harus pengguna dari toko produk yang sama';
        END IF;
    END IF;

    IF NEW.reference_type = 'order' AND NEW.reference_id IS NOT NULL THEN
        SELECT store_id INTO reference_store FROM orders WHERE id = NEW.reference_id;
        IF reference_store IS NULL OR reference_store IS DISTINCT FROM product_store THEN
            RAISE EXCEPTION USING ERRCODE = '23514',
                MESSAGE = 'stock_movements: referensi pesanan harus berasal dari toko yang sama';
        END IF;
    ELSIF NEW.reference_type = 'qc_inspection' AND NEW.reference_id IS NOT NULL THEN
        SELECT store_id INTO reference_store FROM qc_inspections WHERE id = NEW.reference_id;
        IF reference_store IS NULL OR reference_store IS DISTINCT FROM product_store THEN
            RAISE EXCEPTION USING ERRCODE = '23514',
                MESSAGE = 'stock_movements: referensi inspeksi QC harus berasal dari toko yang sama';
        END IF;
    END IF;

    RETURN NEW;
END;
$$;

CREATE TRIGGER stock_movements_integrity
    BEFORE INSERT OR UPDATE OF product_id, created_by, reference_type, reference_id
    ON stock_movements
    FOR EACH ROW EXECUTE FUNCTION enforce_stock_movement_integrity();

-- ============================================================
-- Batas panjang teks bebas (kontrak API)
-- ============================================================

ALTER TABLE products
    ADD CONSTRAINT products_description_length
    CHECK (description IS NULL OR char_length(description) <= 2000);

ALTER TABLE stock_movements
    ADD CONSTRAINT stock_movements_note_length
    CHECK (note IS NULL OR char_length(note) <= 1000);

ALTER TABLE orders
    ADD CONSTRAINT orders_customer_address_length
    CHECK (customer_address IS NULL OR char_length(customer_address) <= 500);

ALTER TABLE orders
    ADD CONSTRAINT orders_notes_length
    CHECK (notes IS NULL OR char_length(notes) <= 1000);

ALTER TABLE qc_sops
    ADD CONSTRAINT qc_sops_description_length
    CHECK (description IS NULL OR char_length(description) <= 2000);

ALTER TABLE qc_inspections
    ADD CONSTRAINT qc_inspections_notes_length
    CHECK (notes IS NULL OR char_length(notes) <= 2000);

ALTER TABLE qc_inspection_checks
    ADD CONSTRAINT qc_inspection_checks_note_length
    CHECK (note IS NULL OR char_length(note) <= 1000);

-- ============================================================
-- Indeks untuk pola query yang dipakai aplikasi
-- ============================================================

CREATE INDEX qc_inspections_previous_idx
    ON qc_inspections (previous_inspection_id)
    WHERE previous_inspection_id IS NOT NULL;

CREATE INDEX qc_inspections_order_item_idx
    ON qc_inspections (order_item_id)
    WHERE order_item_id IS NOT NULL;

CREATE INDEX stock_movements_reference_idx
    ON stock_movements (reference_type, reference_id)
    WHERE reference_id IS NOT NULL;

CREATE INDEX stock_movements_created_by_idx
    ON stock_movements (created_by)
    WHERE created_by IS NOT NULL;

CREATE INDEX orders_store_paid_idx
    ON orders (store_id, paid_at)
    WHERE payment_status = 'paid';

COMMIT;
