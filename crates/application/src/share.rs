//! How the pages of the reader look to search engines and to who receives a
//! link. Always as seen by someone who isn't signed in.

use chrono::NaiveDate;
use domain::{
    catalog::{clip, ContentRating, CreatorRole, TaxonomyKind, Work, MAX_SHARE_DESCRIPTION},
    content::ChapterStatus,
    rating,
};
use infrastructure::repos;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{Actor, App, AppError, AppResult};

pub const SITE: &str = "Mangytoons";
const ABOUT: &str = "Leia mangás, manhwas e manhuas em português, no navegador ou no celular.";
/// Narrower than this, a cover is small for a message.
const COVER_WIDTH: i32 = 640;

#[derive(Debug, Clone, Default)]
pub struct SharedPage {
    pub title: String,
    pub description: String,
    /// `None`: not a page anyone can open, or one of an account.
    pub path: Option<String>,
    /// Search engines may list it.
    pub index: bool,
    pub cover: Option<Uuid>,
    pub data: Option<Value>,
}

impl SharedPage {
    /// Nothing about it: it may not exist, or not be public.
    fn plain() -> Self {
        Self {
            title: SITE.into(),
            description: ABOUT.into(),
            ..Default::default()
        }
    }
}

/// Works for adults show no picture nor synopsis outside the site.
fn cover_of(w: &Work) -> Option<Uuid> {
    w.cover_media_id
        .filter(|_| w.content_rating != ContentRating::Mature)
}

fn first_cover(works: &[Work]) -> Option<Uuid> {
    works.iter().find_map(cover_of)
}

fn described(text: &str, otherwise: String) -> String {
    let text = clip(text, MAX_SHARE_DESCRIPTION);
    if text.is_empty() {
        otherwise
    } else {
        text
    }
}

impl App {
    /// `path`: as in the address, without what comes after `?`.
    pub async fn shared_page(&self, path: &str) -> AppResult<SharedPage> {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let found = match parts[..] {
            [] => Some(self.page("", "Mangytoons — mangás, manhwas e manhuas", ABOUT)),
            ["catalogo"] => Some(self.page(
                "catalogo",
                "Catálogo — Mangytoons",
                "Todas as obras do Mangytoons, por gênero, tipo e situação.",
            )),
            ["calendario"] => Some(self.page(
                "calendario",
                "Calendário — Mangytoons",
                "Os capítulos que saem nos próximos dias no Mangytoons.",
            )),
            ["colecoes"] => Some(self.page(
                "colecoes",
                "Coleções — Mangytoons",
                "Seleções de mangás, manhwas e manhuas, da equipe e dos leitores.",
            )),
            ["sobre"] => Some(self.page("sobre", "Sobre — Mangytoons", ABOUT)),
            ["termos"] => Some(self.page(
                "termos",
                "Termos de uso — Mangytoons",
                "Regras de uso e contato do Mangytoons.",
            )),
            ["privacidade"] => Some(self.page(
                "privacidade",
                "Privacidade — Mangytoons",
                "O que o Mangytoons guarda sobre você, e por quê.",
            )),
            ["direitos-autorais"] => Some(self.page(
                "direitos-autorais",
                "Direitos autorais — Mangytoons",
                "Como pedir a retirada de uma obra publicada sem autorização.",
            )),
            ["obras", slug] => self.shared_work(slug).await?,
            ["ler", id] => match id.parse() {
                Ok(id) => self.shared_chapter(id).await?,
                Err(_) => None,
            },
            ["listas", id] => match id.parse() {
                Ok(id) => self.shared_list(id).await?,
                Err(_) => None,
            },
            ["colecoes", slug] => self.shared_collection(slug).await?,
            _ => None,
        };
        Ok(found.unwrap_or_else(SharedPage::plain))
    }

    fn page(&self, path: &str, title: &str, description: &str) -> SharedPage {
        SharedPage {
            title: title.into(),
            description: description.into(),
            path: Some(format!("/{path}")),
            index: true,
            ..Default::default()
        }
    }

