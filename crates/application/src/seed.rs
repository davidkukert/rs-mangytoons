//! Development seed orchestration.

use domain::validation::{normalize_email, validate_password};
use infrastructure::{crypto, images, repos, Db};

use crate::{content::UploadFile, AppError, AppResult};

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

/// Seven-segment glyphs for 0-9 (segments a..g).
const DIGITS: [u8; 10] = [0x3F, 0x06, 0x5B, 0x4F, 0x66, 0x6D, 0x7D, 0x07, 0x7F, 0x6F];

fn in_digit(d: u32, x: u32, y: u32, w: u32, h: u32) -> bool {
    let t = (w / 5).max(2);
    let seg = DIGITS[(d % 10) as usize];
    let half = h / 2;
    let on = |i: u8| seg & (1 << i) != 0;
    (on(0) && y < t)
        || (on(3) && y >= h - t)
        || (on(6) && y + t / 2 >= half && y < half + t / 2 + 1)
        || (on(5) && x < t && y < half)
        || (on(1) && x >= w - t && y < half)
        || (on(4) && x < t && y >= half)
        || (on(2) && x >= w - t && y >= half)
}

/// Draws a page: tinted background, a frame and the page number.
fn sample_page(hue: u8, number: u32, width: u32, height: u32) -> Vec<u8> {
    let text = number.to_string();
    let (dw, dh, gap) = (60, 110, 24);
    let total = text.len() as u32 * (dw + gap) - gap;
    let (ox, oy) = ((width - total) / 2, (height - dh) / 2);
    let bg = [
        235u8.saturating_sub(hue / 4),
        228,
        210u8.saturating_add(hue / 6),
    ];
    images::encode_png(width, height, |x, y| {
        if x < 12 || y < 12 || x >= width - 12 || y >= height - 12 {
            return [40, 40, 48];
        }
        if y >= oy && y < oy + dh && x >= ox && x < ox + total {
            let rel = x - ox;
            let idx = rel / (dw + gap);
            let dx = rel % (dw + gap);
            if dx < dw {
                let d = text.as_bytes()[idx as usize] - b'0';
                if in_digit(d as u32, dx, y - oy, dw, dh) {
                    return [30, 30, 36];
                }
            }
        }
        // soft diagonal pattern
        if (x + y) % 64 < 2 {
            return [
                bg[0].saturating_sub(18),
                bg[1].saturating_sub(18),
                bg[2].saturating_sub(18),
            ];
        }
        bg
    })
}

fn sample_cover(hue: u8, width: u32, height: u32) -> Vec<u8> {
    images::encode_png(width, height, |x, y| {
        let t = (y * 255 / height) as u8;
        let stripe = ((x / 24) % 2) as u8 * 12;
        [
            hue.wrapping_add(t / 3),
            80u8.saturating_add(t / 2),
            150u8.saturating_sub(t / 3) + stripe,
        ]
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
    for (i, (work_id, cover)) in works.into_iter().enumerate() {
        let hue = (i as u8).wrapping_mul(47);
        if cover.is_none() {
            let file = UploadFile {
                filename: Some("cover.png".into()),
                bytes: sample_cover(hue, 360, 540),
            };
            app.set_work_cover(&actor, work_id, file).await?;
            uploaded += 1;
        }
        let chapters = repos::content::empty_chapters(&app.db, work_id).await?;
        for chapter_id in chapters {
            let files = (1..=6)
                .map(|n| UploadFile {
                    filename: Some(format!("{n:03}.png")),
                    bytes: sample_page(hue, n, 400, 600),
                })
                .collect();
            uploaded += app.upload_pages(&actor, chapter_id, files).await?.len();
        }
    }
    Ok(uploaded)
}
