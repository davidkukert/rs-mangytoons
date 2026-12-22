//! Development seed orchestration.

use domain::validation::{normalize_email, validate_password};
use infrastructure::{crypto, repos, Db};

use crate::{content::UploadFile, seed_art, AppError, AppResult};

/// Inserts fictional catalog data (genres, creators, works, chapters).
pub async fn run(db: &Db) -> AppResult<()> {
    infrastructure::seed::seed_catalog(db).await?;
    tracing::info!("catalog seed applied");
    Ok(())
}

/// Outcome of [`ensure_admin`]. `generated_password` is only set when a new
/// account was created with a random password; show it once, never log it.
pub struct AdminSeed {
    pub email: String,
    pub created: bool,
    pub generated_password: Option<String>,
}

/// Creates the development administrator if it does not exist yet.
pub async fn ensure_admin(db: &Db, email: &str, password: Option<&str>) -> AppResult<AdminSeed> {
    let email = normalize_email(email);
    if repos::users::find_by_email(db, &email).await?.is_some() {
        return Ok(AdminSeed {
            email,
            created: false,
            generated_password: None,
        });
    }
    let (password, generated) = match password.filter(|p| !p.is_empty()) {
        Some(p) => (p.to_string(), false),
        None => (crypto::generate_token("dev"), true),
    };
    validate_password(&password)?;
    let hash = crypto::hash_password(&password).map_err(AppError::internal)?;
    let id = domain::new_id();
    let mut tx = db.begin().await?;
    repos::users::insert(
        &mut *tx,
        &repos::users::NewUser {
            id,
            email: &email,
            username: "admin",
            display_name: "Administrador",
            password_hash: &hash,
        },
    )
    .await?;
    for key in ["admin", "reader"] {
        let role = repos::roles::find_by_key(&mut *tx, key)
            .await?
            .ok_or_else(|| AppError::internal("role missing"))?;
        repos::roles::assign(&mut *tx, id, role.id, None).await?;
    }
    tx.commit().await?;
    Ok(AdminSeed {
        email,
        created: true,
        generated_password: generated.then_some(password),
    })
}

/// Uploads generated sample covers and pages for seeded works that have none,
/// through the regular use cases (validation, storage, audit).
pub async fn sample_media(app: &crate::App, admin_email: &str) -> AppResult<usize> {
    let admin = repos::users::find_by_email(&app.db, &normalize_email(admin_email))
        .await?
        .ok_or_else(|| AppError::internal("admin account missing"))?;
    let actor = crate::Actor {
        user_id: Some(admin.id),
        permissions: domain::Permission::ALL.iter().copied().collect(),
        ..crate::Actor::anonymous()
    };
    let works = repos::content::live_work_covers(&app.db).await?;
    let mut uploaded = 0;
    for (i, (work_id, cover, title)) in works.into_iter().enumerate() {
        let index = i as u32;
        if cover.is_none() {
            let file = UploadFile {
                filename: Some("cover.png".into()),
                bytes: seed_art::cover(&title, index, 360, 540),
            };
            app.set_work_cover(&actor, work_id, file).await?;
            uploaded += 1;
        }
        let chapters = repos::content::empty_chapters(&app.db, work_id).await?;
        for chapter_id in chapters {
            let files = (1..=6)
                .map(|n| UploadFile {
                    filename: Some(format!("{n:03}.png")),
                    bytes: seed_art::page(index, n, 400, 600),
                })
                .collect();
            uploaded += app
                .upload_pages(&actor, chapter_id, files, None)
                .await?
                .len();
        }
    }
    Ok(uploaded)
}
