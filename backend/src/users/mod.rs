//! Domain pengelolaan pengguna (AuthZ administratif, tanpa SQL pada AXUM-03).

pub mod dto;
pub mod model;
pub mod postgres;
pub mod repository;
pub mod service;
pub(crate) mod sql;
pub mod validation;

pub use dto::{
    CreateUserRequest, ListUsersParams, UpdateUserRequest, UserEnvelope, UserListResponse,
    UserResponse,
};
pub use model::{
    NewUser, PlatformRole, Role, StoreMembership, StoreRole, UpdateUser, User, UserListQuery,
    UserPage,
};
pub use postgres::PostgresUserRepository;
pub use repository::{InMemoryUserRepository, RepositoryError, RepositoryFuture, UserRepository};
