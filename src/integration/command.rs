use ::laravel::console::{Console, command};
use ::laravel::container::Inject;

use crate::integration::service::CloudflareService;

/// Reload trust proxies IPs and store in cache.
#[command("cloudflare:reload")]
pub async fn cloudflare_reload(console: &mut Console, cloudflare: Inject<CloudflareService>) -> u8 {
    if !cloudflare.enabled() {
        return 0;
    }

    match cloudflare.reload().await {
        Ok(_) => {
            console.info("Cloudflare's IP blocks have been reloaded.");

            0
        }
        Err(error) => {
            console.error(format!("Could not reload Cloudflare's IP blocks: {error}"));

            1
        }
    }
}

/// View list of trust proxies IPs stored in cache.
#[command("cloudflare:view")]
pub async fn cloudflare_view(console: &mut Console, cloudflare: Inject<CloudflareService>) -> u8 {
    match cloudflare.cached().await {
        Ok(proxies) => {
            console.table(
                ["Address"],
                proxies.unwrap_or_default().into_iter().map(|address| [address]),
            );

            0
        }
        Err(error) => {
            console.error(format!("Could not read Cloudflare's IP blocks from the cache: {error}"));

            1
        }
    }
}
