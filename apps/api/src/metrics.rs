//! Prometheus metrics (text exposition format), kept dependency-free:
//! a few counters and latency histograms updated by the HTTP middleware and
//! the GraphQL handler, plus database pool gauges read at scrape time.

use std::{
    fmt::Write as _,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    extract::{MatchedPath, Request, State},
    http::{header, HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::state::AppState;

/// Upper bounds (seconds) of the latency histogram buckets.
const BUCKETS: [f64; 11] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];
/// Routes tracked individually; anything else is reported as `other`.
const ROUTES: [&str; 5] = ["/graphql", "/health", "/ready", "/metrics", "other"];
const CLASSES: [&str; 5] = ["1xx", "2xx", "3xx", "4xx", "5xx"];

#[derive(Default)]
struct Histogram {
    buckets: [AtomicU64; BUCKETS.len()],
    count: AtomicU64,
    /// Sum in microseconds.
    sum_us: AtomicU64,
}

impl Histogram {
    fn observe(&self, d: Duration) {
        let secs = d.as_secs_f64();
        for (i, le) in BUCKETS.iter().enumerate() {
            if secs <= *le {
                self.buckets[i].fetch_add(1, Relaxed);
            }
        }
        self.count.fetch_add(1, Relaxed);
        self.sum_us.fetch_add(d.as_micros() as u64, Relaxed);
    }
}

pub struct Metrics {
    started: Instant,
    requests: [[AtomicU64; CLASSES.len()]; ROUTES.len()],
    latency: [Histogram; ROUTES.len()],
    graphql_operations: AtomicU64,
    graphql_errors: AtomicU64,
    rate_limited: AtomicU64,
    scheduled_published: AtomicU64,
    scheduled_failures: AtomicU64,
    /// Unix time of the last completed run of the publication job (0: none yet).
    scheduled_last_run: AtomicU64,
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            requests: Default::default(),
            latency: Default::default(),
            graphql_operations: AtomicU64::new(0),
            graphql_errors: AtomicU64::new(0),
            rate_limited: AtomicU64::new(0),
            scheduled_published: AtomicU64::new(0),
            scheduled_failures: AtomicU64::new(0),
            scheduled_last_run: AtomicU64::new(0),
        }
    }
}

impl Metrics {
    pub fn record_request(&self, route: &str, status: StatusCode, elapsed: Duration) {
        let r = ROUTES
            .iter()
            .position(|x| *x == route)
            .unwrap_or(ROUTES.len() - 1);
        let class = (status.as_u16() / 100).clamp(1, 5) as usize - 1;
        self.requests[r][class].fetch_add(1, Relaxed);
        self.latency[r].observe(elapsed);
    }

    pub fn record_graphql(&self, errors: usize) {
        self.graphql_operations.fetch_add(1, Relaxed);
        if errors > 0 {
            self.graphql_errors.fetch_add(1, Relaxed);
        }
    }

    pub fn record_rate_limited(&self) {
        self.rate_limited.fetch_add(1, Relaxed);
    }

    /// A completed run of the scheduled publication job.
    pub fn record_scheduled_run(&self, published: u64, failed: u64) {
        self.scheduled_published.fetch_add(published, Relaxed);
        self.scheduled_failures.fetch_add(failed, Relaxed);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        self.scheduled_last_run.store(now.as_secs(), Relaxed);
    }

