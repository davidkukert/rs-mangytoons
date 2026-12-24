//! GraphQL HTTP endpoint: builds the per-request actor, executes the
//! operation and normalizes error extensions.

use std::{net::SocketAddr, time::Instant};

use application::{auth::TokenProblem, Actor};
use async_graphql::http::MultipartOptions;
use async_graphql::{
    http::GraphiQLSource, ErrorExtensionValues, Response as GqlResponse, ServerError,
};
use async_graphql_axum::GraphQLResponse;
use axum::{
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
};
use domain::Permission;

use crate::{http::REQUEST_ID_HEADER, state::AppState};

pub async fn graphiql(State(state): State<AppState>) -> Response {
    if !state.config.graphql_introspection {
        return StatusCode::NOT_FOUND.into_response();
    }
    // GraphiQL (development only) loads its UI from a CDN with inline scripts.
    (
        [(
            header::CONTENT_SECURITY_POLICY,
            "default-src 'self' https://unpkg.com; script-src 'self' 'unsafe-inline' https://unpkg.com; \
             style-src 'self' 'unsafe-inline' https://unpkg.com; img-src 'self' data: https:; frame-ancestors 'none'",
        )],
        Html(GraphiQLSource::build().endpoint("/graphql").finish()),
    )
        .into_response()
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

    // Global per-IP budget, on top of the per-operation limits (login, ...).
    if let (Some(ip), limit @ 1..) = (&ip, state.config.rate_limit_per_minute) {
        let key = format!("http:{ip}");
        if let Err(application::AppError::RateLimited { retry_after_secs }) = state
            .app
            .rate_limiter
            .hit(&key, application::rate_limit::Limit::per(limit, 60))
        {
            state.metrics.record_rate_limited();
            let mut resp = error_response(
                StatusCode::TOO_MANY_REQUESTS,
                "RATE_LIMITED",
                "Too many requests",
                header_str(&headers, REQUEST_ID_HEADER.as_str()),
            );
            if let Ok(v) = header::HeaderValue::from_str(&retry_after_secs.to_string()) {
                resp.headers_mut().insert(header::RETRY_AFTER, v);
            }
            return resp;
        }
    }

    let actor = match identify(&state, &headers, peer).await {
        Ok(a) => a,
        Err(resp) => return resp,
    };

    let gql_request = match read_request(&state, &actor, &headers, req).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };
    let operation = gql_request
        .operation_name
        .clone()
        .unwrap_or_else(|| "anonymous".into());
    let gql_request = graphql::prepare_request(&state.app, gql_request, actor);

    let mut response = state.schema.execute(gql_request).await;
    normalize_errors(&mut response, request_id.as_deref());
    state.metrics.record_graphql(response.errors.len());

    tracing::info!(
        operation = %operation,
        errors = response.errors.len(),
        duration_ms = started.elapsed().as_millis() as u64,
        "graphql request"
    );
    GraphQLResponse::from(response).into_response()
}

/// Who is asking, or the answer to an unusable token.
pub(crate) async fn identify(
    state: &AppState,
    headers: &HeaderMap,
    peer: Option<SocketAddr>,
) -> Result<Actor, Response> {
    let request_id = header_str(headers, REQUEST_ID_HEADER.as_str());
    let actor = Actor {
        request_id: request_id.map(str::to_owned),
        ip: client_ip(headers, peer, state.config.trust_proxy),
        user_agent: header_str(headers, header::USER_AGENT.as_str())
            .map(|ua| ua.chars().take(256).collect()),
        ..Actor::anonymous()
    };

    // Authentication: a presented but unusable token rejects the request so
    // the client can refresh it (instead of silently acting anonymously).
    match bearer_token(headers) {
        None => Ok(actor),
        Some(token) => match state.app.authenticate(actor, token).await {
            Ok(actor) => Ok(actor),
            Err(problem) => {
                let reason = match problem {
                    TokenProblem::Expired => "TOKEN_EXPIRED",
                    TokenProblem::Invalid => "TOKEN_INVALID",
                };
                Err(unauthenticated(reason, request_id))
            }
        },
    }
}

