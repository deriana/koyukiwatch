use std::collections::{HashMap, HashSet};

use scraper::{Html, Selector};
use url::Url;

use crate::models::{
    CollectionItem, GenreItem, HomeCardItem, HomeRow, MediaDetailResponse,
};
use crate::scraper::generic::stable_media_id;

/// Parses IDLIX home rows from its SSR SEO catalog (`section.sr-only[aria-label='IDLIX content catalog']`).
pub fn parse_home_rows(html: &str, base_url: &str, source_id: &str) -> Vec<HomeRow> {
    let document = Html::parse_document(html);
    let (Ok(group_sel), Ok(h2_sel), Ok(li_sel), Ok(a_sel)) = (
        Selector::parse("section.sr-only[aria-label='IDLIX content catalog'] > div"),
        Selector::parse("h2"),
        Selector::parse("ul > li"),
        Selector::parse("a[href]"),
    ) else {
        return Vec::new();
    };

    let mut rows = Vec::new();
    for (idx, group) in document.select(&group_sel).enumerate() {
        let title = group
            .select(&h2_sel)
            .next()
            .map(clean_text)
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }

        let mut items = Vec::new();
        for li in group.select(&li_sel) {
            let Some(a) = li.select(&a_sel).next() else {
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
            let category = if href.starts_with("/series/") {
                "series"
            } else {
                "movie"
            };
            items.push(HomeCardItem {
                media_id: stable_media_id(source_id, &page_url),
                source_id: source_id.to_string(),
                category: category.to_string(),
                raw_title,
                page_url,
                thumbnail_url: None,
                badge: Some(if category == "series" { "Series" } else { "Movie" }.to_string()),
                subtitle_meta: None,
            });
        }

        if !items.is_empty() {
            let slug = title
                .to_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect::<String>();
            rows.push(HomeRow {
                row_id: format!("idlix_{idx}_{slug}"),
                title,
                kind: "remote_carousel".to_string(),
                source_id: Some(source_id.to_string()),
                more_endpoint: Some("/api/v1/movies/catalog?type=movie".to_string()),
                items,
            });
        }
    }
    rows
}

/// Parses IDLIX SSR `section.sr-only ul > li` listings (`/movie`, `/series`, `/genre/{slug}`).
pub fn parse_sr_only_list(html: &str, base_url: &str, source_id: &str) -> Vec<HomeCardItem> {
    let document = Html::parse_document(html);
    let (Ok(li_sel), Ok(a_sel), Ok(span_sel)) = (
        Selector::parse("section.sr-only ul > li"),
        Selector::parse("a[href]"),
        Selector::parse("span"),
    ) else {
        return Vec::new();
    };

    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for li in document.select(&li_sel) {
        let Some(a) = li.select(&a_sel).next() else {
            continue;
        };
        let Some(href) = a.value().attr("href") else {
            continue;
        };
        if !href.starts_with("/movie/") && !href.starts_with("/series/") {
            continue;
        }
        let page_url = resolve_url(base_url, href);
        if !seen.insert(page_url.clone()) {
            continue;
        }
        let raw_title = clean_text(a);
        if raw_title.is_empty() {
            continue;
        }
        let year_meta = li
            .select(&span_sel)
            .next()
            .map(clean_text)
            .map(|s| s.trim_matches(|c| c == '(' || c == ')' || c == ' ').to_string())
            .filter(|s| !s.is_empty());
        let category = if href.starts_with("/series/") {
            "series"
        } else {
            "movie"
        };

        items.push(HomeCardItem {
            media_id: stable_media_id(source_id, &page_url),
            source_id: source_id.to_string(),
            category: category.to_string(),
            raw_title,
            page_url,
            thumbnail_url: None,
            badge: Some(if category == "series" { "Series" } else { "Movie" }.to_string()),
            subtitle_meta: year_meta,
        });
    }
    items
}

