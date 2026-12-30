use std::collections::{HashMap, HashSet};

use scraper::{Html, Selector};
use url::Url;

use crate::error::CoreError;
use crate::models::{
    BatchQualityGroup, DownloadMirrorLink, EpisodeEntry, EpisodeStreamInfo, GenreItem,
    HomeCardItem, HomeRow, MediaDetailResponse, MirrorStreamOption,
};
use crate::scraper::extractor::extract_streams_from_html;
use crate::scraper::generic::stable_media_id;

/// Parses LK21 (`MuviPro` WordPress theme) home rows: `div.home-widget` carousels + Latest Movie grid + Most View sidebar.
pub fn parse_home_rows(html: &str, base_url: &str, source_id: &str) -> Vec<HomeRow> {
    let document = Html::parse_document(html);
    let mut rows = Vec::new();

    // 1. Module carousels (Upload Terupdate, Serial Terbaru, Episode Terbaru)
    if let (Ok(widget_sel), Ok(title_sel), Ok(item_sel), Ok(a_sel), Ok(img_sel), Ok(qual_sel), Ok(rate_sel)) = (
        Selector::parse("div.home-widget"),
        Selector::parse("h3.homemodule-title"),
        Selector::parse("div.gmr-item-modulepost"),
        Selector::parse("a[href]"),
        Selector::parse("img"),
        Selector::parse("div.gmr-quality-item"),
        Selector::parse("div.gmr-rating-item"),
    ) {
        for (idx, widget) in document.select(&widget_sel).enumerate() {
            let title = widget
                .select(&title_sel)
                .next()
                .map(clean_text)
                .unwrap_or_default();
            if title.is_empty() {
                continue;
            }
            let mut items = Vec::new();
            for item in widget.select(&item_sel) {
                let Some(a) = item.select(&a_sel).next() else {
                    continue;
                };
                let Some(href) = a.value().attr("href") else {
                    continue;
                };
                let raw_title = extract_title_from_anchor(&a, &item, &img_sel);
                if raw_title.is_empty() {
                    continue;
                }
                let page_url = resolve_url(base_url, href);
                let thumbnail_url = item
                    .select(&img_sel)
                    .next()
                    .and_then(|img| img.value().attr("src").or_else(|| img.value().attr("data-src")))
                    .map(|src| resolve_url(base_url, src));
                let badge = item
                    .select(&qual_sel)
                    .next()
                    .map(clean_text)
                    .filter(|s| !s.is_empty());
                let rating = item
                    .select(&rate_sel)
                    .next()
                    .map(clean_text)
                    .filter(|s| !s.is_empty())
                    .map(|r| format!("★ {r}"));
                let category = infer_category(&page_url);

                items.push(HomeCardItem {
                    media_id: stable_media_id(source_id, &page_url),
                    source_id: source_id.to_string(),
                    category: category.to_string(),
                    raw_title,
                    page_url,
                    thumbnail_url,
                    badge,
                    subtitle_meta: rating,
                });
            }
            if !items.is_empty() {
                let slug = to_slug(&title);
                let more = if title.to_lowercase().contains("serial") {
                    "/api/v1/movies/catalog?type=series"
                } else {
                    "/api/v1/movies/catalog?type=movie"
                };
                rows.push(HomeRow {
                    row_id: format!("lk21_{idx}_{slug}"),
                    title,
                    kind: "remote_carousel".to_string(),
                    source_id: Some(source_id.to_string()),
                    more_endpoint: Some(more.to_string()),
                    items,
                });
            }
        }
    }

    // 2. Latest Movie grid (`#gmr-main-load article.item-infinite`)
    let latest = parse_article_cards(html, base_url, source_id);
    if !latest.is_empty() {
        rows.push(HomeRow {
            row_id: "lk21_latest_movies".to_string(),
            title: "Latest Movies".to_string(),
            kind: "remote_carousel".to_string(),
            source_id: Some(source_id.to_string()),
            more_endpoint: Some("/api/v1/movies/catalog?type=movie".to_string()),
            items: latest,
        });
    }

    rows
}

