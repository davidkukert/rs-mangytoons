//! Pages for offline reading. They come through the API, not by signed URL:
//! each one asks for the subscription again, and the storage needs no CORS.

use application::AppError;
use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Extension,
};
use std::net::SocketAddr;
use uuid::Uuid;

use crate::{graphql_http::identify, state::AppState};

#[derive(serde::Deserialize)]
pub struct Wanted {
    /// A lighter copy, at least this wide.
    width: Option<i32>,
}

pub async fn page(
    State(state): State<AppState>,
    Path((chapter, number)): Path<(Uuid, i32)>,
    Query(wanted): Query<Wanted>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
) -> Response {
    let actor = match identify(&state, &headers, peer.map(|p| p.0 .0)).await {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    match state
        .app
        .download_page(&actor, chapter, number, wanted.width)
        .await
    {
        Ok((bytes, kind)) => ([(header::CONTENT_TYPE, kind)], bytes).into_response(),
        Err(e) => match e {
            AppError::Unauthenticated => StatusCode::UNAUTHORIZED,
            AppError::Forbidden => StatusCode::FORBIDDEN,
            AppError::NotFound(_) => StatusCode::NOT_FOUND,
            AppError::RateLimited { .. } => StatusCode::TOO_MANY_REQUESTS,
            e => {
                tracing::error!(error = %e, %chapter, number, "page not downloaded");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        }
        .into_response(),
    }
}
