//! Domain penjualan/pesanan: state machine dan service transaksional.

pub mod service;
pub mod state;

pub use service::{NewOrder, NewOrderItem, UpdateOrder};
pub use state::{
    allowed_payment_transition, allowed_status_transition, is_valid_order_status,
    is_valid_payment_status, ORDER_STATUSES, PAYMENT_STATUSES,
};
