//! Domain toko dan otorisasi keanggotaan toko (AXUM-07).
//!
//! `store_members` adalah satu-satunya sumber otoritatif untuk role toko
//! (`owner`/`staff`); kolom legacy `users.store_id`/`users.role` tidak dipakai.

pub mod dto;
pub mod model;
pub mod postgres;
pub mod repository;
pub mod service;

pub use dto::{
    StoreDetailResponse, StoreEnvelope, StoreMembershipResponse, StoreResponse, UpdateStoreRequest,
};
pub use model::Store;
pub use postgres::{PostgresStoreMembershipRepository, PostgresStoreRepository};
pub use repository::{
    InMemoryStoreMembershipRepository, InMemoryStoreRepository, StoreMembershipRepository,
    StoreRepository, StoreRepositoryError, StoreRepositoryFuture,
};
pub use service::{StoreAction, authorize_store_member, get_store, role_allows, update_store};