/// Reads and parses the body with explicit limits: JSON bodies are capped at
/// 1 MiB; multipart (uploads) is accepted only from users allowed to upload
/// media and people of a group, with per-file and per-request limits.
async fn read_request(
    state: &AppState,
    actor: &Actor,
    headers: &HeaderMap,
    req: Request,
) -> Result<async_graphql::Request, Response> {
    let content_type = header_str(headers, header::CONTENT_TYPE.as_str()).map(str::to_owned);
    let multipart = content_type
        .as_deref()
        .is_some_and(|c| c.starts_with("multipart/form-data"));
    let request_id = header_str(headers, REQUEST_ID_HEADER.as_str());
    if multipart && !actor.has(Permission::MediaUpload) && actor.groups.is_empty() {
        return Err(error_response(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Uploads require the media.upload permission",
            request_id,
        ));
    }
    let max_file = state.config.media_max_file_bytes;
    let limit = if multipart {
        state.config.max_upload_request_bytes
    } else {
        crate::http::MAX_JSON_BODY_BYTES
    };
    let bytes = match axum::body::to_bytes(req.into_body(), limit).await {
        Ok(b) => b,
        Err(_) => {
            return Err(error_response(
                StatusCode::PAYLOAD_TOO_LARGE,
                "PAYLOAD_TOO_LARGE",
                "Request body too large",
                request_id,
            ))
        }
    };
    let opts = MultipartOptions::default()
        .max_file_size(max_file)
        .max_num_files(200);
    async_graphql::http::receive_body(
        content_type,
        async_graphql::futures_util::io::Cursor::new(bytes.to_vec()),
        opts,
    )
    .await
    .map_err(|e| {
        let (status, code) = match e {
            async_graphql::ParseRequestError::PayloadTooLarge => {
                (StatusCode::PAYLOAD_TOO_LARGE, "PAYLOAD_TOO_LARGE")
            }
            _ => (StatusCode::BAD_REQUEST, "BAD_REQUEST"),
        };
        error_response(status, code, &e.to_string(), request_id)
    })
}

fn error_response(
    status: StatusCode,
    code: &str,
    message: &str,
    request_id: Option<&str>,
) -> Response {
    let mut err = ServerError::new(message, None);
    let mut ext = ErrorExtensionValues::default();
    ext.set("code", code);
    if let Some(id) = request_id {
        ext.set("requestId", id);
    }
    err.extensions = Some(ext);
    let mut resp = GraphQLResponse::from(GqlResponse::from_errors(vec![err])).into_response();
    *resp.status_mut() = status;
    resp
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

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let value = header_str(headers, header::AUTHORIZATION.as_str())?;
    let token = value
        .strip_prefix("Bearer ")
        .or_else(|| value.strip_prefix("bearer "))?;
    Some(token.trim()).filter(|t| !t.is_empty())
}

fn unauthenticated(reason: &str, request_id: Option<&str>) -> Response {
    let mut err = ServerError::new("Invalid or expired access token", None);
    let mut ext = ErrorExtensionValues::default();
    ext.set("code", "UNAUTHENTICATED");
    ext.set("reason", reason);
    if let Some(id) = request_id {
        ext.set("requestId", id);
    }
    err.extensions = Some(ext);
    GraphQLResponse::from(GqlResponse::from_errors(vec![err])).into_response()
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
        // The trusted proxy appends the address it saw; earlier entries are
        // client-controlled and could be spoofed to dodge rate limits.
        if let Some(forwarded) = header_str(headers, "x-forwarded-for") {
            if let Some(last) = forwarded
                .rsplit(',')
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return Some(last.chars().take(64).collect());
            }
        }
    }
    peer.map(|p| p.ip().to_string())
}
