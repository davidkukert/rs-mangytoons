//! Pure validation helpers shared by use cases.

use crate::DomainError;

pub const PASSWORD_MIN_LEN: usize = 10;
pub const PASSWORD_MAX_LEN: usize = 128;

/// Converts arbitrary text into a URL slug (`"Olá, Mundo!" -> "ola-mundo"`).
pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut dash = false;
    for ch in input.chars().flat_map(fold_accent) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out.truncate(120);
    while out.ends_with('-') {
        out.pop();
    }
    out
}

pub(crate) fn fold_accent(c: char) -> impl Iterator<Item = char> {
    let mapped = match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        other => other,
    };
    std::iter::once(mapped)
}

pub fn is_valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 120
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && !slug.contains("--")
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub fn validate_slug(field: &str, slug: &str) -> Result<(), DomainError> {
    if is_valid_slug(slug) {
        Ok(())
    } else {
        Err(DomainError::invalid(
            field,
            "use lowercase letters, digits and single hyphens",
        ))
    }
}

pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

pub fn validate_email(email: &str) -> Result<(), DomainError> {
    let email = email.trim();
    let valid = email.len() <= 254
        && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !email.chars().any(char::is_whitespace)
                && email.matches('@').count() == 1
        });
    if valid {
        Ok(())
    } else {
        Err(DomainError::invalid("email", "invalid e-mail address"))
    }
}

pub fn validate_username(username: &str) -> Result<(), DomainError> {
    let ok = (3..=32).contains(&username.len())
        && username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'));
    if ok {
        Ok(())
    } else {
        Err(DomainError::invalid(
            "username",
            "3-32 characters: letters, digits, '_', '.', '-'",
        ))
    }
}

pub fn validate_password(password: &str) -> Result<(), DomainError> {
    let len = password.chars().count();
    if len < PASSWORD_MIN_LEN {
        return Err(DomainError::invalid(
            "password",
            format!("must have at least {PASSWORD_MIN_LEN} characters"),
        ));
    }
    if len > PASSWORD_MAX_LEN {
        return Err(DomainError::invalid(
            "password",
            format!("must have at most {PASSWORD_MAX_LEN} characters"),
        ));
    }
    let has_letter = password.chars().any(char::is_alphabetic);
    let has_other = password.chars().any(|c| !c.is_alphabetic());
    if !(has_letter && has_other) {
        return Err(DomainError::invalid(
            "password",
            "must mix letters with digits or symbols",
        ));
    }
    Ok(())
}

/// Validates trimmed text length in characters.
pub fn validate_len(field: &str, value: &str, min: usize, max: usize) -> Result<(), DomainError> {
    let n = value.trim().chars().count();
    if n < min || n > max {
        Err(DomainError::invalid(
            field,
            format!("must have between {min} and {max} characters"),
        ))
    } else {
        Ok(())
    }
}

/// BCP-47-ish language code: `ja`, `pt-BR`, `zh-Hant`.
pub fn validate_language(field: &str, code: &str) -> Result<(), DomainError> {
    let mut parts = code.split('-');
    let primary = parts.next().unwrap_or_default();
    let ok_primary =
        (2..=3).contains(&primary.len()) && primary.chars().all(|c| c.is_ascii_lowercase());
    let rest: Vec<&str> = parts.collect();
    let ok_rest = rest.len() <= 1
        && rest
            .iter()
            .all(|p| (2..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()));
    if ok_primary && ok_rest {
        Ok(())
    } else {
        Err(DomainError::invalid(
            field,
            "invalid language code (e.g. 'ja', 'pt-BR')",
        ))
    }
}

pub fn validate_country(field: &str, code: &str) -> Result<(), DomainError> {
    if code.len() == 2 && code.chars().all(|c| c.is_ascii_uppercase()) {
        Ok(())
    } else {
        Err(DomainError::invalid(
            field,
            "use an ISO 3166-1 alpha-2 code (e.g. 'JP')",
        ))
    }
}

/// Removes blanks and duplicates (case-insensitive), preserving order.
pub fn clean_list(values: &[String], max_items: usize, max_len: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    values
        .iter()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && v.chars().count() <= max_len)
        .filter(|v| seen.insert(v.to_lowercase()))
        .take(max_items)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_handles_accents_and_symbols() {
        assert_eq!(slugify("Olá, Mundo!"), "ola-mundo");
        assert_eq!(slugify("  A Lâmina -- do Céu 2 "), "a-lamina-do-ceu-2");
        assert_eq!(slugify("!!!"), "");
        assert!(is_valid_slug(&slugify("Ação & Aventura")));
    }

    #[test]
    fn slug_validation() {
        assert!(is_valid_slug("one-piece-2"));
        assert!(!is_valid_slug("Bad Slug"));
        assert!(!is_valid_slug("-x"));
        assert!(!is_valid_slug("a--b"));
    }

    #[test]
    fn email_validation() {
        assert!(validate_email("reader@example.com").is_ok());
        assert!(validate_email("no-at.example.com").is_err());
        assert!(validate_email("a@b").is_err());
        assert!(validate_email("a b@c.com").is_err());
        assert_eq!(normalize_email("  Foo@Bar.COM "), "foo@bar.com");
    }

    #[test]
    fn password_policy() {
        assert!(validate_password("short1").is_err());
        assert!(validate_password("onlyletterslong").is_err());
        assert!(validate_password("letters-and-123").is_ok());
    }

    #[test]
    fn language_codes() {
        assert!(validate_language("l", "ja").is_ok());
        assert!(validate_language("l", "pt-BR").is_ok());
        assert!(validate_language("l", "PT").is_err());
        assert!(validate_language("l", "pt-BR-x").is_err());
    }

    #[test]
    fn clean_list_dedupes() {
        let v = vec!["  A ".into(), "a".into(), "".into(), "B".into()];
        assert_eq!(clean_list(&v, 10, 50), vec!["A", "B"]);
    }
}
