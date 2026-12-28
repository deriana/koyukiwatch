use std::collections::HashMap;

use crate::config;
use crate::db::Database;
use crate::download;
use crate::error::CoreError;
use crate::metadata;
use crate::models::{
    BatchPackage, CollectionItem, EpisodeStreamInfo, GenreItem, HeroItem, HomeCardItem, HomeFeed,
    HomeRow, MediaDetailResponse, MediaItem, ScheduleDay, SeasonItem, StreamSource,
};
use crate::scraper::extractor::{
    normalize_direct_host_url, parse_quality_label, unwrap_single_redirect,
};
use crate::scraper::generic::GenericHtmlProvider;
use crate::scraper::{fetch_html_with_redirect_check, idlix, kusonime, lk21, otakudesu, MediaProvider};

/// Unified Home feed combining local Continue Watching, Offline Downloads, Movies, and Anime rows.
pub async fn get_home_feed(db: &Database, client: &reqwest::Client) -> Result<HomeFeed, CoreError> {
    let mut rows = Vec::new();
    let mut hero = Vec::new();

    // 1. Local Continue Watching row
    let history = download::list_watch_history(db, 15)?;
    if !history.is_empty() {
        let items = history
            .into_iter()
            .map(|h| {
                let pct = if h.duration_ms > 0 {
                    ((h.last_position_ms * 100) / h.duration_ms).clamp(0, 100)
                } else {
                    0
                };
                let display_title = if h.title.trim().is_empty() {
                    format!("{} • {}", h.media_id, h.episode_id)
                } else {
                    h.title
                };
                HomeCardItem {
                    media_id: h.media_id,
                    source_id: if h.source_id.is_empty() {
                        "local".to_string()
                    } else {
                        h.source_id
                    },
                    category: h.media_type,
                    raw_title: display_title,
                    page_url: h.page_url,
                    thumbnail_url: h.thumbnail_url,
                    badge: Some(if h.is_completed {
                        "Selesai".to_string()
                    } else {
                        format!("{pct}%")
                    }),
                    subtitle_meta: Some(h.episode_id),
                }
            })
            .collect();
        rows.push(HomeRow {
            row_id: "continue_watching".to_string(),
            title: "Lanjutkan Menonton".to_string(),
            kind: "local_history".to_string(),
            source_id: None,
            more_endpoint: Some("/api/v1/watch-history".to_string()),
            items,
        });
    }

    // 2. Local Offline Downloads row
    let completed = download::list_downloads(db, Some("completed"))?;
    if !completed.is_empty() {
        let items = completed
            .into_iter()
            .map(|d| HomeCardItem {
                media_id: d.media_id.clone(),
                source_id: "local".to_string(),
                category: "local".to_string(),
                raw_title: format!("{} • {}", d.media_id, d.episode_id),
                page_url: d.local_path,
                thumbnail_url: None,
                badge: Some("Offline".to_string()),
                subtitle_meta: Some(d.download_id),
            })
            .collect();
        rows.push(HomeRow {
            row_id: "offline_downloads".to_string(),
            title: "Tersedia Offline".to_string(),
            kind: "local_downloads".to_string(),
            source_id: None,
            more_endpoint: Some("/api/v1/downloads?status=completed".to_string()),
            items,
        });
    }

    // 3. Fetch Anime & Movie highlights concurrently (best-effort so one failing upstream doesn't break Home)
    let (anime_res, movie_res) =
        futures_util::future::join(get_anime_home(db, client), get_movies_home(db, client)).await;

    if let Ok(anime_feed) = anime_res {
        hero.extend(anime_feed.hero.into_iter().take(2));
        rows.extend(anime_feed.rows.into_iter().take(2));
    }
    if let Ok(movie_feed) = movie_res {
        hero.extend(movie_feed.hero.into_iter().take(3));
        rows.extend(movie_feed.rows.into_iter().take(3));
    }

    Ok(HomeFeed { hero, rows })
}

