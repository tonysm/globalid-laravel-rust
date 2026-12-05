use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::locator::Locators;

/// Registers GlobalID with a Laravel application.
///
/// ```no_run
/// use laravel::Application;
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(globalid::GlobalIdServiceProvider);
///     });
/// ```
///
/// The application won't boot when the [app name](crate::GlobalIdConfig::app_name) isn't valid
/// as the host of a `gid://` URI.
pub struct GlobalIdServiceProvider;

impl ServiceProvider for GlobalIdServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.instance(Locators::new());
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        crate::config::app_name(app.config())?;

        Ok(())
    }
}
