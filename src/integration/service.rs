use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use ::laravel::cache;

use crate::client::CloudflareProxies;
use crate::integration::config::CloudflareConfig;
use crate::ranges::{IpVersion, Ranges};

/// How long a parsed copy of the ranges is reused inside one process before the cache is read again.
const LOCAL_TTL: Duration = Duration::from_secs(60);

pub(crate) type Loader =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = crate::Result<Vec<String>>> + Send>> + Send + Sync>;

type LocalRanges = Option<(Instant, Arc<Ranges>)>;

/// Loads, caches and serves Cloudflare's proxies: `LaravelCloudflare::getProxies()` plus the cache
/// handling of the `Reload` and `View` commands and the middleware.
///
/// Resolve it with `Inject<CloudflareService>`. Override how the list is loaded with
/// [`CloudflareServiceProvider::get_proxies_using`](super::CloudflareServiceProvider::get_proxies_using).
#[derive(Clone)]
pub struct CloudflareService {
    client: CloudflareProxies,
    loader: Option<Loader>,
    enabled: bool,
    replace_ip: bool,
    cache_key: String,
    ttl: Duration,
    extra: Ranges,
    local: Arc<Mutex<LocalRanges>>,
}

impl std::fmt::Debug for CloudflareService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CloudflareService")
            .field("enabled", &self.enabled)
            .field("replace_ip", &self.replace_ip)
            .field("cache_key", &self.cache_key)
            .field("custom_loader", &self.loader.is_some())
            .finish_non_exhaustive()
    }
}

impl CloudflareService {
    pub(crate) fn from_config(config: &CloudflareConfig, loader: Option<Loader>) -> crate::Result<Self> {
        Ok(Self {
            client: CloudflareProxies::new(config.client_config())?,
            loader,
            enabled: config.enabled,
            replace_ip: config.replace_ip,
            cache_key: config.cache.clone(),
            ttl: config.cache_ttl.into(),
            extra: Ranges::parse(&config.proxies)?,
            local: Arc::default(),
        })
    }

    /// Whether the package is enabled (`LARAVEL_CLOUDFLARE_ENABLED`).
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Whether the middleware replaces `request.ip()` (`LARAVEL_CLOUDFLARE_REPLACE_IP`).
    #[must_use]
    pub fn replace_ip(&self) -> bool {
        self.replace_ip
    }

    /// The cache key the proxies are stored under.
    #[must_use]
    pub fn cache_key(&self) -> &str {
        &self.cache_key
    }

    /// The proxies of your own that are trusted next to Cloudflare (`LARAVEL_CLOUDFLARE_PROXIES`).
    #[must_use]
    pub fn extra_proxies(&self) -> &Ranges {
        &self.extra
    }

    /// Get the proxies addresses from Cloudflare, or from the custom loader when one is set
    /// (`LaravelCloudflare::getProxies()`). Nothing is cached.
    ///
    /// # Errors
    ///
    /// The loader's error, or [`Error`](crate::Error) when Cloudflare cannot be reached.
    pub async fn get_proxies(&self) -> crate::Result<Vec<String>> {
        match &self.loader {
            Some(loader) => loader().await,
            None => self.client.load(IpVersion::Any).await,
        }
    }

    /// Reload the proxies and store them in the cache, as `cloudflare:reload` does.
    ///
    /// # Errors
    ///
    /// Fails when the proxies cannot be loaded or when the cache cannot be written.
    pub async fn reload(&self) -> ::laravel::Result<Vec<String>> {
        let proxies = self.get_proxies().await?;

        // Refuse to cache a list that does not parse, it would otherwise break every request.
        Ranges::parse(&proxies)?;

        cache::put(&self.cache_key, &proxies, self.ttl).await?;
        self.forget_local();

        Ok(proxies)
    }

    /// The proxies stored in the cache, if any (`cloudflare:view`).
    ///
    /// # Errors
    ///
    /// Fails when the cache cannot be read.
    pub async fn cached(&self) -> ::laravel::Result<Option<Vec<String>>> {
        cache::get::<Vec<String>>(&self.cache_key).await
    }

    /// The ranges the middleware trusts: Cloudflare's proxies from the cache (loaded and cached on a
    /// miss, like `Cache::rememberForever` in the PHP middleware) merged with
    /// [`extra_proxies`](Self::extra_proxies).
    ///
    /// When Cloudflare cannot be reached and nothing is cached, the ranges bundled with the crate
    /// are used, so a network failure never turns every request into an error. That fallback is not
    /// cached.
    pub async fn ranges(&self) -> Arc<Ranges> {
        if let Some(ranges) = self.local_ranges() {
            return ranges;
        }

        let mut ranges = match self.cloudflare_ranges().await {
            Ok(ranges) => ranges,
            Err(error) => {
                tracing::warn!(error = %error, "[LaravelCloudflare] Using the bundled Cloudflare ranges");

                Ranges::bundled()
            }
        };
        ranges.extend(&self.extra);

        let ranges = Arc::new(ranges);

        if let Some(mut local) = self.lock_local() {
            *local = Some((Instant::now(), Arc::clone(&ranges)));
        }

        ranges
    }

    async fn cloudflare_ranges(&self) -> ::laravel::Result<Ranges> {
        if let Some(cached) = self.cached().await?
            && let Ok(ranges) = Ranges::parse(&cached)
            && !ranges.is_empty()
        {
            return Ok(ranges);
        }

        Ok(Ranges::parse(self.reload().await?)?)
    }

    fn local_ranges(&self) -> Option<Arc<Ranges>> {
        let local = self.lock_local()?;
        let (loaded, ranges) = local.as_ref()?;

        (loaded.elapsed() < LOCAL_TTL).then(|| Arc::clone(ranges))
    }

    fn forget_local(&self) {
        if let Some(mut local) = self.lock_local() {
            *local = None;
        }
    }

    fn lock_local(&self) -> Option<MutexGuard<'_, LocalRanges>> {
        self.local.lock().ok()
    }
}

pub(crate) fn boxed_loader<F, Fut>(loader: F) -> Loader
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output = crate::Result<Vec<String>>> + Send + 'static,
{
    Arc::new(move || Box::pin(loader()))
}
