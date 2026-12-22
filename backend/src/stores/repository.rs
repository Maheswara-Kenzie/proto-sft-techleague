//! Kontrak repository toko dan keanggotaan toko (SQLx/PostgreSQL + in-memory test).

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard};

use crate::users::model::{StoreMembership, StoreRole};

use super::model::Store;

pub type StoreRepositoryFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, StoreRepositoryError>> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreRepositoryError {
    Backend(String),
}

impl fmt::Display for StoreRepositoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Backend(detail) => write!(f, "kesalahan repository toko: {detail}"),
        }
    }
}

impl std::error::Error for StoreRepositoryError {}

/// Kontrak repository keanggotaan toko; sumber data hanya tabel `store_members`.
pub trait StoreMembershipRepository: Send + Sync {
    fn find_membership(
        &self,
        user_id: &str,
        store_id: &str,
    ) -> StoreRepositoryFuture<'_, Option<StoreMembership>>;
}

/// Kontrak repository data toko untuk endpoint terotorisasi.
pub trait StoreRepository: Send + Sync {
    fn find_by_id(&self, store_id: &str) -> StoreRepositoryFuture<'_, Option<Store>>;

    fn update_name(&self, store_id: &str, name: &str) -> StoreRepositoryFuture<'_, Option<Store>>;
}

/// Repository in-memory untuk `AppState::new` (test non-database/legacy).
#[derive(Default)]
pub struct InMemoryStoreMembershipRepository {
    memberships: Mutex<HashMap<(String, String), StoreMembership>>,
}

impl InMemoryStoreMembershipRepository {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&self, membership: StoreMembership) {
        self.lock().insert(
            (membership.user_id.clone(), membership.store_id.clone()),
            membership,
        );
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<(String, String), StoreMembership>> {
        match self.memberships.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl StoreMembershipRepository for InMemoryStoreMembershipRepository {
    fn find_membership(
        &self,
        user_id: &str,
        store_id: &str,
    ) -> StoreRepositoryFuture<'_, Option<StoreMembership>> {
        let key = (user_id.to_owned(), store_id.to_owned());
        Box::pin(async move { Ok(self.lock().get(&key).cloned()) })
    }
}

/// Repository toko in-memory untuk `AppState::new` (test non-database/legacy).
#[derive(Default)]
pub struct InMemoryStoreRepository {
    stores: Mutex<HashMap<String, Store>>,
}

impl InMemoryStoreRepository {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&self, store: Store) {
        self.lock().insert(store.id.clone(), store);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Store>> {
        match self.stores.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl StoreRepository for InMemoryStoreRepository {
    fn find_by_id(&self, store_id: &str) -> StoreRepositoryFuture<'_, Option<Store>> {
        let store_id = store_id.to_owned();
        Box::pin(async move { Ok(self.lock().get(&store_id).cloned()) })
    }

    fn update_name(&self, store_id: &str, name: &str) -> StoreRepositoryFuture<'_, Option<Store>> {
        let store_id = store_id.to_owned();
        let name = name.to_owned();
        Box::pin(async move {
            let mut stores = self.lock();
            let Some(store) = stores.get_mut(&store_id) else {
                return Ok(None);
            };
            store.name = name;
            Ok(Some(store.clone()))
        })
    }
}

/// Fixture keanggotaan in-memory untuk unit test (bukan untuk produksi).
pub fn in_memory_membership(user_id: &str, store_id: &str, role: StoreRole) -> StoreMembership {
    StoreMembership {
        id: format!("membership-{user_id}-{store_id}"),
        user_id: user_id.to_owned(),
        store_id: store_id.to_owned(),
        role,
        created_at: "2026-01-01T00:00:00Z".to_owned(),
        updated_at: "2026-01-01T00:00:00Z".to_owned(),
    }
}
