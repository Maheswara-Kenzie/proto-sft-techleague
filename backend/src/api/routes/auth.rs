//! Route Axum `/api/v1/auth`: registrasi publik, login, profil, logout.

use std::net::SocketAddr;

use axum::Json;
use axum::extract::{ConnectInfo, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;

use crate::api::AppState;
use crate::api::error::ApiError;
use crate::api::routes::extract::{ApiJson, AuthenticatedUser};
use crate::auth::account::{self, LoginInput, RegisterInput};
use crate::auth::dto::{
    LoginRequest, LoginResponse, MeResponse, RegisterRequest, RegisterResponse,
};
use crate::users::dto::UserResponse;

pub async fn register(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    ApiJson(payload): ApiJson<RegisterRequest>,
) -> Result<impl IntoResponse, ApiError> {
    state.check_rate_limit("register", &addr.ip().to_string())?;
    let user = account::register(
        state.users(),
        RegisterInput {
            full_name: payload.full_name,
            email: payload.email,
            password: payload.password,
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(RegisterResponse {
            message: "Registrasi berhasil.",
            user: UserResponse::from(&user),
        }),
    ))
}

pub async fn login(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    ApiJson(payload): ApiJson<LoginRequest>,
) -> Result<impl IntoResponse, ApiError> {
    state.check_rate_limit("login", &addr.ip().to_string())?;
    let session = account::login(
        state.users(),
        state.jwt(),
        LoginInput {
            email: payload.email,
            password: payload.password,
        },
    )
    .await?;
    Ok((
        StatusCode::OK,
        Json(LoginResponse {
            access_token: session.token,
            token_type: "Bearer",
            expires_in: session.expires_in,
            user: UserResponse::from(&session.user),
        }),
    ))
}

pub async fn me(AuthenticatedUser(user): AuthenticatedUser) -> Json<MeResponse> {
    Json(MeResponse {
        user: UserResponse::from(&user),
    })
}

/// JWT stateless: tidak ada pencabutan token, client menghapus tokennya sendiri.
pub async fn logout(_user: AuthenticatedUser) -> StatusCode {
    StatusCode::NO_CONTENT
}
