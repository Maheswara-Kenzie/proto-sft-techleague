//! Domain QC: state machine inspeksi dan service SOP/inspeksi.

pub mod service;
pub mod state;

pub use service::{CheckUpdate, NewInspection, NewSop, UpdateInspection, UpdateSop};
pub use state::INSPECTION_STATUSES;