/// Anime-specific home feed: Otakudesu On-Going & Complete + Kusonime Latest Batch.
pub async fn get_anime_home(
    db: &Database,
    client: &reqwest::Client,
) -> Result<HomeFeed, CoreError> {
    let mut rows = Vec::new();
    let mut hero = Vec::new();

    if let Ok(otaku) = config::get_source(db, "src_anime_01") {
        if otaku.is_enabled && !otaku.base_url.trim().is_empty() {
            if let Ok((html, final_url)) =
                fetch_html_with_redirect_check(db, client, &otaku, &otaku.base_url).await
            {
                let (ongoing, complete) =
                    otakudesu::parse_home_sections(&html, &final_url, &otaku.source_id);
                for card in ongoing.iter().take(3) {
                    hero.push(card_to_hero(card));
                }
                if !ongoing.is_empty() {
                    rows.push(HomeRow {
                        row_id: "anime_ongoing".to_string(),
                        title: "Anime On-Going Terbaru".to_string(),
                        kind: "remote_carousel".to_string(),
                        source_id: Some(otaku.source_id.clone()),
                        more_endpoint: Some("/api/v1/anime/ongoing?page=1".to_string()),
                        items: ongoing,
                    });
                }
                if !complete.is_empty() {
                    rows.push(HomeRow {
                        row_id: "anime_complete".to_string(),
                        title: "Anime Complete (Otakudesu)".to_string(),
                        kind: "remote_carousel".to_string(),
                        source_id: Some(otaku.source_id),
                        more_endpoint: Some("/api/v1/anime/complete?page=1".to_string()),
                        items: complete,
                    });
                }
            }
        }
    }

    if let Ok(kuso) = config::get_source(db, "src_anime_02") {
        if kuso.is_enabled && !kuso.base_url.trim().is_empty() {
            if let Ok((html, final_url)) =
                fetch_html_with_redirect_check(db, client, &kuso, &kuso.base_url).await
            {
                let batch_cards = kusonime::parse_card_list(&html, &final_url, &kuso.source_id);
                if !batch_cards.is_empty() {
                    rows.push(HomeRow {
                        row_id: "anime_batch_latest".to_string(),
                        title: "Anime Batch & BD Terbaru (Kusonime)".to_string(),
                        kind: "remote_carousel".to_string(),
                        source_id: Some(kuso.source_id),
                        more_endpoint: Some("/api/v1/anime/batch?page=1".to_string()),
                        items: batch_cards,
                    });
                }
            }
        }
    }

    Ok(HomeFeed { hero, rows })
}

/// Movies & Series home feed prioritizing active SSR source (`src_film_02` LK21) with IDLIX fallback.
pub async fn get_movies_home(
    db: &Database,
    client: &reqwest::Client,
) -> Result<HomeFeed, CoreError> {
    let mut rows = Vec::new();
    let mut hero = Vec::new();

    if let Ok(lk) = config::get_source(db, "src_film_02") {
        if lk.is_enabled && !lk.base_url.trim().is_empty() {
            if let Ok((html, final_url)) =
                fetch_html_with_redirect_check(db, client, &lk, &lk.base_url).await
            {
                let lk_rows = lk21::parse_home_rows(&html, &final_url, &lk.source_id);
                if let Some(first_row) = lk_rows.first() {
                    for card in first_row.items.iter().take(3) {
                        hero.push(card_to_hero(card));
                    }
                }
                rows.extend(lk_rows);
            }
        }
    }

    if rows.is_empty() {
        if let Ok(film) = config::get_source(db, "src_film_01") {
            if film.is_enabled && !film.base_url.trim().is_empty() {
                if let Ok((html, final_url)) =
                    fetch_html_with_redirect_check(db, client, &film, &film.base_url).await
                {
                    let idlix_rows = idlix::parse_home_rows(&html, &final_url, &film.source_id);
                    if let Some(first_row) = idlix_rows.first() {
                        for card in first_row.items.iter().take(3) {
                            hero.push(card_to_hero(card));
                        }
                    }
                    rows.extend(idlix_rows);
                }
            }
        }
    }

    Ok(HomeFeed { hero, rows })
}

/// Fetches daily anime release schedule from Otakudesu (`/jadwal-rilis/`).
pub async fn get_anime_schedule(
    db: &Database,
    client: &reqwest::Client,
    day_filter: Option<&str>,
) -> Result<Vec<ScheduleDay>, CoreError> {
    let source = config::get_source(db, "src_anime_01")?;
    let target = format!("{}/jadwal-rilis/", source.base_url.trim_end_matches('/'));
    let (html, final_url) = fetch_html_with_redirect_check(db, client, &source, &target).await?;
    let mut days = otakudesu::parse_schedule(&html, &final_url, &source.source_id);

    if let Some(day) = day_filter.filter(|d| !d.is_empty() && !d.eq_ignore_ascii_case("all")) {
        let wanted = day.trim().to_lowercase();
        days.retain(|d| d.day.to_lowercase() == wanted);
    }
    Ok(days)
}

