use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;

laravel::db::migrations!(fn migrations = "tests/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("GLOBALID_APP_NAME", "laravel")
        .with_env("DATABASE_URL", "sqlite::memory:")
        .with_migrations(migrations())
        .refresh_database()
        .with_providers(|providers| {
            providers.add(globalid::GlobalIdServiceProvider);
        })
}

#[allow(dead_code)]
pub fn create() -> Application {
    configure().create()
}
