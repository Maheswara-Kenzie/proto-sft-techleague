//! Lapisan otorisasi toko: validasi keanggotaan dan role toko per operasi.
//!
//! Platform role sengaja tidak ikut dihitung: administrator platform tidak
//! otomatis menjadi `owner` atau `staff` pada toko mana pun.

use crate::domain::DomainError;
use crate::users::model::{StoreMembership, StoreRole, User};
use crate::users::validation::is_uuid;

use super::model::Store;
use super::repository::{StoreMembershipRepository, StoreRepository, StoreRepositoryError};

pub const MAX_STORE_NAME_CHARS: usize = 120;

/// Operasi toko yang membutuhkan pemeriksaan role toko.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreAction {
    /// Membaca data toko: diizinkan untuk `owner` dan `staff`.
    ViewStore,
    /// Mengubah data toko: hanya `owner`.
    ManageStore,
}

/// Matriks izin role toko yang eksplisit.
pub fn role_allows(role: StoreRole, action: StoreAction) -> bool {
    match (role, action) {
        (StoreRole::Owner, StoreAction::ViewStore | StoreAction::ManageStore) => true,
        (StoreRole::Staff, StoreAction::ViewStore) => true,
        (StoreRole::Staff, StoreAction::ManageStore) => false,
    }
}

fn map_repository_error(err: StoreRepositoryError) -> DomainError {
    match err {
        StoreRepositoryError::Backend(detail) => DomainError::internal(detail),
    }
}

fn validate_store_id(store_id: &str) -> Result<&str, DomainError> {
    let candidate = store_id.trim();
    if !is_uuid(candidate) {
        return Err(DomainError::validation_field(
            "storeId",
            "Format ID toko tidak valid.",
        ));
    }
    Ok(candidate)
}

/// Pastikan `user` aktif dan terdaftar di `store_members` untuk `store_id`
/// dengan role yang mengizinkan `action`.
pub async fn authorize_store_member(
    memberships: &dyn StoreMembershipRepository,
    user: &User,
    store_id: &str,
    action: StoreAction,
) -> Result<StoreMembership, DomainError> {
    if !user.is_active {
        return Err(DomainError::unauthenticated(
            "Token tidak valid atau sudah berakhir.",
        ));
    }
    let store_id = validate_store_id(store_id)?;
    let membership = memberships
        .find_membership(&user.id, store_id)
        .await
        .map_err(map_repository_error)?
        .ok_or_else(|| DomainError::forbidden("Anda bukan anggota toko ini."))?;
    if !role_allows(membership.role, action) {
        return Err(DomainError::forbidden(
            "Role toko Anda tidak mengizinkan operasi ini.",
        ));
    }
    Ok(membership)
}

/// Ambil data toko untuk anggota toko (`owner`/`staff`).
pub async fn get_store(
    memberships: &dyn StoreMembershipRepository,
    stores: &dyn StoreRepository,
    user: &User,
    store_id: &str,
) -> Result<(Store, StoreMembership), DomainError> {
    let membership =
        authorize_store_member(memberships, user, store_id, StoreAction::ViewStore).await?;
    let store_id = validate_store_id(store_id)?;
    let store = stores
        .find_by_id(store_id)
        .await
        .map_err(map_repository_error)?
        .ok_or_else(|| DomainError::not_found("Toko tidak ditemukan."))?;
    Ok((store, membership))
}

/// Normalisasi dan validasi nama toko sesuai constraint `stores.name`.
pub fn normalize_store_name(raw: &str) -> Result<String, DomainError> {
    let name = raw.trim();
    let length = name.chars().count();
    if length == 0 {
        return Err(DomainError::validation_field(
            "name",
            "Nama toko wajib diisi.",
        ));
    }
    if length > MAX_STORE_NAME_CHARS {
        return Err(DomainError::validation_field(
            "name",
            format!("Nama toko maksimal {MAX_STORE_NAME_CHARS} karakter."),
        ));
    }
    Ok(name.to_owned())
}

