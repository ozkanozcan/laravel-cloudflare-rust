use std::future::Future;

use ::laravel::config::{Config, Env};
use ::laravel::container::Registrar;
use ::laravel::foundation::ServiceProvider;

use crate::integration::config::CloudflareConfig;
use crate::integration::middleware::{cloudflare_client_ip, trust_cloudflare_proxies};
use crate::integration::service::{CloudflareService, boxed_loader};
use crate::ranges::Ranges;

/// Registers the `laravelcloudflare` config section, the [`CloudflareService`] singleton, the
/// `cloudflare:reload` and `cloudflare:view` commands, the client IP middleware (when `replace_ip`
/// is on) and the daily reload (when `LARAVEL_CLOUDFLARE_SCHEDULE` is on).
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_cloudflare::CloudflareServiceProvider::default());
/// })
/// ```
#[derive(Clone, Default)]
pub struct CloudflareServiceProvider {
    loader: Option<crate::integration::service::Loader>,
}

impl std::fmt::Debug for CloudflareServiceProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareServiceProvider")
            .field("custom_loader", &self.loader.is_some())
            .finish()
    }
}

impl CloudflareServiceProvider {
    /// Use your own source for the proxy list instead of Cloudflare, like
    /// `LaravelCloudflare::getProxiesUsing()`. The loader runs on `cloudflare:reload` and on a cache
    /// miss.
    ///
    /// ```ignore
    /// providers.add(CloudflareServiceProvider::default().get_proxies_using(|| async {
    ///     Ok(vec!["173.245.48.0/20".to_owned()])
    /// }));
    /// ```
    #[must_use]
    pub fn get_proxies_using<F, Fut>(mut self, loader: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = crate::Result<Vec<String>>> + Send + 'static,
    {
        self.loader = Some(boxed_loader(loader));
        self
    }
}

impl ServiceProvider for CloudflareServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        let settings = app.config().section::<CloudflareConfig>().clone();
        let loader = self.loader.clone();
        let service_settings = settings.clone();

        app.singleton(move |_app| {
            let service = CloudflareService::from_config(&service_settings, loader.clone());

            async move { Ok(service?) }
        });

        if settings.enabled && settings.replace_ip {
            app.middleware().append(cloudflare_client_ip);
        }

        if settings.enabled && settings.trust_proxies {
            let mut ranges = Ranges::bundled();

            match Ranges::parse(&settings.proxies) {
                Ok(extra) => ranges.extend(&extra),
                Err(error) => {
                    tracing::warn!(error = %error, "[LaravelCloudflare] Ignoring invalid LARAVEL_CLOUDFLARE_PROXIES")
                }
            }

            if let Err(error) = trust_cloudflare_proxies(app.middleware(), &ranges) {
                tracing::warn!(error = %error, "[LaravelCloudflare] Cloudflare proxies are not trusted");
            }
        }

        if settings.enabled && settings.schedule {
            app.schedule().command("cloudflare:reload").daily();
        }

        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
