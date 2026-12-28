pub mod extractor;
pub mod generic;
pub mod idlix;
pub mod kusonime;
pub mod lk21;
pub mod otakudesu;

use url::Url;

use crate::config;
use crate::db::Database;
use crate::error::CoreError;
use crate::models::{MediaItem, ScrapingSource, StreamSource};

/// Abstraction for all media scraping providers.
#[allow(async_fn_in_trait)]
pub trait MediaProvider: Send + Sync {
    async fn search(
        &self,
        db: &Database,
        client: &reqwest::Client,
        source: &ScrapingSource,
        query: &str,
        page: u32,
    ) -> Result<Vec<MediaItem>, CoreError>;

    async fn get_latest(
        &self,
        db: &Database,
        client: &reqwest::Client,
        source: &ScrapingSource,
        page: u32,
    ) -> Result<Vec<MediaItem>, CoreError>;

    async fn get_detail(
        &self,
        db: &Database,
        client: &reqwest::Client,
        source: &ScrapingSource,
        page_url: &str,
    ) -> Result<MediaItem, CoreError>;

    async fn get_streams(
        &self,
        db: &Database,
        client: &reqwest::Client,
        source: &ScrapingSource,
        page_url: &str,
    ) -> Result<Vec<StreamSource>, CoreError>;
}

/// Performs an HTTP GET and auto-updates `base_url` in SQLite if redirected to a different host
/// and `auto_save_redirect` is enabled.
pub async fn fetch_html_with_redirect_check(
    db: &Database,
    client: &reqwest::Client,
    source: &ScrapingSource,
    target_url: &str,
) -> Result<(String, String), CoreError> {
    let parsed_target = config::validate_http_url(target_url)?;
    let resp = client.get(parsed_target).send().await?.error_for_status()?;
    let final_url = resp.url().clone();

    if let Ok(orig_base) = Url::parse(&source.base_url) {
        let final_origin = final_url.origin().ascii_serialization();
        let orig_origin = orig_base.origin().ascii_serialization();
        if final_origin != "null" && final_origin != orig_origin {
            let auto_save = config::get_setting(db, "auto_save_redirect")?
                .map(|v| v.eq_ignore_ascii_case("true"))
                .unwrap_or(true);
            if auto_save {
                let _ = config::update_source_url(db, &source.source_id, &final_origin);
            }
        }
    }

    let final_url_str = final_url.to_string();
    let html = resp.text().await?;
    Ok((html, final_url_str))
}