/// Ubah nama toko; hanya `owner` toko bersangkutan yang diizinkan.
pub async fn update_store(
    memberships: &dyn StoreMembershipRepository,
    stores: &dyn StoreRepository,
    user: &User,
    store_id: &str,
    raw_name: &str,
) -> Result<Store, DomainError> {
    authorize_store_member(memberships, user, store_id, StoreAction::ManageStore).await?;
    let store_id = validate_store_id(store_id)?;
    let name = normalize_store_name(raw_name)?;
    stores
        .update_name(store_id, &name)
        .await
        .map_err(map_repository_error)?
        .ok_or_else(|| DomainError::not_found("Toko tidak ditemukan."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stores::repository::{InMemoryStoreMembershipRepository, in_memory_membership};
    use crate::users::PlatformRole;

    fn user(id: &str, active: bool) -> User {
        User {
            id: id.to_owned(),
            full_name: "Pengguna Uji".to_owned(),
            email: format!("{id}@example.com"),
            password_hash: "hash".to_owned(),
            platform_role: PlatformRole::User,
            is_active: active,
            created_at: "2026-01-01T00:00:00Z".to_owned(),
            updated_at: "2026-01-01T00:00:00Z".to_owned(),
        }
    }

    #[test]
    fn role_matrix_separates_owner_and_staff() {
        assert!(role_allows(StoreRole::Owner, StoreAction::ViewStore));
        assert!(role_allows(StoreRole::Owner, StoreAction::ManageStore));
        assert!(role_allows(StoreRole::Staff, StoreAction::ViewStore));
        assert!(!role_allows(StoreRole::Staff, StoreAction::ManageStore));
    }

    #[test]
    fn store_name_is_trimmed_and_limited() {
        assert_eq!(
            normalize_store_name("  Toko Baru  ").expect("nama valid"),
            "Toko Baru"
        );
        assert!(normalize_store_name("   ").is_err());
        assert!(normalize_store_name(&"a".repeat(MAX_STORE_NAME_CHARS)).is_ok());
        assert!(normalize_store_name(&"a".repeat(MAX_STORE_NAME_CHARS + 1)).is_err());
    }

    #[tokio::test]
    async fn rejects_non_member_staff_manage_and_inactive_user() {
        let user_id = "00000000-0000-4000-8000-000000000001";
        let store_id = "00000000-0000-4000-8000-000000000010";
        let repo = InMemoryStoreMembershipRepository::new();

        let err = authorize_store_member(
            &repo,
            &user(user_id, true),
            store_id,
            StoreAction::ViewStore,
        )
        .await
        .expect_err("bukan anggota");
        assert!(matches!(err, DomainError::Forbidden(_)));

        repo.insert(in_memory_membership(user_id, store_id, StoreRole::Staff));
        assert!(
            authorize_store_member(
                &repo,
                &user(user_id, true),
                store_id,
                StoreAction::ViewStore
            )
            .await
            .is_ok()
        );
        let err = authorize_store_member(
            &repo,
            &user(user_id, true),
            store_id,
            StoreAction::ManageStore,
        )
        .await
        .expect_err("staff tidak boleh manage");
        assert!(matches!(err, DomainError::Forbidden(_)));

        let err = authorize_store_member(
            &repo,
            &user(user_id, false),
            store_id,
            StoreAction::ViewStore,
        )
        .await
        .expect_err("user nonaktif");
        assert!(matches!(err, DomainError::Unauthenticated(_)));
    }

    #[tokio::test]
    async fn rejects_invalid_store_id_with_validation_error() {
        let repo = InMemoryStoreMembershipRepository::new();
        let user_id = "00000000-0000-4000-8000-000000000001";
        let err = authorize_store_member(
            &repo,
            &user(user_id, true),
            "bukan-uuid",
            StoreAction::ViewStore,
        )
        .await
        .expect_err("uuid invalid");
        assert!(matches!(err, DomainError::Validation { .. }));
    }
}
