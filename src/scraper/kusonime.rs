use std::collections::{HashMap, HashSet};

use scraper::{Html, Selector};
use url::Url;

use crate::models::{
    BatchPackage, BatchQualityGroup, DownloadMirrorLink, GenreItem, HomeCardItem,
    MediaDetailResponse, SeasonItem,
};
use crate::scraper::extractor::normalize_direct_host_url;
use crate::scraper::generic::stable_media_id;

/// Parses Kusonime card grids (`div.kover`) used on Home, Search, Genre, and Season pages,
/// with automatic fallback to A–Z directory pages (`.daftarkartun .penzbar a[href]`) such as `/anime-list-bd/`.
pub fn parse_card_list(html: &str, base_url: &str, source_id: &str) -> Vec<HomeCardItem> {
    parse_card_list_paged(html, base_url, source_id, 1)
}

pub fn parse_card_list_paged(
    html: &str,
    base_url: &str,
    source_id: &str,
    page: u32,
) -> Vec<HomeCardItem> {
    let document = Html::parse_document(html);
    let (Ok(card_sel), Ok(title_sel), Ok(img_sel), Ok(tag_sel)) = (
        Selector::parse("div.kover"),
        Selector::parse("h2.episodeye a"),
        Selector::parse("div.thumbz img"),
        Selector::parse("div.content a[rel='tag']"),
    ) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for card in document.select(&card_sel) {
        let Some(a) = card.select(&title_sel).next() else {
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
        let thumbnail_url = card
            .select(&img_sel)
            .next()
            .and_then(|img| img.value().attr("src").or_else(|| img.value().attr("data-src")))
            .map(|src| resolve_url(base_url, src));

        let genres: Vec<String> = card
            .select(&tag_sel)
            .map(clean_text)
            .filter(|s| !s.is_empty())
            .take(3)
            .collect();
        let subtitle_meta = if genres.is_empty() {
            None
        } else {
            Some(genres.join(", "))
        };
        let badge = if raw_title.to_lowercase().contains("bd") {
            Some("BD Batch".to_string())
        } else {
            Some("Batch".to_string())
        };

        items.push(HomeCardItem {
            media_id: stable_media_id(source_id, &page_url),
            source_id: source_id.to_string(),
            category: "anime".to_string(),
            raw_title,
            page_url,
            thumbnail_url,
            badge,
            subtitle_meta,
        });
    }

    if !items.is_empty() {
        return items;
    }

    // Fallback for A–Z text directory pages such as `/anime-list-bd/` & `/anime-movie-list/`
    if let Ok(az_sel) = Selector::parse("div.daftarkartun div.penzbar a[href]") {
        let mut all_az = Vec::new();
        for a in document.select(&az_sel) {
            let Some(href) = a.value().attr("href") else {
                continue;
            };
            if href.starts_with('#') {
                continue;
            }
            let raw_title = clean_text(a);
            if raw_title.is_empty() {
                continue;
            }
            let page_url = resolve_url(base_url, href);
            all_az.push(HomeCardItem {
                media_id: stable_media_id(source_id, &page_url),
                source_id: source_id.to_string(),
                category: "anime".to_string(),
                raw_title,
                page_url,
                thumbnail_url: None,
                badge: Some("BD Batch".to_string()),
                subtitle_meta: None,
            });
        }
        let per_page = 25usize;
        let start = page.saturating_sub(1) as usize * per_page;
        if start < all_az.len() {
            return all_az.into_iter().skip(start).take(per_page).collect();
        }
    }

    items
}

/// Parses Kusonime `/genres/` directory.
pub fn parse_genre_list(html: &str, base_url: &str, source_id: &str) -> Vec<GenreItem> {
    let document = Html::parse_document(html);
    let Ok(a_sel) = Selector::parse("a[href*='/genres/']") else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for a in document.select(&a_sel) {
        let Some(href) = a.value().attr("href") else {
            continue;
        };
        let url = resolve_url(base_url, href);
        let slug = extract_last_slug(&url);
        if slug.is_empty() || slug == "genres" || !seen.insert(slug.clone()) {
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
            category: "anime".to_string(),
            url,
        });
    }
    items
}