/// Fetches paginated Otakudesu ongoing or complete anime listings.
pub async fn get_anime_list_section(
    db: &Database,
    client: &reqwest::Client,
    section: &str,
    page: u32,
) -> Result<Vec<HomeCardItem>, CoreError> {
    let source = config::get_source(db, "src_anime_01")?;
    let base = source.base_url.trim_end_matches('/');
    let slug = if section.eq_ignore_ascii_case("complete") {
        "complete-anime"
    } else {
        "ongoing-anime"
    };
    let target = if page > 1 {
        format!("{base}/{slug}/page/{page}/")
    } else {
        format!("{base}/{slug}/")
    };
    let (html, final_url) = fetch_html_with_redirect_check(db, client, &source, &target).await?;
    Ok(otakudesu::parse_venz_list(&html, &final_url, &source.source_id))
}

/// Fetches paginated Kusonime batch listings (optionally filtered by type: all|bd|movie|ova|ona|special).
pub async fn get_anime_batch_list(
    db: &Database,
    client: &reqwest::Client,
    batch_type: Option<&str>,
    page: u32,
) -> Result<Vec<HomeCardItem>, CoreError> {
    let source = config::get_source(db, "src_anime_02")?;
    let base = source.base_url.trim_end_matches('/');
    let prefix = match batch_type.unwrap_or("all").to_lowercase().as_str() {
        "bd" => format!("{base}/anime-list-bd"),
        "movie" => format!("{base}/anime-movie-list"),
        "ova" => format!("{base}/seasons/ova"),
        "ona" => format!("{base}/seasons/ona"),
        "special" => format!("{base}/seasons/special"),
        "live-action" => format!("{base}/daftar-live-action"),
        _ => base.to_string(),
    };
    let target = match batch_type.unwrap_or("all").to_lowercase().as_str() {
        "bd" | "movie" | "live-action" => format!("{prefix}/"),
        _ if page > 1 => format!("{prefix}/page/{page}/"),
        _ => format!("{prefix}/"),
    };
    let (html, final_url) = fetch_html_with_redirect_check(db, client, &source, &target).await?;
    Ok(kusonime::parse_card_list_paged(
        &html,
        &final_url,
        &source.source_id,
        page,
    ))
}

/// Lists available genres across configured sources filtered by category (`all` | `anime` | `movie`).
pub async fn list_genres(
    db: &Database,
    client: &reqwest::Client,
    category: Option<&str>,
) -> Result<Vec<GenreItem>, CoreError> {
    let cat = category.unwrap_or("all").to_lowercase();
    let mut genres = Vec::new();

    if cat == "all" || cat == "anime" {
        if let Ok(otaku) = config::get_source(db, "src_anime_01") {
            if otaku.is_enabled && !otaku.base_url.is_empty() {
                let url = format!("{}/genre-list/", otaku.base_url.trim_end_matches('/'));
                if let Ok((html, final_url)) =
                    fetch_html_with_redirect_check(db, client, &otaku, &url).await
                {
                    genres.extend(otakudesu::parse_genre_list(&html, &final_url, &otaku.source_id));
                }
            }
        }
        if let Ok(kuso) = config::get_source(db, "src_anime_02") {
            if kuso.is_enabled && !kuso.base_url.is_empty() {
                let url = format!("{}/genres/", kuso.base_url.trim_end_matches('/'));
                if let Ok((html, final_url)) =
                    fetch_html_with_redirect_check(db, client, &kuso, &url).await
                {
                    genres.extend(kusonime::parse_genre_list(&html, &final_url, &kuso.source_id));
                }
            }
        }
    }

    if cat == "all" || cat == "movie" || cat == "series" {
        if let Ok(lk) = config::get_source(db, "src_film_02") {
            if lk.is_enabled && !lk.base_url.is_empty() {
                if let Ok((html, final_url)) =
                    fetch_html_with_redirect_check(db, client, &lk, &lk.base_url).await
                {
                    genres.extend(lk21::parse_genre_list(&html, &final_url, &lk.source_id));
                }
            }
        }
        if let Ok(film) = config::get_source(db, "src_film_01") {
            if film.is_enabled && !film.base_url.is_empty() {
                let url = format!("{}/genre", film.base_url.trim_end_matches('/'));
                if let Ok((html, final_url)) =
                    fetch_html_with_redirect_check(db, client, &film, &url).await
                {
                    genres.extend(idlix::parse_genre_list(&html, &final_url, &film.source_id));
                }
            }
        }
    }

    Ok(genres)
}

