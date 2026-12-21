//! GraphQL HTTP endpoint: builds the per-request actor, executes the
//! operation and normalizes error extensions.

use std::{net::SocketAddr, time::Instant};

use application::Actor;
use async_graphql::{http::GraphiQLSource, ErrorExtensionValues, Response as GqlResponse};
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::{
    extract::{ConnectInfo, FromRequest, Request, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
};

use crate::{http::REQUEST_ID_HEADER, state::AppState};

pub async fn graphiql(State(state): State<AppState>) -> Response {
    if !state.config.graphql_introspection {
        return StatusCode::NOT_FOUND.into_response();
    }
    Html(GraphiQLSource::build().endpoint("/graphql").finish()).into_response()
}

pub async fn graphql(State(state): State<AppState>, req: Request) -> Response {
    let started = Instant::now();
    let headers = req.headers().clone();
    let request_id = header_str(&headers, REQUEST_ID_HEADER.as_str()).map(str::to_owned);
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0);
    let ip = client_ip(&headers, peer, state.config.trust_proxy);

    let actor = Actor {
        request_id: request_id.clone(),
        ip,
        user_agent: header_str(&headers, header::USER_AGENT.as_str())
            .map(|ua| ua.chars().take(256).collect()),
        ..Actor::anonymous()
    };

    let gql_request =
        match GraphQLRequest::<async_graphql_axum::rejection::GraphQLRejection>::from_request(
            req, &state,
        )
        .await
        {
            Ok(r) => r.into_inner(),
            Err(rejection) => return rejection.into_response(),
        };
    let operation = gql_request
        .operation_name
        .clone()
        .unwrap_or_else(|| "anonymous".into());
    let gql_request = graphql::prepare_request(&state.app, gql_request, actor);

    let mut response = state.schema.execute(gql_request).await;
    normalize_errors(&mut response, request_id.as_deref());

    tracing::info!(
        operation = %operation,
        errors = response.errors.len(),
        duration_ms = started.elapsed().as_millis() as u64,
        "graphql request"
    );
    GraphQLResponse::from(response).into_response()
}

/// Ensures every error has `extensions.code` and `extensions.requestId`.
fn normalize_errors(response: &mut GqlResponse, request_id: Option<&str>) {
    for err in &mut response.errors {
        let ext = err
            .extensions
            .get_or_insert_with(ErrorExtensionValues::default);
        if ext.get("code").is_none() {
            ext.set("code", "GRAPHQL_VALIDATION_FAILED");
        }
        if let Some(id) = request_id {
            ext.set("requestId", id);
        }
    }
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

/// Client IP: the socket peer, or the first `X-Forwarded-For` hop when the
/// API runs behind a trusted proxy.
pub fn client_ip(
    headers: &HeaderMap,
    peer: Option<SocketAddr>,
    trust_proxy: bool,
) -> Option<String> {
    if trust_proxy {
        if let Some(forwarded) = header_str(headers, "x-forwarded-for") {
            if let Some(first) = forwarded
                .split(',')
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(first.chars().take(64).collect());
            }
        }
    }
    peer.map(|p| p.ip().to_string())
}