/// Parses Kusonime `/seasons-list/` directory.
pub fn parse_season_list(html: &str, base_url: &str) -> Vec<SeasonItem> {
    let document = Html::parse_document(html);
    let Ok(a_sel) = Selector::parse("a[href*='/seasons/']") else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for a in document.select(&a_sel) {
        let Some(href) = a.value().attr("href") else {
            continue;
        };
        let url = resolve_url(base_url, href);
        let slug = extract_last_slug(&url);
        if slug.is_empty() || slug == "seasons" || !seen.insert(slug.clone()) {
            continue;
        }
        let name = clean_text(a);
        if name.is_empty() {
            continue;
        }
        items.push(SeasonItem { slug, name, url });
    }
    items
}

/// Parses a Kusonime batch detail page (`/{slug}/`) including all `div#dl div.smokeddlrh` quality rows.
pub fn parse_detail_and_batch(html: &str, page_url: &str, source_id: &str) -> MediaDetailResponse {
    let document = Html::parse_document(html);

    let raw_title = Selector::parse("h1.jdlz")
        .ok()
        .and_then(|sel| document.select(&sel).next().map(clean_text))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Untitled".to_string());

    let poster_url = Selector::parse("div.post-thumb img")
        .ok()
        .and_then(|sel| {
            document
                .select(&sel)
                .next()
                .and_then(|img| img.value().attr("src"))
                .map(|src| resolve_url(page_url, src))
        });

    let mut scraped_info = HashMap::new();
    if let Ok(p_sel) = Selector::parse("div.lexot div.info p") {
        for p in document.select(&p_sel) {
            let txt = clean_text(p);
            if let Some((k, v)) = txt.split_once(':') {
                let key = k.trim().to_string();
                let val = v.trim().to_string();
                if !key.is_empty() && !val.is_empty() {
                    scraped_info.insert(key, val);
                }
            }
        }
    }

    let batch_packages = parse_batch_packages(&document, page_url);

    MediaDetailResponse {
        media_id: stable_media_id(source_id, page_url),
        source_id: source_id.to_string(),
        category: "anime".to_string(),
        raw_title,
        page_url: page_url.to_string(),
        poster_url,
        synopsis: None,
        scraped_info,
        metadata: None,
        episodes: Vec::new(),
        batch_packages,
    }
}

pub fn parse_batch_packages_from_html(html: &str, page_url: &str) -> Vec<BatchPackage> {
    let document = Html::parse_document(html);
    parse_batch_packages(&document, page_url)
}

fn parse_batch_packages(document: &Html, page_url: &str) -> Vec<BatchPackage> {
    let (Ok(pkg_sel), Ok(title_sel), Ok(row_sel), Ok(strong_sel), Ok(a_sel)) = (
        Selector::parse("div.smokeddlrh"),
        Selector::parse("div.smokettlrh"),
        Selector::parse("div.smokeurlrh"),
        Selector::parse("strong"),
        Selector::parse("a[href]"),
    ) else {
        return Vec::new();
    };

    let mut packages = Vec::new();
    for pkg in document.select(&pkg_sel) {
        let title = pkg
            .select(&title_sel)
            .next()
            .map(clean_text)
            .unwrap_or_else(|| "Batch Download".to_string());

        let mut qualities = Vec::new();
        for row in pkg.select(&row_sel) {
            let quality = row
                .select(&strong_sel)
                .next()
                .map(clean_text)
                .unwrap_or_else(|| "Unknown".to_string());
            let links: Vec<DownloadMirrorLink> = row
                .select(&a_sel)
                .filter_map(|a| {
                    let href = a.value().attr("href")?;
                    let host = clean_text(a);
                    if host.is_empty() {
                        return None;
                    }
                    let resolved = resolve_url(page_url, href);
                    let (direct_url, is_direct) = normalize_direct_host_url(&resolved);
                    let host_label = if is_direct && !host.contains("(Direct)") {
                        format!("{host} (Direct)")
                    } else {
                        host
                    };
                    Some(DownloadMirrorLink {
                        host: host_label,
                        url: direct_url,
                    })
                })
                .collect();
            if !links.is_empty() {
                qualities.push(BatchQualityGroup { quality, links });
            }
        }
        if !qualities.is_empty() {
            packages.push(BatchPackage { title, qualities });
        }
    }
    packages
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

fn extract_last_slug(url: &str) -> String {
    url.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_string()
}