/// Browses items for a specific genre slug on a source or category.
pub async fn browse_by_genre(
    db: &Database,
    client: &reqwest::Client,
    slug: &str,
    source_id: Option<&str>,
    category: Option<&str>,
    page: u32,
) -> Result<Vec<HomeCardItem>, CoreError> {
    let resolved_source_id = match source_id {
        Some(id) if !id.is_empty() => id,
        _ => match category.unwrap_or("anime").to_lowercase().as_str() {
            "movie" | "series" => "src_film_02",
            _ => "src_anime_01",
        },
    };
    let source = config::get_source(db, resolved_source_id)?;
    let base = source.base_url.trim_end_matches('/');

    match resolved_source_id {
        "src_anime_01" => {
            let target = if page > 1 {
                format!("{base}/genres/{slug}/page/{page}/")
            } else {
                format!("{base}/genres/{slug}/")
            };
            let (html, final_url) =
                fetch_html_with_redirect_check(db, client, &source, &target).await?;
            Ok(otakudesu::parse_genre_page(&html, &final_url, &source.source_id))
        }
        "src_anime_02" => {
            let target = if page > 1 {
                format!("{base}/genres/{slug}/page/{page}/")
            } else {
                format!("{base}/genres/{slug}/")
            };
            let (html, final_url) =
                fetch_html_with_redirect_check(db, client, &source, &target).await?;
            Ok(kusonime::parse_card_list(&html, &final_url, &source.source_id))
        }
        "src_film_02" => {
            let target = if page > 1 {
                format!("{base}/genre/{slug}/page/{page}/")
            } else {
                format!("{base}/genre/{slug}/")
            };
            let (html, final_url) =
                fetch_html_with_redirect_check(db, client, &source, &target).await?;
            Ok(lk21::parse_article_cards(&html, &final_url, &source.source_id))
        }
        _ => {
            let target = format!("{base}/genre/{slug}");
            let (html, final_url) =
                fetch_html_with_redirect_check(db, client, &source, &target).await?;
            Ok(idlix::parse_sr_only_list(&html, &final_url, &source.source_id))
        }
    }
}

/// Lists available anime seasons from Kusonime (`/seasons-list/`).
pub async fn list_anime_seasons(
    db: &Database,
    client: &reqwest::Client,
) -> Result<Vec<SeasonItem>, CoreError> {
    let source = config::get_source(db, "src_anime_02")?;
    let target = format!("{}/seasons-list/", source.base_url.trim_end_matches('/'));
    let (html, final_url) = fetch_html_with_redirect_check(db, client, &source, &target).await?;
    Ok(kusonime::parse_season_list(&html, &final_url))
}

/// Browses anime batch releases for a given season slug on Kusonime (`/seasons/{slug}/`).
pub async fn browse_anime_season(
    db: &Database,
    client: &reqwest::Client,
    slug: &str,
    page: u32,
) -> Result<Vec<HomeCardItem>, CoreError> {
    let source = config::get_source(db, "src_anime_02")?;
    let base = source.base_url.trim_end_matches('/');
    let target = if page > 1 {
        format!("{base}/seasons/{slug}/page/{page}/")
    } else {
        format!("{base}/seasons/{slug}/")
    };
    let (html, final_url) = fetch_html_with_redirect_check(db, client, &source, &target).await?;
    Ok(kusonime::parse_card_list(&html, &final_url, &source.source_id))
}