/// Parses `/genre` (`section.sr-only nav ul li a[href^='/genre/']`).
pub fn parse_genre_list(html: &str, base_url: &str, source_id: &str) -> Vec<GenreItem> {
    let document = Html::parse_document(html);
    let Ok(a_sel) = Selector::parse("section.sr-only nav ul li a[href^='/genre/']") else {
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
        if slug.is_empty() || !seen.insert(slug.clone()) {
            continue;
        }
        let raw_name = clean_text(a);
        let name = raw_name
            .strip_prefix("Film & Serial ")
            .unwrap_or(&raw_name)
            .trim()
            .to_string();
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

/// Parses `/collection` JSON-LD `CollectionPage.mainEntity.itemListElement`.
pub fn parse_collections(html: &str, base_url: &str) -> Vec<CollectionItem> {
    let document = Html::parse_document(html);
    let Ok(ld_sel) = Selector::parse("script[type='application/ld+json']") else {
        return Vec::new();
    };

    let mut collections = Vec::new();
    for script in document.select(&ld_sel) {
        let raw = script.text().collect::<Vec<_>>().join("");
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        extract_collection_items(&val, base_url, &mut collections);
    }
    collections
}

fn extract_collection_items(
    val: &serde_json::Value,
    base_url: &str,
    out: &mut Vec<CollectionItem>,
) {
    if let Some(arr) = val.as_array() {
        for item in arr {
            extract_collection_items(item, base_url, out);
        }
        return;
    }
    if val.get("@type").and_then(|v| v.as_str()) == Some("CollectionPage") {
        if let Some(elements) = val
            .get("mainEntity")
            .and_then(|m| m.get("itemListElement"))
            .and_then(|e| e.as_array())
        {
            for el in elements {
                let name = el
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .trim();
                let url = el
                    .get("url")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .trim();
                if !name.is_empty() && !url.is_empty() {
                    out.push(CollectionItem {
                        name: name.to_string(),
                        url: resolve_url(base_url, url),
                    });
                }
            }
        }
    }
}

/// Parses an IDLIX movie/series detail page from JSON-LD and `article.sr-only`.
pub fn parse_detail(html: &str, page_url: &str, source_id: &str) -> MediaDetailResponse {
    let document = Html::parse_document(html);

    let mut raw_title = Selector::parse("article.sr-only h1")
        .ok()
        .and_then(|sel| document.select(&sel).next().map(clean_text))
        .unwrap_or_default();
    let mut poster_url = None;
    let mut synopsis = None;
    let mut scraped_info = HashMap::new();

    if let Ok(ld_sel) = Selector::parse("script[type='application/ld+json']") {
        for script in document.select(&ld_sel) {
            let raw = script.text().collect::<Vec<_>>().join("");
            let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
                continue;
            };
            let candidates: Vec<&serde_json::Value> = if let Some(arr) = val.as_array() {
                arr.iter().collect()
            } else {
                vec![&val]
            };
            for item in candidates {
                let typ = item.get("@type").and_then(|v| v.as_str()).unwrap_or_default();
                if typ == "Movie" || typ == "TVSeries" {
                    if raw_title.is_empty() {
                        if let Some(n) = item.get("name").and_then(|v| v.as_str()) {
                            raw_title = n.to_string();
                        }
                    }
                    if let Some(d) = item.get("description").and_then(|v| v.as_str()) {
                        synopsis = Some(d.to_string());
                    }
                    if let Some(img) = item
                        .get("image")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                    {
                        poster_url = Some(img.to_string());
                    }
                    if let Some(date) = item.get("datePublished").and_then(|v| v.as_str()) {
                        scraped_info.insert("Released".to_string(), date.to_string());
                    }
                    if let Some(dur) = item.get("duration").and_then(|v| v.as_str()) {
                        scraped_info.insert("Duration".to_string(), dur.to_string());
                    }
                    if let Some(dir) = item
                        .get("director")
                        .and_then(|d| d.get("name"))
                        .and_then(|v| v.as_str())
                    {
                        scraped_info.insert("Director".to_string(), dir.to_string());
                    }
                }
            }
        }
    }

    if raw_title.is_empty() {
        raw_title = "Untitled".to_string();
    }

    let category = if page_url.contains("/series/") {
        "series"
    } else {
        "movie"
    };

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
        episodes: Vec::new(),
        batch_packages: Vec::new(),
    }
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
    if let Ok(b) = Url::parse(base) {
        if let Ok(j) = b.join(relative.trim()) {
            return j.to_string();
        }
    }
    relative.trim().to_string()
}
