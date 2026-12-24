//! What the reader's web server puts in the page before sending it, for who
//! doesn't run the app: search engines and previews of links. See
//! deploy/web/entrypoint.sh.

use std::fmt::Write;

use application::{share::SharedPage, AppError, AppResult};
use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use uuid::Uuid;

use crate::state::AppState;

/// Texts, also between quotes.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn render(p: &SharedPage, address: impl Fn(&str) -> String) -> String {
    let (title, description) = (escape(&p.title), escape(&p.description));
    // `data-share`: the app removes them when the person goes to another page
    let mut out = format!(
        "<title>{title}</title><meta data-share name=\"description\" content=\"{description}\">\
         <meta data-share property=\"og:site_name\" content=\"Mangytoons\">\
         <meta data-share property=\"og:locale\" content=\"pt_BR\">\
         <meta data-share property=\"og:type\" content=\"website\">\
         <meta data-share property=\"og:title\" content=\"{title}\">\
         <meta data-share property=\"og:description\" content=\"{description}\">"
    );
    if !p.index {
        out.push_str("<meta data-share name=\"robots\" content=\"noindex\">");
    }
    if let Some(path) = &p.path {
        let url = escape(&address(path));
        let _ = write!(
            out,
            "<link data-share rel=\"canonical\" href=\"{url}\"><meta data-share property=\"og:url\" content=\"{url}\">"
        );
    }
    let image = p.cover.map_or_else(
        || address("/icon-512.png"),
        |id| address(&format!("/share/covers/{id}")),
    );
    let _ = write!(
        out,
        "<meta data-share property=\"og:image\" content=\"{}\"><meta data-share name=\"twitter:card\" content=\"summary\">",
        escape(&image)
    );
    if let Some(data) = &p.data {
        let mut data = data.clone();
        if let Some(path) = &p.path {
            data["url"] = address(path).into();
        }
        data["image"] = image.into();
        // inside <script> there are no entities: `<` could close it
        let json = data.to_string().replace('<', "\\u003c");
        let _ = write!(
            out,
            "<script data-share type=\"application/ld+json\">{json}</script>"
        );
    }
    out
}

fn send(
    what: &str,
    kind: &'static str,
    seconds: u32,
    body: AppResult<impl IntoResponse>,
) -> Response {
    match body {
        Ok(body) => (
            [
                (header::CONTENT_TYPE, kind.to_owned()),
                (header::CACHE_CONTROL, format!("public, max-age={seconds}")),
            ],
            body,
        )
            .into_response(),
        Err(AppError::NotFound(_)) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => {
            tracing::error!(error = %e, what, "not shared");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[derive(serde::Deserialize)]
pub struct Page {
    path: String,
}

/// The tags of a page. One that doesn't exist, or isn't public, gets the
/// site's own.
pub async fn head(State(state): State<AppState>, Query(page): Query<Page>) -> Response {
    let html = state
        .app
        .shared_page(&page.path)
        .await
        .map(|p| render(&p, |path| state.app.reader_url(path)));
    send("head", "text/html; charset=utf-8", 60, html)
}

pub async fn sitemap(State(state): State<AppState>) -> Response {
    let xml = state.app.sitemap().await.map(|pages| {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
        );
        for path in [
            "/",
            "/catalogo",
            "/calendario",
            "/colecoes",
            "/sobre",
            "/termos",
            "/privacidade",
            "/direitos-autorais",
        ] {
            let _ = writeln!(out, "<url><loc>{}</loc></url>", escape(&state.app.reader_url(path)));
        }
        for (path, day) in pages {
            let url = escape(&state.app.reader_url(&path));
            let _ = writeln!(out, "<url><loc>{url}</loc><lastmod>{day}</lastmod></url>");
        }
        out.push_str("</urlset>\n");
        out
    });
    send("sitemap", "application/xml; charset=utf-8", 3600, xml)
}

/// Only the real site is for search engines. The pages that aren't say it
/// themselves: blocked here, their links would have no preview.
pub async fn robots(State(state): State<AppState>) -> Response {
    let text = if state.config.app_env.is_production() {
        format!(
            "User-agent: *\nDisallow:\n\nSitemap: {}\n",
            state.app.reader_url("/sitemap.xml")
        )
    } else {
        "User-agent: *\nDisallow: /\n".to_owned()
    };
    send("robots", "text/plain; charset=utf-8", 3600, Ok(text))
}

pub async fn cover(State(state): State<AppState>, Path(id): Path<Uuid>) -> Response {
    match state.app.shared_cover(id).await {
        Ok((bytes, kind)) => {
            let mut res = send("cover", "image/jpeg", 86_400, Ok(bytes));
            if let Ok(kind) = kind.parse() {
                res.headers_mut().insert(header::CONTENT_TYPE, kind);
            }
            res
        }
        Err(e) => send("cover", "", 0, Err::<(), _>(e)),
    }
}