/// Lists movie or series catalog from active movie source (`src_film_02` LK21, with `src_film_01` fallback).
pub async fn list_movie_catalog(
    db: &Database,
    client: &reqwest::Client,
    media_type: Option<&str>,
) -> Result<Vec<HomeCardItem>, CoreError> {
    if let Ok(lk) = config::get_source(db, "src_film_02") {
        if lk.is_enabled && !lk.base_url.trim().is_empty() {
            let base = lk.base_url.trim_end_matches('/');
            let is_series = media_type
                .map(|t| t.eq_ignore_ascii_case("series") || t.eq_ignore_ascii_case("tv"))
                .unwrap_or(false);
            let target = if is_series {
                format!("{base}/?s=&post_type=tv")
            } else {
                format!("{base}/")
            };
            let (html, final_url) = fetch_html_with_redirect_check(db, client, &lk, &target).await?;
            let cards = lk21::parse_article_cards(&html, &final_url, &lk.source_id);
            if !cards.is_empty() || !is_series {
                return Ok(cards);
            }
            // Fallback for series: extract Serial Terbaru row from LK21 home
            let rows = lk21::parse_home_rows(&html, &final_url, &lk.source_id);
            if let Some(serial_row) = rows
                .into_iter()
                .find(|r| r.title.to_lowercase().contains("serial"))
            {
                return Ok(serial_row.items);
            }
        }
    }

    let source = config::get_source(db, "src_film_01")?;
    let base = source.base_url.trim_end_matches('/');
    let path = if media_type
        .map(|t| t.eq_ignore_ascii_case("series") || t.eq_ignore_ascii_case("tv"))
        .unwrap_or(false)
    {
        "/series"
    } else {
        "/movie"
    };
    let target = format!("{base}{path}");
    let (html, final_url) = fetch_html_with_redirect_check(db, client, &source, &target).await?;
    Ok(idlix::parse_sr_only_list(&html, &final_url, &source.source_id))
}

/// Lists curated franchise/studio collections from IDLIX (`/collection`).
pub async fn list_movie_collections(
    db: &Database,
    client: &reqwest::Client,
) -> Result<Vec<CollectionItem>, CoreError> {
    let source = config::get_source(db, "src_film_01")?;
    let target = format!("{}/collection", source.base_url.trim_end_matches('/'));
    let (html, final_url) = fetch_html_with_redirect_check(db, client, &source, &target).await?;
    Ok(idlix::parse_collections(&html, &final_url))
}

/// Fetches detailed media page (episodes or batch packages) and optionally enriches with Metadata API + credits.
pub async fn get_media_detail(
    db: &Database,
    client: &reqwest::Client,
    source_id: &str,
    page_url: &str,
    enrich: bool,
) -> Result<MediaDetailResponse, CoreError> {
    let source = config::get_source(db, source_id)?;
    let (html, final_url) = fetch_html_with_redirect_check(db, client, &source, page_url).await?;

    let mut detail = match source_id {
        "src_anime_01" => otakudesu::parse_detail(&html, &final_url, source_id),
        "src_anime_02" => kusonime::parse_detail_and_batch(&html, &final_url, source_id),
        "src_film_02" => lk21::parse_detail(&html, &final_url, source_id),
        _ => idlix::parse_detail(&html, &final_url, source_id),
    };

    if enrich {
        if let Ok(meta) =
            metadata::fetch_metadata(db, client, &detail.raw_title, &detail.category).await
        {
            detail.metadata = Some(meta);
        }
    }

    Ok(detail)
}

