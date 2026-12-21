//! Development seed orchestration.

use domain::validation::{normalize_email, validate_password};
use infrastructure::{crypto, repos, Db};

use crate::{AppError, AppResult};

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
