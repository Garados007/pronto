//! Shared helpers for the unit tests.
//!
//! Tests that need a database are marked `#[ignore]` and expect `DATABASE_URL`
//! to point to an empty (or test-only) PostgreSQL database. Run them with
//! `cargo test -- --include-ignored`.

use std::env;
use std::sync::Once;
use uuid::Uuid;

/// A token that is listed in the generated token file.
pub const TEST_TOKEN: &str = "test-token";

static ENV: Once = Once::new();
static DB: Once = Once::new();

/// Writes a token file and points `TOKEN_FILE` to it.
pub fn init_env() {
    ENV.call_once(|| {
        let path = env::temp_dir().join(format!("pronto-test-tokens-{}.txt", std::process::id()));
        std::fs::write(&path, format!("# test tokens\n\n{}\nsecond-token\n", TEST_TOKEN))
            .expect("cannot write test token file");
        env::set_var("TOKEN_FILE", &path);
    });
}

/// Connects to the test database and runs all migrations.
pub fn init_db() {
    init_env();
    DB.call_once(|| {
        assert!(
            env::var("DATABASE_URL").is_ok(),
            "DATABASE_URL must be set to run database tests"
        );
        crate::db::init();
    });
}

/// Returns a unique string so tests sharing a database don't see each other's data.
pub fn unique(prefix: &str) -> String {
    format!("{}-{}", prefix, Uuid::new_v4().simple())
}
