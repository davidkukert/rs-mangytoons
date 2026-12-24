//! Pages that open in the frame of a donation, inside the reader.

use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Deserialize;

use crate::state::AppState;

/// Only the reader and the app may have it in a frame.
fn framed(state: &AppState, body: &str) -> Response {
    let policy = format!(
        "default-src 'none'; form-action 'self'; frame-ancestors {}",
        state.config.cors_allowed_origins.join(" ")
    );
    let page = format!(
        "<!doctype html><html lang=\"pt-BR\"><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width\"><title>Doação</title>\
         <main>{body}</main></html>"
    );
    ([(header::CONTENT_SECURITY_POLICY, policy)], Html(page)).into_response()
}

/// Where the page to pay ends. Says nothing about the payment: the reader asks
/// the provider by itself.
pub async fn done(State(state): State<AppState>) -> Response {
    framed(
        &state,
        "<h1>Tudo certo por aqui</h1><p>Estamos conferindo o Pix.</p>",
    )
}

#[derive(Deserialize)]
pub struct PretendQuery {
    reference: String,
}

pub async fn pretend_page(
    State(state): State<AppState>,
    Query(q): Query<PretendQuery>,
) -> Response {
    let amount = state.pretend_donations.as_ref();
    let Some(cents) = amount.and_then(|d| d.amount(&q.reference)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let body = format!(
        "<h1>Doação simulada</h1><p>Nenhum dinheiro é cobrado. Valor: {}.</p>\
         <form method=\"post\"><button>Pagar</button></form>",
        application::billing::money(cents)
    );
    framed(&state, &body)
}

pub async fn pretend_pay(State(state): State<AppState>, Query(q): Query<PretendQuery>) -> Response {
    match &state.pretend_donations {
        Some(d) if d.pay(&q.reference) => Redirect::to("/donations/done").into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}
