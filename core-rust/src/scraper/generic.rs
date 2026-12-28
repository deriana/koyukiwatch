use scraper::{Html, Selector};
use url::Url;

use crate::config;
use crate::db::Database;
use crate::error::CoreError;
use crate::models::{MediaItem, ScrapingSource, StreamSource};
use crate::scraper::extractor::extract_streams_from_html;
use crate::scraper::{fetch_html_with_redirect_check, MediaProvider};

/// Generic CSS-selector HTML scraper driven by `ScrapingSource` configuration.
pub struct GenericHtmlProvider {
    pub user_agent: String,
}

impl GenericHtmlProvider {
    pub fn new(user_agent: impl Into<String>) -> Self {
        Self {
            user_agent: user_agent.into(),
        }
    }
}

impl MediaProvider for GenericHtmlProvider {
    async fn search(
        &self,
        db: &Database,
        client: &reqwest::Client,
        source: &ScrapingSource,
        query: &str,
        page: u32,
    ) -> Result<Vec<MediaItem>, CoreError> {
        if !source.is_enabled {
            return Err(CoreError::Config {
                msg: format!("Scraping source '{}' is disabled", source.source_id),
            });
        }
        if source.base_url.trim().is_empty() {
            return Err(CoreError::Config {
                msg: format!("Scraping source '{}' has empty base_url", source.source_id),
            });
        }

        let base = config::validate_http_url(&source.base_url)?;
        let encoded_query = url_encode(query);
        let path = source
            .search_path_template
            .replace("{query}", &encoded_query)
            .replace("{page}", &page.to_string());

        let target_url = base.join(&path)?;
        let (html, final_url) =
            fetch_html_with_redirect_check(db, client, source, target_url.as_str()).await?;

        parse_media_list(&html, &final_url, source)
    }

    async fn get_latest(
        &self,
        db: &Database,
        client: &reqwest::Client,
        source: &ScrapingSource,
        page: u32,
    ) -> Result<Vec<MediaItem>, CoreError> {
        if !source.is_enabled || source.base_url.trim().is_empty() {
            return Err(CoreError::Config {
                msg: format!("Scraping source '{}' is not configured", source.source_id),
            });
        }
        let base = config::validate_http_url(&source.base_url)?;
        let target_url = if page > 1 {
            base.join(&format!("/page/{page}/"))?
        } else {
            base
        };
        let (html, final_url) =
            fetch_html_with_redirect_check(db, client, source, target_url.as_str()).await?;

        parse_media_list(&html, &final_url, source)
    }

    async fn get_detail(
        &self,
        db: &Database,
        client: &reqwest::Client,
        source: &ScrapingSource,
        page_url: &str,
    ) -> Result<MediaItem, CoreError> {
        let (html, final_url) =
            fetch_html_with_redirect_check(db, client, source, page_url).await?;
        let document = Html::parse_document(&html);

        let title_sel_str = source
            .title_selector
            .as_deref()
            .unwrap_or("h1, h2.title, title");
        let title_sel = Selector::parse(title_sel_str).map_err(|e| CoreError::Parse {
            msg: format!("Invalid title_selector '{title_sel_str}': {e:?}"),
        })?;

        let raw_title = document
            .select(&title_sel)
            .next()
            .map(|el| el.text().collect::<Vec<_>>().join(" ").trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Untitled".to_string());

        let poster_sel_str = source
            .poster_selector
            .as_deref()
            .unwrap_or("meta[property='og:image'], img");
        let thumbnail_url = Selector::parse(poster_sel_str).ok().and_then(|sel| {
            document.select(&sel).next().and_then(|el| {
                el.value()
                    .attr("content")
                    .or_else(|| el.value().attr("src"))
                    .or_else(|| el.value().attr("data-src"))
                    .map(|u| resolve_against(&final_url, u))
            })
        });

        Ok(MediaItem {
            media_id: stable_media_id(&source.source_id, &final_url),
            source_id: source.source_id.clone(),
            raw_title,
            page_url: final_url,
            thumbnail_url,
            category: source.category.clone(),
        })
    }

    async fn get_streams(
        &self,
        db: &Database,
        client: &reqwest::Client,
        source: &ScrapingSource,
        page_url: &str,
    ) -> Result<Vec<StreamSource>, CoreError> {
        let (html, final_url) =
            fetch_html_with_redirect_check(db, client, source, page_url).await?;
        Ok(extract_streams_from_html(&html, &final_url, &self.user_agent))
    }
}

/// Parses a list of `MediaItem`s from HTML using CSS selectors defined on `ScrapingSource`.
pub fn parse_media_list(
    html: &str,
    base_url: &str,
    source: &ScrapingSource,
) -> Result<Vec<MediaItem>, CoreError> {
    let document = Html::parse_document(html);

    let item_sel_str = source
        .item_selector
        .as_deref()
        .unwrap_or("article, .post, .item");
    let title_sel_str = source
        .title_selector
        .as_deref()
        .unwrap_or("h2, h3, .title, a");
    let link_sel_str = source.link_selector.as_deref().unwrap_or("a");
    let poster_sel_str = source.poster_selector.as_deref().unwrap_or("img");

    let item_sel = Selector::parse(item_sel_str).map_err(|e| CoreError::Parse {
        msg: format!("Invalid item_selector '{item_sel_str}': {e:?}"),
    })?;
    let title_sel = Selector::parse(title_sel_str).map_err(|e| CoreError::Parse {
        msg: format!("Invalid title_selector '{title_sel_str}': {e:?}"),
    })?;
    let link_sel = Selector::parse(link_sel_str).map_err(|e| CoreError::Parse {
        msg: format!("Invalid link_selector '{link_sel_str}': {e:?}"),
    })?;
    let poster_sel = Selector::parse(poster_sel_str).map_err(|e| CoreError::Parse {
        msg: format!("Invalid poster_selector '{poster_sel_str}': {e:?}"),
    })?;

    let mut items = Vec::new();
    for element in document.select(&item_sel) {
        let link_href = element
            .select(&link_sel)
            .next()
            .and_then(|el| el.value().attr("href"))
            .or_else(|| element.value().attr("href"));

        let Some(href) = link_href else {
            continue;
        };
        let page_url = resolve_against(base_url, href);

        let raw_title = element
            .select(&title_sel)
            .next()
            .map(|el| el.text().collect::<Vec<_>>().join(" "))
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");

        if raw_title.is_empty() {
            continue;
        }

        let thumbnail_url = element.select(&poster_sel).next().and_then(|el| {
            el.value()
                .attr("src")
                .or_else(|| el.value().attr("data-src"))
                .map(|src| resolve_against(base_url, src))
        });

        items.push(MediaItem {
            media_id: stable_media_id(&source.source_id, &page_url),
            source_id: source.source_id.clone(),
            raw_title,
            page_url,
            thumbnail_url,
            category: source.category.clone(),
        });
    }

    Ok(items)
}

fn resolve_against(base_url: &str, relative: &str) -> String {
    if let Ok(base) = Url::parse(base_url) {
        if let Ok(joined) = base.join(relative.trim()) {
            return joined.to_string();
        }
    }
    relative.trim().to_string()
}

/// Deterministic FNV-1a 64-bit hex ID based on `source_id` + `page_url`.
pub fn stable_media_id(source_id: &str, page_url: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in source_id.as_bytes().iter().chain(b":").chain(page_url.as_bytes()) {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{source_id}_{hash:016x}")
}

fn url_encode(input: &str) -> String {
    url::form_urlencoded::byte_serialize(input.as_bytes()).collect()
}
