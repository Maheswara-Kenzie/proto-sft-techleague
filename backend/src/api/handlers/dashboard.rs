//! Endpoint dashboard: statistik ringkas dan daftar todo.

use postgres::Client;
use serde_json::{Value, json};

use crate::api::error::ApiError;
use crate::api::handlers::AuthContext;
use crate::api::http::Response;
use crate::api::util::{row_i64, row_opt_string, row_string};

pub fn dashboard(client: &mut Client, auth: &AuthContext) -> Result<Response, ApiError> {
    let stats = client
        .query_one(
            "SELECT
                (SELECT count(*) FROM products
                 WHERE store_id = $1::text::uuid AND is_active)::bigint AS total_products,
                (SELECT coalesce(sum(i.quantity), 0)
                 FROM inventory i
                 JOIN products p ON p.id = i.product_id
                 WHERE p.store_id = $1::text::uuid AND p.is_active)::bigint AS total_stock,
                (SELECT count(*) FROM orders
                 WHERE store_id = $1::text::uuid
                   AND status NOT IN ('completed', 'cancelled'))::bigint AS active_orders,
                (SELECT coalesce(sum(total_amount), 0)
                 FROM orders
                 WHERE store_id = $1::text::uuid
                   AND payment_status = 'paid'
                   AND (paid_at AT TIME ZONE 'Asia/Jakarta')::date
                       = (now() AT TIME ZONE 'Asia/Jakarta')::date)::bigint AS revenue_today",
            &[&auth.store_id],
        )
        .map_err(ApiError::db)?;

    let mut todos: Vec<Value> = Vec::new();

    let failed_rows = client
        .query(
            "WITH latest AS (
                SELECT DISTINCT ON (qi.product_id)
                       qi.id, qi.product_id, qi.status, qi.notes, qi.created_at
                FROM qc_inspections qi
                WHERE qi.store_id = $1::text::uuid
                ORDER BY qi.product_id, qi.created_at DESC, qi.id DESC
             )
             SELECT p.id::text AS product_id, p.sku, p.name, latest.notes
             FROM latest
             JOIN products p ON p.id = latest.product_id
             WHERE p.store_id = $1::text::uuid
               AND latest.status = 'failed'
               AND NOT EXISTS (
                   SELECT 1 FROM qc_inspections follow_up
                   WHERE follow_up.previous_inspection_id = latest.id
               )
             ORDER BY latest.created_at DESC, latest.id DESC
             LIMIT 20",
            &[&auth.store_id],
        )
        .map_err(ApiError::db)?;
    for row in &failed_rows {
        if todos.len() >= 20 {
            break;
        }
        let sku = row_string(row, "sku")?;
        let notes = row_opt_string(row, "notes")?;
        let detail = match notes {
            Some(notes) if !notes.trim().is_empty() => format!("{sku} · {}", notes.trim()),
            _ => format!("{sku} · Inspeksi QC gagal"),
        };
        todos.push(json!({
            "type": "qc_failed",
            "referenceType": "product",
            "referenceId": row_string(row, "product_id")?,
            "code": sku,
            "title": row_string(row, "name")?,
            "detail": detail,
        }));
    }

    let reinspection_rows = client
        .query(
            "WITH latest AS (
                SELECT DISTINCT ON (qi.product_id)
                       qi.id, qi.product_id, qi.status, qi.previous_inspection_id, qi.created_at
                FROM qc_inspections qi
                WHERE qi.store_id = $1::text::uuid
                ORDER BY qi.product_id, qi.created_at DESC, qi.id DESC
             )
             SELECT p.id::text AS product_id, p.sku, p.name
             FROM latest
             JOIN products p ON p.id = latest.product_id
             WHERE p.store_id = $1::text::uuid
               AND latest.status IN ('pending', 'in_progress')
               AND latest.previous_inspection_id IS NOT NULL
             ORDER BY latest.created_at DESC, latest.id DESC
             LIMIT 20",
            &[&auth.store_id],
        )
        .map_err(ApiError::db)?;
    for row in &reinspection_rows {
        if todos.len() >= 20 {
            break;
        }
        let sku = row_string(row, "sku")?;
        todos.push(json!({
            "type": "qc_reinspection",
            "referenceType": "product",
            "referenceId": row_string(row, "product_id")?,
            "code": sku,
            "title": row_string(row, "name")?,
            "detail": format!("{sku} · perlu diperiksa ulang"),
        }));
    }

    let waiting_qc_rows = client
        .query(
            "SELECT o.id::text AS id, o.order_number,
                    coalesce(sum(oi.quantity), 0)::bigint AS item_count
             FROM orders o
             LEFT JOIN order_items oi ON oi.order_id = o.id
             WHERE o.store_id = $1::text::uuid AND o.status = 'waiting_qc'
             GROUP BY o.id, o.order_number, o.created_at
             ORDER BY o.created_at DESC, o.id DESC
             LIMIT 20",
            &[&auth.store_id],
        )
        .map_err(ApiError::db)?;
    for row in &waiting_qc_rows {
        if todos.len() >= 20 {
            break;
        }
        let order_number = row_string(row, "order_number")?;
        let item_count = row_i64(row, "item_count")?;
        todos.push(json!({
            "type": "order_waiting_qc",
            "referenceType": "order",
            "referenceId": row_string(row, "id")?,
            "code": order_number,
            "title": format!("Pesanan #{order_number}"),
            "detail": format!("{item_count} item · menunggu pemeriksaan QC"),
        }));
    }

    let pending_order_rows = client
        .query(
            "SELECT o.id::text AS id, o.order_number,
                    coalesce(sum(oi.quantity), 0)::bigint AS item_count
             FROM orders o
             LEFT JOIN order_items oi ON oi.order_id = o.id
             WHERE o.store_id = $1::text::uuid AND o.status = 'pending'
             GROUP BY o.id, o.order_number, o.created_at
             ORDER BY o.created_at DESC, o.id DESC
             LIMIT 20",
            &[&auth.store_id],
        )
        .map_err(ApiError::db)?;
    for row in &pending_order_rows {
        if todos.len() >= 20 {
            break;
        }
        let order_number = row_string(row, "order_number")?;
        let item_count = row_i64(row, "item_count")?;
        todos.push(json!({
            "type": "order_not_processed",
            "referenceType": "order",
            "referenceId": row_string(row, "id")?,
            "code": order_number,
            "title": format!("Pesanan #{order_number}"),
            "detail": format!("{item_count} item · belum mulai diproses"),
        }));
    }

    Ok(Response::json(
        200,
        json!({
            "stats": {
                "totalProducts": row_i64(&stats, "total_products")?,
                "totalStock": row_i64(&stats, "total_stock")?,
                "activeOrders": row_i64(&stats, "active_orders")?,
                "revenueToday": row_i64(&stats, "revenue_today")?,
            },
            "todos": todos,
        }),
    ))
}
