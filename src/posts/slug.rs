use rand::{RngCore, rngs::OsRng};

pub fn slugify_text(input: &str) -> String {
    let base = slug::slugify(input.trim());
    if base.is_empty() {
        format!("post-{}", random_hex(4))
    } else {
        base
    }
}

pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0_u8; bytes];
    OsRng.fill_bytes(&mut buffer);
    buffer
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
}

pub fn is_valid_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 100
        && value.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
        })
}

pub fn slug_candidate(base: &str, attempt: usize) -> String {
    if attempt == 0 {
        base.to_string()
    } else {
        format!("{base}-{}", attempt + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cyrillic_titles_are_transliterated() {
        let slug = slugify_text("Привет, мир");
        assert_eq!(slug, "privet-mir");
        assert!(is_valid_slug(&slug));
    }

    #[test]
    fn empty_titles_get_a_fallback_slug() {
        let slug = slugify_text("!!!");
        assert!(slug.starts_with("post-"));
        assert_eq!(slug.len(), "post-".len() + 8);
        assert!(is_valid_slug(&slug));
    }

    #[test]
    fn explicit_slugs_are_validated() {
        assert!(is_valid_slug("hello-world-2"));
        assert!(!is_valid_slug("Hello-World"));
        assert!(!is_valid_slug("hello--world"));
        assert!(!is_valid_slug("-hello"));
        assert!(!is_valid_slug("hello-"));
        assert!(!is_valid_slug(""));
        assert!(!is_valid_slug(&"a".repeat(101)));
    }

    #[test]
    fn collision_suffixes_are_generated() {
        assert_eq!(slug_candidate("hello", 0), "hello");
        assert_eq!(slug_candidate("hello", 1), "hello-2");
        assert_eq!(slug_candidate("hello", 2), "hello-3");
    }
}