/// Fetches episode stream info (default embed, mirrors, direct ad-free MP4 streams, and unwrapped download links).
pub async fn get_episode_streams(
    db: &Database,
    client: &reqwest::Client,
    source_id: &str,
    page_url: &str,
    user_agent: &str,
) -> Result<EpisodeStreamInfo, CoreError> {
    let source = config::get_source(db, source_id)?;
    let (html, final_url) = fetch_html_with_redirect_check(db, client, &source, page_url).await?;
    if source_id == "src_film_02" {
        return Ok(lk21::parse_watch_streams(&html, &final_url, user_agent));
    }
    let mut info = otakudesu::parse_episode_streams(&html, &final_url, user_agent);

    // Concurrently unwrap redirect wrappers (e.g. link.desustream.com/?id=...) and convert Pixeldrain links
    // into ad-free direct video/mp4 streams playable natively in ExoPlayer / HTML5 <video>.
    let mut jobs = Vec::new();
    for (g_idx, grp) in info.download_groups.iter().enumerate() {
        for (l_idx, lnk) in grp.links.iter().enumerate() {
            if lnk.url.contains("link.desustream.com") || lnk.url.contains("pixeldrain.com") {
                jobs.push((g_idx, l_idx, lnk.url.clone()));
            }
        }
    }

    let unwrap_futs = jobs.iter().map(|(_, _, u)| {
        let u_clone = u.clone();
        let ua = user_agent.to_string();
        let ref_url = final_url.clone();
        async move {
            let unwrapped = if u_clone.contains("link.desustream.com") {
                unwrap_single_redirect(&u_clone, &ua, Some(&ref_url)).await
            } else {
                u_clone
            };
            normalize_direct_host_url(&unwrapped)
        }
    });

    let resolved_all = futures_util::future::join_all(unwrap_futs).await;
    let mut seen_stream_urls = std::collections::HashSet::new();
    for s in &info.direct_streams {
        seen_stream_urls.insert(s.stream_url.clone());
    }

    for ((g_idx, l_idx, _), (direct_url, is_direct)) in jobs.into_iter().zip(resolved_all) {
        if let Some(grp) = info.download_groups.get_mut(g_idx) {
            let quality_raw = grp.quality.clone();
            if let Some(lnk) = grp.links.get_mut(l_idx) {
                lnk.url = direct_url.clone();
                if is_direct && !lnk.host.contains("(Direct)") {
                    lnk.host = format!("{} (Direct)", lnk.host);
                }
            }
            // Add MP4 Pixeldrain direct file links into direct_streams for zero-ad native playback
            if is_direct
                && direct_url.contains("pixeldrain.com/api/file/")
                && quality_raw.to_lowercase().contains("mp4")
                && seen_stream_urls.insert(direct_url.clone())
            {
                let mut headers = HashMap::new();
                headers.insert("User-Agent".to_string(), user_agent.to_string());
                info.direct_streams.push(StreamSource {
                    stream_url: direct_url,
                    quality: parse_quality_label(&quality_raw),
                    is_hls: false,
                    headers,
                    subtitles: Vec::new(),
                });
            }
        }
    }

    Ok(info)
}

/// Resolves a mirror stream (`admin-ajax.php` for Otakudesu, or `?player=N` server tab for LK21).
pub async fn resolve_mirror_stream(
    db: &Database,
    client: &reqwest::Client,
    source_id: &str,
    data_content: &str,
) -> Result<Option<String>, CoreError> {
    if source_id == "src_film_02" {
        return lk21::resolve_server_tab(client, data_content).await;
    }
    let source = config::get_source(db, source_id)?;
    otakudesu::resolve_mirror_ajax(client, &source.base_url, data_content).await
}

/// Extracts Kusonime batch download packages from a batch detail page URL.
pub async fn get_batch_downloads(
    db: &Database,
    client: &reqwest::Client,
    source_id: &str,
    page_url: &str,
) -> Result<Vec<BatchPackage>, CoreError> {
    let source = config::get_source(db, source_id)?;
    let (html, final_url) = fetch_html_with_redirect_check(db, client, &source, page_url).await?;
    Ok(kusonime::parse_batch_packages_from_html(&html, &final_url))
}

/// Searches across one specific source or concurrently across all enabled sources in a category.
pub async fn search_all(
    db: &Database,
    client: &reqwest::Client,
    query: &str,
    category: Option<&str>,
    source_id: Option<&str>,
    page: u32,
    user_agent: &str,
) -> Result<Vec<MediaItem>, CoreError> {
    let provider = GenericHtmlProvider::new(user_agent);

    if let Some(sid) = source_id.filter(|s| !s.is_empty()) {
        let source = config::get_source(db, sid)?;
        return provider.search(db, client, &source, query, page).await;
    }

    let wanted_cat = category.unwrap_or("all").to_lowercase();
    let sources: Vec<_> = config::list_sources(db)?
        .into_iter()
        .filter(|s| {
            s.is_enabled
                && !s.base_url.trim().is_empty()
                && (wanted_cat == "all" || s.category.eq_ignore_ascii_case(&wanted_cat))
        })
        .collect();

    let futs = sources
        .iter()
        .map(|src| provider.search(db, client, src, query, page));
    let results = futures_util::future::join_all(futs).await;

    let mut merged = Vec::new();
    for items in results.into_iter().flatten() {
        merged.extend(items);
    }
    Ok(merged)
}

fn card_to_hero(card: &HomeCardItem) -> HeroItem {
    HeroItem {
        media_id: card.media_id.clone(),
        source_id: card.source_id.clone(),
        category: card.category.clone(),
        title: card.raw_title.clone(),
        overview: None,
        poster_url: card.thumbnail_url.clone(),
        backdrop_url: None,
        rating: None,
        release_year: None,
        page_url: card.page_url.clone(),
    }
}