/// Parses standard LK21 archive/search/genre card grid (`article.item-infinite`).
pub fn parse_article_cards(html: &str, base_url: &str, source_id: &str) -> Vec<HomeCardItem> {
    let document = Html::parse_document(html);
    let (Ok(art_sel), Ok(title_sel), Ok(img_sel), Ok(qual_sel), Ok(rate_sel), Ok(dur_sel)) = (
        Selector::parse("article.item-infinite"),
        Selector::parse("h2.entry-title a"),
        Selector::parse("div.content-thumbnail img"),
        Selector::parse("div.gmr-quality-item"),
        Selector::parse("div.gmr-rating-item"),
        Selector::parse("div.gmr-duration-item"),
    ) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for art in document.select(&art_sel) {
        let Some(a) = art.select(&title_sel).next() else {
            continue;
        };
        let Some(href) = a.value().attr("href") else {
            continue;
        };
        let raw_title = clean_text(a);
        if raw_title.is_empty() {
            continue;
        }
        let page_url = resolve_url(base_url, href);
        let thumbnail_url = art
            .select(&img_sel)
            .next()
            .and_then(|img| img.value().attr("src").or_else(|| img.value().attr("data-src")))
            .map(|src| resolve_url(base_url, src));
        let badge = art
            .select(&qual_sel)
            .next()
            .map(clean_text)
            .filter(|s| !s.is_empty());
        let rating = art
            .select(&rate_sel)
            .next()
            .map(clean_text)
            .filter(|s| !s.is_empty());
        let duration = art
            .select(&dur_sel)
            .next()
            .map(clean_text)
            .filter(|s| !s.is_empty());
        let subtitle_meta = match (rating, duration) {
            (Some(r), Some(d)) => Some(format!("★ {r} • {d}")),
            (Some(r), None) => Some(format!("★ {r}")),
            (None, Some(d)) => Some(d),
            (None, None) => None,
        };
        let category = infer_category(&page_url);

        items.push(HomeCardItem {
            media_id: stable_media_id(source_id, &page_url),
            source_id: source_id.to_string(),
            category: category.to_string(),
            raw_title,
            page_url,
            thumbnail_url,
            badge,
            subtitle_meta,
        });
    }
    items
}

/// Parses LK21 genre links from navigation/home HTML (`a[href*='/genre/']`).
pub fn parse_genre_list(html: &str, base_url: &str, source_id: &str) -> Vec<GenreItem> {
    let document = Html::parse_document(html);
    let Ok(a_sel) = Selector::parse("a[href*='/genre/']") else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for a in document.select(&a_sel) {
        let Some(href) = a.value().attr("href") else {
            continue;
        };
        let url = resolve_url(base_url, href);
        let slug = url
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_string();
        if slug.is_empty() || slug == "genre" || !seen.insert(slug.clone()) {
            continue;
        }
        let name = clean_text(a);
        if name.is_empty() {
            continue;
        }
        items.push(GenreItem {
            slug,
            name,
            source_id: source_id.to_string(),
            category: "movie".to_string(),
            url,
        });
    }
    items
}

/// Parses an LK21 movie or TV series detail page (`/{slug}/` or `/tv/{slug}/`).
pub fn parse_detail(html: &str, page_url: &str, source_id: &str) -> MediaDetailResponse {
    let document = Html::parse_document(html);

    let raw_title = Selector::parse("h1.entry-title")
        .ok()
        .and_then(|sel| document.select(&sel).next().map(clean_text))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Untitled".to_string());

    let poster_url = Selector::parse("figure.pull-left img, div.content-thumbnail img")
        .ok()
        .and_then(|sel| {
            document
                .select(&sel)
                .next()
                .and_then(|img| {
                    img.value()
                        .attr("src")
                        .or_else(|| img.value().attr("data-src"))
                })
                .map(|src| resolve_url(page_url, src))
        });

    let synopsis = Selector::parse("div.entry-content > p")
        .ok()
        .and_then(|sel| document.select(&sel).next().map(clean_text))
        .filter(|s| !s.is_empty());

    let mut scraped_info = HashMap::new();
    if let Ok(sel) = Selector::parse("div.gmr-moviedata") {
        for div in document.select(&sel) {
            let txt = clean_text(div);
            if let Some((k, v)) = txt.split_once(':') {
                let key = k.trim().to_string();
                let val = v.trim().to_string();
                if !key.is_empty() && !val.is_empty() {
                    scraped_info.insert(key, val);
                }
            }
        }
    }

    let mut episodes = Vec::new();
    let mut seen_eps = HashSet::new();
    if let Ok(ep_sel) = Selector::parse("a[href*='/eps/']") {
        for a in document.select(&ep_sel) {
            let Some(href) = a.value().attr("href") else {
                continue;
            };
            let ep_url = resolve_url(page_url, href);
            if !seen_eps.insert(ep_url.clone()) {
                continue;
            }
            let title = clean_text(a);
            if title.is_empty() {
                continue;
            }
            episodes.push(EpisodeEntry {
                episode_id: stable_media_id("ep", &ep_url),
                title,
                page_url: ep_url,
                released_at: None,
            });
        }
    }

    let category = infer_category(page_url);

    MediaDetailResponse {
        media_id: stable_media_id(source_id, page_url),
        source_id: source_id.to_string(),
        category: category.to_string(),
        raw_title,
        page_url: page_url.to_string(),
        poster_url,
        synopsis,
        scraped_info,
        metadata: None,
        episodes,
        batch_packages: Vec::new(),
    }
}