    async fn shared_work(&self, slug: &str) -> AppResult<Option<SharedPage>> {
        let Some(w) = repos::works::find_by_slug(&self.db, slug)
            .await?
            .filter(Work::is_publicly_visible)
        else {
            return Ok(None);
        };
        let path = format!("/obras/{}", w.slug);
        if w.content_rating == ContentRating::Mature {
            return Ok(Some(SharedPage {
                title: format!("{} — {SITE}", w.title),
                description: "Obra para maiores de 18 anos.".into(),
                path: Some(path),
                ..Default::default()
            }));
        }
        let ids = [w.id];
        let (genres, authors, artists) = tokio::try_join!(
            repos::terms::for_works(&self.db, TaxonomyKind::Genre, &ids),
            repos::works::creators_for_works(&self.db, &ids, CreatorRole::Author),
            repos::works::creators_for_works(&self.db, &ids, CreatorRole::Artist),
        )?;
        let names = |m: &std::collections::HashMap<Uuid, Vec<domain::catalog::Creator>>| {
            m.get(&w.id).map_or(Value::Null, |c| {
                c.iter()
                    .map(|c| json!({ "@type": "Person", "name": c.name }))
                    .collect()
            })
        };
        let description = described(
            &w.shared_description(),
            format!("Leia {} no {SITE}.", w.title),
        );
        let mut data = json!({
            "@context": "https://schema.org",
            "@type": "ComicSeries",
            "name": w.title,
            "alternateName": w.alt_titles,
            "description": description,
            "author": names(&authors),
            "illustrator": names(&artists),
            "genre": genres.get(&w.id).map(|g| g.iter().map(|g| g.name.clone()).collect::<Vec<_>>()),
            "startDate": w.release_year.map(|y| y.to_string()),
            "inLanguage": "pt-BR",
        });
        if let Some(average) = rating::public_average(w.rating_sum, w.rating_count) {
            data["aggregateRating"] = json!({
                "@type": "AggregateRating",
                "ratingValue": average,
                "ratingCount": w.rating_count,
                "bestRating": rating::MAX_SCORE,
                "worstRating": rating::MIN_SCORE,
            });
        }
        if let Some(fields) = data.as_object_mut() {
            fields.retain(|_, v| !v.is_null() && v.as_array().is_none_or(|a| !a.is_empty()));
        }
        Ok(Some(SharedPage {
            title: format!("{} — {SITE}", w.shared_title()),
            description,
            path: Some(path),
            index: true,
            cover: w.cover_media_id,
            data: Some(data),
        }))
    }

    /// Never in search engines: only pictures, and the work is there.
    async fn shared_chapter(&self, id: Uuid) -> AppResult<Option<SharedPage>> {
        let Some(c) = repos::content::find_chapter(&self.db, id)
            .await?
            .filter(|c| c.deleted_at.is_none() && c.publication_status == ChapterStatus::Published)
        else {
            return Ok(None);
        };
        let Some(w) = repos::works::find_many(&self.db, &[c.work_id])
            .await?
            .into_iter()
            .find(Work::is_publicly_visible)
        else {
            return Ok(None);
        };
        let name = format!("Capítulo {}", c.display_number());
        let mature = w.content_rating == ContentRating::Mature;
        Ok(Some(SharedPage {
            title: format!("{name} — {} — {SITE}", w.title),
            description: if mature {
                "Obra para maiores de 18 anos.".into()
            } else if c.title.is_empty() {
                format!("Leia o capítulo {} de {}.", c.display_number(), w.title)
            } else {
                format!("Leia “{}”, de {}.", c.title, w.title)
            },
            path: Some(format!("/ler/{id}")),
            cover: cover_of(&w),
            ..Default::default()
        }))
    }

    /// Not in search engines: it carries the name of a person.
    async fn shared_list(&self, id: Uuid) -> AppResult<Option<SharedPage>> {
        let Some(list) = self.reading_list(&Actor::anonymous(), id).await? else {
            return Ok(None);
        };
        let previews = repos::reading_lists::previews(&self.db, &[id], 5).await?;
        let (count, works) = previews.get(&id).map_or((0, &[][..]), |(n, w)| (*n, w));
        Ok(Some(SharedPage {
            title: format!("{} — {SITE}", list.title),
            description: described(&list.description, counted("Lista", count)),
            path: Some(format!("/listas/{id}")),
            cover: first_cover(works),
            ..Default::default()
        }))
    }

    async fn shared_collection(&self, slug: &str) -> AppResult<Option<SharedPage>> {
        let Some(c) = self
            .collection(&Actor::anonymous(), None, Some(slug))
            .await?
        else {
            return Ok(None);
        };
        let works = repos::showcase::works_of(&self.db, &[c.id], true, 5).await?;
        let works = works.get(&c.id).map_or(&[][..], |w| w);
        Ok(Some(SharedPage {
            title: format!("{} — {SITE}", c.title),
            description: described(&c.description, format!("Coleção do {SITE}.")),
            path: Some(format!("/colecoes/{}", c.slug)),
            index: !works.is_empty(),
            cover: first_cover(works),
            data: None,
        }))
    }

    pub async fn sitemap(&self) -> AppResult<Vec<(String, NaiveDate)>> {
        Ok(repos::share::sitemap(&self.db).await?)
    }

    /// The bytes and the type of a cover, at an address that doesn't expire.
    pub async fn shared_cover(&self, id: Uuid) -> AppResult<(Vec<u8>, String)> {
        let media = repos::share::cover(&self.db, id)
            .await?
            .ok_or(AppError::NotFound("cover"))?;
        // the copy when there is one: messages refuse heavy pictures
        let (key, kind) = media
            .variants
            .iter()
            .rfind(|v| v.width <= COVER_WIDTH)
            .map_or((&media.storage_key, &media.content_type), |v| {
                (&v.storage_key, &v.content_type)
            });
        let bytes = self.storage.get(key).await.map_err(AppError::internal)?;
        Ok((bytes, kind.clone()))
    }
}

fn counted(what: &str, n: i64) -> String {
    format!("{what} com {n} {}.", if n == 1 { "obra" } else { "obras" })
}
