//! Endpoint dashboard: statistik ringkas dan daftar todo (delegasi ke domain reporting).

use postgres::Client;

use crate::api::error::ApiError;
use crate::api::http::Response;
use crate::auth::AuthContext;
use crate::domain::reporting;

pub fn dashboard(client: &mut Client, auth: &AuthContext) -> Result<Response, ApiError> {
    let body = reporting::dashboard(client, &auth.store_id)?;
    Ok(Response::json(200, body))
}
