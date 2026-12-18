use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

/// Registers the `kobikom` config section and the `kobikom:check` command.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(kobikom_laravel::KobikomServiceProvider);
/// })
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct KobikomServiceProvider;

impl ServiceProvider for KobikomServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
