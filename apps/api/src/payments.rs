//! What the payment provider calls, and the pretended page of development.

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::state::AppState;

#[derive(Deserialize)]
pub struct Notice {
    #[serde(rename = "data.id")]
    id: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

/// Something changed in a payment. Only says when to ask the provider: the
/// body is ignored. An error makes them repeat it later.
pub async fn notice(
    State(state): State<AppState>,
    Query(n): Query<Notice>,
    headers: HeaderMap,
) -> StatusCode {
    let (Some(id), Some("payment")) = (n.id, n.kind.as_deref()) else {
        // other subjects, or the older format
        return StatusCode::OK;
    };
    let text = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
    };
    let payments = &state.app.payments;
    if id.len() > 60 || !payments.is_authentic(&id, text("x-request-id"), text("x-signature")) {
        tracing::warn!("payment notice with a wrong signature");
        return StatusCode::UNAUTHORIZED;
    }
    match state.app.payment_changed(&id).await {
        Ok(()) => StatusCode::OK,
        Err(e) => {
            tracing::error!(error = %e, "payment notice not handled");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

#[derive(Deserialize)]
pub struct PretendQuery {
    order: Uuid,
}

pub async fn pretend_page(
    State(state): State<AppState>,
    Query(q): Query<PretendQuery>,
) -> Response {
    if state.pretend.is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    Html(format!(
        "<!doctype html><html lang=\"pt-BR\"><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width\"><title>Pagamento simulado</title>\
         <main><h1>Pagamento simulado</h1><p>Nenhum dinheiro é cobrado. Pedido {}.</p>\
         <form method=\"post\"><button>Pagar</button></form></main></html>",
        q.order
    ))
    .into_response()
}

pub async fn pretend_pay(State(state): State<AppState>, Query(q): Query<PretendQuery>) -> Response {
    match state.pretend.as_ref().and_then(|p| p.pay(q.order, None)) {
        Some(back) => Redirect::to(&back).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
