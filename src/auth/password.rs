use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};

use crate::error::{ApiError, ApiResult};

pub async fn hash_password(password: String) -> ApiResult<String> {
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|hash| hash.to_string())
            .map_err(ApiError::internal)
    })
    .await
    .map_err(ApiError::internal)?
}

pub async fn verify_password(password: String, password_hash: String) -> bool {
    tokio::task::spawn_blocking(move || {
        let Ok(parsed) = PasswordHash::new(&password_hash) else {
            return false;
        };
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
    .await
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hashes_are_salted() {
        let first = hash_password("correct horse battery".to_string())
            .await
            .unwrap();
        let second = hash_password("correct horse battery".to_string())
            .await
            .unwrap();
        assert_ne!(first, second);
    }

    #[tokio::test]
    async fn verification_works() {
        let hash = hash_password("correct horse battery".to_string())
            .await
            .unwrap();
        assert!(verify_password("correct horse battery".to_string(), hash.clone()).await);
        assert!(!verify_password("wrong password".to_string(), hash).await);
    }
}