/// Parses an LK21 movie or episode watch page for embed iframe, server tabs, and download links.
pub fn parse_watch_streams(html: &str, page_url: &str, user_agent: &str) -> EpisodeStreamInfo {
    let document = Html::parse_document(html);

    let title = Selector::parse("h1.entry-title")
        .ok()
        .and_then(|sel| document.select(&sel).next().map(clean_text))
        .unwrap_or_default();

    let default_embed_url = Selector::parse("div.gmr-embed-responsive iframe")
        .ok()
        .and_then(|sel| {
            document
                .select(&sel)
                .next()
                .and_then(|el| el.value().attr("src"))
                .map(|src| resolve_url(page_url, src))
        });

    let mut mirrors = Vec::new();
    if let Ok(tab_sel) = Selector::parse("ul.muvipro-player-tabs li a[href]") {
        for a in document.select(&tab_sel) {
            let Some(href) = a.value().attr("href") else {
                continue;
            };
            let server_name = clean_text(a);
            let is_default = a
                .value()
                .attr("class")
                .map(|c| c.contains("active"))
                .unwrap_or(false);
            let server_url = resolve_url(page_url, href);
            mirrors.push(MirrorStreamOption {
                quality: "HD".to_string(),
                server_name,
                data_content: server_url,
                is_default,
            });
        }
    }

    let mut links = Vec::new();
    if let Ok(dl_sel) = Selector::parse("div#download ul.gmr-download-list li a[href]") {
        for a in document.select(&dl_sel) {
            let Some(href) = a.value().attr("href") else {
                continue;
            };
            let host = clean_text(a);
            links.push(DownloadMirrorLink {
                host: if host.is_empty() {
                    "Download".to_string()
                } else {
                    host
                },
                url: resolve_url(page_url, href),
            });
        }
    }
    let download_groups = if links.is_empty() {
        Vec::new()
    } else {
        vec![BatchQualityGroup {
            quality: "Download".to_string(),
            links,
        }]
    };

    let direct_streams = extract_streams_from_html(html, page_url, user_agent);

    EpisodeStreamInfo {
        title,
        default_embed_url,
        direct_streams,
        mirrors,
        download_groups,
    }
}

/// Fetches an LK21 `?player=N` server tab page and returns its embed iframe `src`.
pub async fn resolve_server_tab(
    client: &reqwest::Client,
    server_page_url: &str,
) -> Result<Option<String>, CoreError> {
    let resp = client.get(server_page_url).send().await?.error_for_status()?;
    let final_url = resp.url().to_string();
    let html = resp.text().await?;
    let document = Html::parse_document(&html);
    let src = Selector::parse("div.gmr-embed-responsive iframe")
        .ok()
        .and_then(|sel| {
            document
                .select(&sel)
                .next()
                .and_then(|el| el.value().attr("src"))
                .map(|s| resolve_url(&final_url, s))
        });
    Ok(src)
}

fn extract_title_from_anchor(
    a: &scraper::ElementRef<'_>,
    parent: &scraper::ElementRef<'_>,
    img_sel: &Selector,
) -> String {
    if let Some(t) = a.value().attr("title") {
        let stripped = t.trim().strip_prefix("Permalink to:").unwrap_or(t).trim();
        if !stripped.is_empty() {
            return stripped.to_string();
        }
    }
    if let Some(img) = parent.select(img_sel).next() {
        if let Some(alt) = img.value().attr("alt").filter(|s| !s.trim().is_empty()) {
            return alt.trim().to_string();
        }
    }
    clean_text(*a)
}

fn infer_category(url: &str) -> &'static str {
    if url.contains("/tv/") || url.contains("/eps/") {
        "series"
    } else {
        "movie"
    }
}

fn to_slug(input: &str) -> String {
    input
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

fn clean_text(el: scraper::ElementRef<'_>) -> String {
    el.text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn resolve_url(base: &str, relative: &str) -> String {
    let resolved = if let Ok(b) = Url::parse(base) {
        if let Ok(j) = b.join(relative.trim()) {
            j.to_string()
        } else {
            relative.trim().to_string()
        }
    } else {
        relative.trim().to_string()
    };
    strip_wp_thumb_suffix(&resolved)
}

/// Strips WordPress resized thumbnail suffixes (e.g. `-152x228.jpg`, `-60x90.jpg`) so posters load in full resolution.
fn strip_wp_thumb_suffix(url: &str) -> String {
    if !url.contains("/wp-content/uploads/") {
        return url.to_string();
    }
    let Some(dot_idx) = url.rfind('.') else {
        return url.to_string();
    };
    let ext = &url[dot_idx..];
    let lower_ext = ext.to_ascii_lowercase();
    if !matches!(lower_ext.as_str(), ".jpg" | ".jpeg" | ".png" | ".webp") {
        return url.to_string();
    }
    let stem = &url[..dot_idx];
    let Some(dash_idx) = stem.rfind('-') else {
        return url.to_string();
    };
    let dim = &stem[dash_idx + 1..];
    let Some((w, h)) = dim.split_once('x') else {
        return url.to_string();
    };
    if !w.is_empty()
        && !h.is_empty()
        && w.len() <= 4
        && h.len() <= 4
        && w.bytes().all(|b| b.is_ascii_digit())
        && h.bytes().all(|b| b.is_ascii_digit())
    {
        return format!("{}{}", &stem[..dash_idx], ext);
    }
    url.to_string()
}