    /// Renders every metric; `pool` is `(size, idle)` of the database pool.
    pub fn render(&self, pool: (u32, usize)) -> String {
        let mut out = String::with_capacity(4096);
        let _ = writeln!(out, "# HELP mangytoons_build_info Build information.");
        let _ = writeln!(out, "# TYPE mangytoons_build_info gauge");
        let _ = writeln!(
            out,
            "mangytoons_build_info{{version=\"{}\"}} 1",
            env!("CARGO_PKG_VERSION")
        );
        let _ = writeln!(out, "# HELP mangytoons_uptime_seconds Process uptime.");
        let _ = writeln!(out, "# TYPE mangytoons_uptime_seconds gauge");
        let _ = writeln!(
            out,
            "mangytoons_uptime_seconds {}",
            self.started.elapsed().as_secs()
        );

        let _ = writeln!(
            out,
            "# HELP http_requests_total HTTP requests by route and status class."
        );
        let _ = writeln!(out, "# TYPE http_requests_total counter");
        for (r, route) in ROUTES.iter().enumerate() {
            for (c, class) in CLASSES.iter().enumerate() {
                let v = self.requests[r][c].load(Relaxed);
                if v > 0 {
                    let _ = writeln!(
                        out,
                        "http_requests_total{{route=\"{route}\",status=\"{class}\"}} {v}"
                    );
                }
            }
        }

        let _ = writeln!(
            out,
            "# HELP http_request_duration_seconds HTTP request latency."
        );
        let _ = writeln!(out, "# TYPE http_request_duration_seconds histogram");
        for (r, route) in ROUTES.iter().enumerate() {
            let h = &self.latency[r];
            let count = h.count.load(Relaxed);
            if count == 0 {
                continue;
            }
            for (i, le) in BUCKETS.iter().enumerate() {
                let _ = writeln!(
                    out,
                    "http_request_duration_seconds_bucket{{route=\"{route}\",le=\"{le}\"}} {}",
                    h.buckets[i].load(Relaxed)
                );
            }
            let _ = writeln!(
                out,
                "http_request_duration_seconds_bucket{{route=\"{route}\",le=\"+Inf\"}} {count}"
            );
            let _ = writeln!(
                out,
                "http_request_duration_seconds_sum{{route=\"{route}\"}} {}",
                h.sum_us.load(Relaxed) as f64 / 1e6
            );
            let _ = writeln!(
                out,
                "http_request_duration_seconds_count{{route=\"{route}\"}} {count}"
            );
        }

        for (name, help, v) in [
            (
                "graphql_operations_total",
                "GraphQL operations executed.",
                &self.graphql_operations,
            ),
            (
                "graphql_operations_with_errors_total",
                "GraphQL operations whose response contained errors.",
                &self.graphql_errors,
            ),
            (
                "http_rate_limited_total",
                "Requests rejected by the global rate limit.",
                &self.rate_limited,
            ),
            (
                "scheduled_chapters_published_total",
                "Chapters published by the scheduled publication job.",
                &self.scheduled_published,
            ),
            (
                "scheduled_publication_failures_total",
                "Scheduled chapters the job could not publish.",
                &self.scheduled_failures,
            ),
        ] {
            let _ = writeln!(out, "# HELP {name} {help}");
            let _ = writeln!(out, "# TYPE {name} counter");
            let _ = writeln!(out, "{name} {}", v.load(Relaxed));
        }

        let last_run = self.scheduled_last_run.load(Relaxed);
        if last_run > 0 {
            let name = "scheduled_publication_last_run_timestamp_seconds";
            let _ = writeln!(
                out,
                "# HELP {name} Last completed run of the scheduled publication job."
            );
            let _ = writeln!(out, "# TYPE {name} gauge");
            let _ = writeln!(out, "{name} {last_run}");
        }

        let _ = writeln!(out, "# HELP db_pool_connections Database pool connections.");
        let _ = writeln!(out, "# TYPE db_pool_connections gauge");
        let _ = writeln!(out, "db_pool_connections{{state=\"open\"}} {}", pool.0);
        let _ = writeln!(out, "db_pool_connections{{state=\"idle\"}} {}", pool.1);
        out
    }
}

/// Middleware: counts every request and its latency per route.
pub async fn track(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map(|p| p.as_str().to_owned())
        .unwrap_or_else(|| "other".into());
    let started = Instant::now();
    let response = next.run(req).await;
    state
        .metrics
        .record_request(&route, response.status(), started.elapsed());
    response
}

/// `GET /metrics`: requires `Authorization: Bearer <METRICS_TOKEN>` when a
/// token is configured; without one it is only available outside production.
pub async fn endpoint(State(state): State<AppState>, headers: HeaderMap) -> Response {
    match &state.config.metrics_token {
        Some(token) => {
            let presented = headers
                .get(header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.strip_prefix("Bearer "));
            let ok = presented.is_some_and(|p| {
                infrastructure::crypto::constant_time_eq(p.as_bytes(), token.0.as_bytes())
            });
            if !ok {
                return StatusCode::UNAUTHORIZED.into_response();
            }
        }
        None if state.config.app_env.is_production() => {
            return StatusCode::NOT_FOUND.into_response()
        }
        None => {}
    }
    let pool = (state.db.size(), state.db.num_idle());
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        state.metrics.render(pool),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_counters_and_histograms() {
        let m = Metrics::default();
        m.record_request("/graphql", StatusCode::OK, Duration::from_millis(20));
        m.record_request(
            "/graphql",
            StatusCode::TOO_MANY_REQUESTS,
            Duration::from_millis(1),
        );
        m.record_request("/nope", StatusCode::NOT_FOUND, Duration::from_millis(1));
        m.record_graphql(0);
        m.record_graphql(2);
        assert!(!m.render((0, 0)).contains("last_run_timestamp"));
        m.record_scheduled_run(2, 1);
        let text = m.render((5, 3));
        assert!(text.contains("scheduled_chapters_published_total 2"));
        assert!(text.contains("scheduled_publication_failures_total 1"));
        assert!(text.contains("scheduled_publication_last_run_timestamp_seconds "));
        assert!(text.contains("http_requests_total{route=\"/graphql\",status=\"2xx\"} 1"));
        assert!(text.contains("http_requests_total{route=\"/graphql\",status=\"4xx\"} 1"));
        assert!(text.contains("http_requests_total{route=\"other\",status=\"4xx\"} 1"));
        assert!(text
            .contains("http_request_duration_seconds_bucket{route=\"/graphql\",le=\"0.025\"} 2"));
        assert!(
            text.contains("http_request_duration_seconds_bucket{route=\"/graphql\",le=\"0.01\"} 1")
        );
        assert!(text.contains("graphql_operations_total 2"));
        assert!(text.contains("graphql_operations_with_errors_total 1"));
        assert!(text.contains("db_pool_connections{state=\"idle\"} 3"));
    }
}
