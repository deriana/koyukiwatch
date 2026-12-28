# REST API & Frontend Integration Planning — `core-rust`

> **Versi**: v1.0.0 — Planning Document (Belum Implementasi Kode)  
> **Tanggal**: 28 Desember 2026  
> **Cakupan**: Kontrak REST API lokal untuk konsumsi Frontend (Desktop WebView / React / Next.js / Flutter / Postman) di atas engine `core-rust`, mencakup **Home (Netflix-style)**, **Tab Anime**, **Tab Film & Series**, **Jadwal Rilis**, **Genre & Season**, **Search**, **Detail + Cast/Seiyuu**, **Stream/Batch**, **Local-First Playback**, **Download Manager**, dan **Settings**.

---

## 1. Posisi Arsitektur (Menjaga Kepatuhan PRD `core-rust`)

Sesuai PRD `core-rust` v2.0.0, inti bisnis tetap berada di library **`core-rust`** (`rlib`/`cdylib`/`staticlib`) yang 100% local-first dan zero-VPS.  
Agar Frontend bisa mengakses semua fitur lewat **REST API** (untuk dev/testing Web FE atau arsitektur client-server lokal) **tanpa membebani ukuran binary Android Smart TV (`.so` < 10 MB)**, REST API dirancang sebagai **thin adapter opsional**:

```text
+-------------------------------------------------------------------+
| FRONTEND CONSUMERS                                                |
|  - Web / React / Next.js / Dev Tools  ---> HTTP REST (localhost)  |
|  - Desktop Tauri v2                   ---> Direct rlib / HTTP     |
|  - Android Smart TV (Kotlin/Compose)  ---> Direct UniFFI (.so)    |
+--------------------------+-----------------------+----------------+
                           |                       |
          (Optional thin adapter:                  | (Direct Call / FFI)
           feature = "http-server"                 |
           atau crate core-http)                   |
                           v                       |
              +------------------------+           |
              | Local REST API Wrapper |           |
              | (Axum, 127.0.0.1:8787) |           |
              +------------+-----------+           |
                           |                       |
                           v                       v
         +===================================================+
         |            Arc<CoreEngine> (core-rust)            |
         |  Home/Browse | Schedule | Search | Detail+Credits |
         |  Streams/Batch | Metadata Cache | Downloads | DB  |
         +===================================================+
```

### Prinsip Desain Penting
1. **Zero Duplication**: Handler REST API hanya meneruskan request ke method `CoreEngine` dan men-serialize struct DTO yang sama (`serde::Serialize`).
2. **Pemisahan Konteks Anime vs Film/Series**: Satu engine, tetapi dibedakan di endpoint/tab (`home`, `home/anime`, `home/movies`) karena taksonomi Anime (Jadwal Rilis, Season, Per-Episode vs Batch BD, Seiyuu) berbeda dengan Film/Series (Movie/TV, Collections, Director/Cast).
3. **Pemisahan Tanggung Jawab Data**:
   - **Web Scraping** (`otakudesu.host`, `kusonime.com`, `z4.idlixku.com` / sumber film SSR) → Katalog, Jadwal, Genre, Episode, Stream URL, Batch Download Links.
   - **Metadata API** (`TMDB` untuk Film/Series; `Jikan v4` + fallback `AniList GraphQL` untuk Anime) → Poster HD, Backdrop 16:9, Sinopsis, Rating, **Cast/Aktor/Director/Karakter & Seiyuu + Foto**, dan Trailer YouTube (di-cache 7 hari di SQLite).

---

## 2. Konvensi Global REST API

- **Base URL (Localhost Only)**: `http://127.0.0.1:8787/api/v1`
- **Content-Type**: `application/json`
- **Format Response Sukses**:
  ```json
  {
    "ok": true,
    "data": {},
    "meta": {
      "page": 1,
      "has_next": true,
      "source_id": "src_anime_01",
      "cached": false
    }
  }
  ```
- **Format Response Error (Mapping dari `CoreError`)**:
  | `CoreError` Variant | HTTP Status | Error Code |
  | :--- | :---: | :--- |
  | `CoreError::Config` | `400 Bad Request` | `INVALID_CONFIG` |
  | `CoreError::NotFound` | `404 Not Found` | `NOT_FOUND` |
  | `CoreError::Network` | `502 Bad Gateway` | `UPSTREAM_NETWORK_ERROR` |
  | `CoreError::Parse` | `502 Bad Gateway` | `UPSTREAM_PARSE_ERROR` |
  | `CoreError::Database` / `CoreError::Io` | `500 Internal Server Error` | `INTERNAL_STORAGE_ERROR` |

  ```json
  {
    "ok": false,
    "error": {
      "code": "NOT_FOUND",
      "message": "Scraping source 'src_unknown' not found"
    }
  }
  ```

---

## 3. Daftar Lengkap Endpoint & Kontrak FE

### A. System & Health
| Method | Endpoint | Fungsi | Mapping `CoreEngine` |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/health` | Cek status engine, versi, dan status DB WAL | `health()` *(baru)* |

---

### B. Home Feeds (Struktur Carousel ala Netflix)

| Method | Endpoint | Fungsi | Sumber Data |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/home` | **Beranda Gabungan**: Hero Spotlight + Continue Watching + Offline Downloads + Highlight Film Trending + Highlight Anime On-Going | SQLite + `src_film_01` + `src_anime_01` + Metadata Cache |
| `GET` | `/api/v1/home/anime` | **Tab Anime**: Hero Anime + On-Going Terbaru (`otakudesu`) + Complete Anime (`otakudesu`) + Batch BD Terbaru (`kusonime`) | `src_anime_01` + `src_anime_02` + Jikan/AniList |
| `GET` | `/api/v1/home/movies` | **Tab Film & Series**: Hero Film + Trending Now + Recently Added Movies + Recently Added Series + Network Originals + Collections | `src_film_01` (+ `src_film_02`) + TMDB |

**Contoh Response `GET /api/v1/home`:**
```json
{
  "ok": true,
  "data": {
    "hero": [
      {
        "media_id": "src_anime_01_abc123",
        "source_id": "src_anime_01",
        "category": "anime",
        "title": "Sousou no Frieren Season 2",
        "overview": "...",
        "poster_url": "https://cdn.myanimelist.net/...",
        "backdrop_url": "https://s4.anilist.co/file/anilistcdn/media/anime/banner/...",
        "rating": 8.99,
        "release_year": 2026,
        "page_url": "https://otakudesu.host/anime/sousou-frieren-s2-sub-indo/"
      }
    ],
    "rows": [
      {
        "row_id": "continue_watching",
        "title": "Lanjutkan Menonton",
        "kind": "local_history",
        "items": []
      },
      {
        "row_id": "offline_downloads",
        "title": "Tersedia Offline",
        "kind": "local_downloads",
        "items": []
      },
      {
        "row_id": "anime_ongoing",
        "title": "Anime On-Going Terbaru",
        "kind": "remote_carousel",
        "source_id": "src_anime_01",
        "more_endpoint": "/api/v1/anime/ongoing?page=1",
        "items": [
          {
            "media_id": "src_anime_01_9f12a...",
            "source_id": "src_anime_01",
            "category": "anime",
            "raw_title": "Spirit Circle",
            "page_url": "https://otakudesu.host/anime/spirit-circle-sub-indo/",
            "thumbnail_url": "https://otakudesu.host/wp-content/uploads/2026/12/161604.jpg",
            "badge": "Episode 7",
            "subtitle_meta": "Minggu • 28 Des"
          }
        ]
      },
      {
        "row_id": "anime_batch_latest",
        "title": "Anime Batch & BD Terbaru",
        "kind": "remote_carousel",
        "source_id": "src_anime_02",
        "more_endpoint": "/api/v1/anime/batch?page=1",
        "items": []
      },
      {
        "row_id": "movies_trending",
        "title": "Trending Film & Series",
        "kind": "remote_carousel",
        "source_id": "src_film_01",
        "items": []
      }
    ]
  }
}
```

---

### C. Jadwal Rilis, Genre, Season & Katalog Browse

| Method | Endpoint | Query Params | Sumber & Selector Terverifikasi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/anime/schedule` | `day=all\|senin\|selasa\|...` | `otakudesu.host/jadwal-rilis/` (`div.kglist321`, `h2`, `ul li a`) |
| `GET` | `/api/v1/anime/ongoing` | `page=1` | `otakudesu.host/ongoing-anime/page/{page}/` (`div.venz`) |
| `GET` | `/api/v1/anime/complete` | `page=1` | `otakudesu.host/complete-anime/page/{page}/` (`div.venz`) |
| `GET` | `/api/v1/anime/batch` | `page=1`, `type=all\|bd\|movie\|ova\|ona\|special` | `kusonime.com/page/{page}/`, `/anime-list-bd/`, `/anime-movie-list/`, `/seasons/ova/` |
| `GET` | `/api/v1/anime/seasons` | — | `kusonime.com/seasons-list/` (220 season/tahun) |
| `GET` | `/api/v1/anime/seasons/{slug}` | `page=1` | `kusonime.com/seasons/{slug}/page/{page}/` (`div.kover`) |
| `GET` | `/api/v1/genres` | `category=all\|anime\|movie` | Gabungan `otakudesu` (`/genre-list/`), `kusonime` (`/genres/`), `idlix` (`/genre`) |
| `GET` | `/api/v1/browse/genre/{slug}` | `category=anime\|movie`, `source_id?`, `page=1` | `otakudesu` (`/genres/{slug}/` → `.col-anime-con`), `kusonime` (`/genres/{slug}/` → `.kover`), `idlix` (`/genre/{slug}`) |
| `GET` | `/api/v1/movies/catalog` | `type=movie\|series`, `page=1` | `z4.idlixku.com/movie` & `/series` (atau `src_film_02` SSR) |
| `GET` | `/api/v1/movies/collections` | — | `z4.idlixku.com/collection` (68 koleksi via JSON-LD `CollectionPage`) |

**Contoh Response `GET /api/v1/anime/schedule`:**
```json
{
  "ok": true,
  "data": {
    "source_id": "src_anime_01",
    "days": [
      {
        "day": "Senin",
        "items": [
          {
            "media_id": "src_anime_01_...",
            "title": "Doumo, Suki na Hito ni Horegusuri wo Irai sareta Majo desu.",
            "page_url": "https://otakudesu.host/anime/doumo-suki-majo-sub-indo/"
          }
        ]
      }
    ]
  }
}
```

---

### D. Search (Pencarian Terpadu & Per Sumber)

| Method | Endpoint | Query Params | Perilaku |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/search` | `q` (wajib), `category=all\|anime\|movie`, `source_id?`, `page=1` | Memanggil `CoreEngine::search_media` secara paralel (`futures_util::join_all`) ke semua sumber aktif sesuai filter, lalu mengelompokkan hasil per kategori/sumber. |

**Catatan Penting Search per Sumber:**
- `src_anime_01` (`otakudesu.host`): `/?s={query}&post_type=anime` → **Siap pakai (SSR)**.
- `src_anime_02` (`kusonime.com`): `/?s={query}&post_type=post` → **Siap pakai (SSR)**.
- `src_film_01` (`z4.idlixku.com`): `/search?q={query}` saat ini **CSR (skeleton only)** → perlu sumber film SSR tambahan (`src_film_02`) atau reverse-inspect endpoint JSON internal jika ingin search film berjalan penuh.

---

### E. Detail Media, Cast/Seiyuu, Episode, Stream & Batch Links

| Method | Endpoint | Query Params | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/media/detail` | `source_id`, `page_url`, `category=anime\|movie\|series`, `enrich=true` | Menggabungkan data detail scraping (daftar episode `otakudesu` / link batch `kusonime`) + metadata kaya (sinopsis, backdrop HD, rating, **cast/seiyuu + foto**, trailer) dari TMDB/Jikan/AniList. |
| `GET` | `/api/v1/metadata` | `title`, `category=anime\|movie\|series`, `include_credits=true` | Memanggil Title Sanitizer → Cache SQLite 7 hari → TMDB / Jikan / AniList. |
| `GET` | `/api/v1/streams` | `source_id`, `page_url` | Mengekstrak stream `.mp4`/`.m3u8`, default embed iframe, daftar mirror kualitas (`360p`/`480p`/`720p` termasuk resolusi AJAX `otakudesu`), `headers` (`Referer`, `User-Agent`), dan subtitle web. |
| `GET` | `/api/v1/streams/resolve-mirror` | `source_id`, `data_content` | *(Khusus Otakudesu)* Resolve mirror `data-content` (base64) lewat `POST /wp-admin/admin-ajax.php` menjadi URL iframe/stream. |
| `GET` | `/api/v1/batch-downloads` | `source_id`, `page_url` | *(Khusus Kusonime)* Mengembalikan daftar paket download batch per resolusi (`360P`, `480P`, `720P`, `1080P`, `Subtitle`) beserta daftar host mirror. |

**Contoh Response `GET /api/v1/media/detail` (Hybrid Scraping + Metadata API):**
```json
{
  "ok": true,
  "data": {
    "media_id": "src_anime_01_...",
    "source_id": "src_anime_01",
    "category": "anime",
    "raw_title": "Sousou no Frieren Season 2 Subtitle Indonesia",
    "metadata": {
      "provider": "anilist",
      "external_id": "182255",
      "clean_title": "Frieren: Beyond Journey's End Season 2",
      "overview": "...",
      "poster_url": "https://s4.anilist.co/.../large.jpg",
      "backdrop_url": "https://s4.anilist.co/.../banner.jpg",
      "rating": 8.99,
      "release_year": 2026,
      "genres": ["Adventure", "Drama", "Fantasy"],
      "studios": ["Madhouse"],
      "trailer_youtube_id": "abc123XYZ",
      "credits": [
        {
          "role_type": "character_va",
          "name": "Atsumi Tanezaki",
          "character": "Frieren",
          "avatar_url": "https://s4.anilist.co/..."
        }
      ]
    },
    "episodes": [
      {
        "episode_id": "ep_10",
        "title": "Sousou no Frieren Season 2 Episode 10 (End) Subtitle Indonesia",
        "page_url": "https://otakudesu.host/episode/snf-s2-episode-10-sub-indo/",
        "released_at": "28 Des"
      }
    ],
    "batch_packages": []
  }
}
```

---

### F. Local-First Playback & Watch History

| Method | Endpoint | Body / Query | Mapping `CoreEngine` |
| :--- | :--- | :--- | :--- |
| `POST` | `/api/v1/playback/resolve` | `{ media_id, episode_id, fallback_stream }` | `resolve_playback(...)` → Prioritas file offline jika ada & utuh + subtitle + `resume_position_ms` |
| `GET` | `/api/v1/watch-history` | `limit=20` | `list_watch_history(limit)` *(baru — untuk row Continue Watching)* |
| `PUT` | `/api/v1/watch-history` | `{ media_id, episode_id, position_ms, duration_ms }` | `save_watch_progress(...)` |
| `DELETE` | `/api/v1/watch-history/{media_id}/{episode_id}` | — | Hapus item dari daftar Continue Watching *(baru)* |

---

### G. Download Manager & Subtitle

| Method | Endpoint | Body / Query | Mapping `CoreEngine` |
| :--- | :--- | :--- | :--- |
| `POST` | `/api/v1/downloads` | `{ media_id, episode_id, stream_url, headers }` | `start_download(...)` → Return `{ download_id }` |
| `GET` | `/api/v1/downloads` | `status?` | `list_downloads(status)` *(baru — untuk halaman Downloads & Home Offline Row)* |
| `GET` | `/api/v1/downloads/{download_id}` | — | `get_download_status(download_id)` |
| `DELETE` | `/api/v1/downloads/{download_id}` | — | `delete_download(download_id)` (clean delete file video + managed subtitles + DB) |
| `GET` | `/api/v1/subtitles` | `media_id`, `episode_id` | `list_subtitles(...)` |
| `POST` | `/api/v1/subtitles/local` | `{ media_id, episode_id, language, file_path }` | `attach_local_subtitle(...)` (`.srt`/`.vtt` only) |
| `POST` | `/api/v1/subtitles/download` | `{ media_id, episode_id, language, sub_url }` | `download_subtitle(...)` (`is_managed_file = 1`) |

---

### H. Sources (Dynamic URL, Ping Health) & Settings

| Method | Endpoint | Body / Query | Mapping `CoreEngine` |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/sources` | — | `list_sources()` |
| `GET` | `/api/v1/sources/ping` | — | `ping_all_sources()` (ping paralel semua sumber: `reachable`, `http_status`, `latency_ms`, `redirected`, auto-save domain baru) |
| `GET` | `/api/v1/sources/{source_id}/ping` | — | `ping_source(source_id)` (cek koneksi 1 sumber setelah edit URL) |
| `PATCH` | `/api/v1/sources/{source_id}` | `{ base_url?, search_path_template?, is_enabled? }` | `update_source(...)` (edit URL / template / toggle aktif & kembalikan data terbaru) |
| `PATCH` | `/api/v1/sources/{source_id}/url` | `{ new_url }` | `update_source_url(source_id, new_url)` |
| `POST` | `/api/v1/sources/sync` | `{ config_url }` | `sync_remote_config(config_url)` |
| `GET` | `/api/v1/settings/{key}` | — | `get_setting(key)` |
| `PUT` | `/api/v1/settings/{key}` | `{ value }` (`null` untuk hapus) | `set_setting(key, value)` |

---

## 4. Roadmap Implementasi (Tahapan Eksekusi)

Urutan pengerjaan yang disarankan agar FE bisa langsung mulai integrasi lebih cepat:

1. **Stage 1 — Perluasan Model & Core Methods di `core-rust`**:
   - Tambah DTO baru (`HomeFeed`, `HomeRow`, `ScheduleDay`, `GenreItem`, `SeasonItem`, `CreditPerson`, `EpisodeEntry`, `BatchPackage`, `MediaDetailResponse`, `WatchHistoryEntry`).
   - Tambah query helper SQLite (`list_watch_history`, `list_downloads`).
   - Tambah enrich `credits` (cast/director/seiyuu), `backdrop_url`, dan `trailer_youtube_id` pada `src/metadata/tmdb.rs` & `src/metadata/anime.rs` (simpan ke `metadata_cache.raw_json` tanpa breaking schema).
2. **Stage 2 — Provider Spesifik Situs (Otakudesu & Kusonime)**:
   - Implementasi parser khusus untuk `otakudesu.host` (Home Ongoing/Complete, Jadwal Rilis, Genre `.col-anime-con`, Detail Episode List, dan Mirror `admin-ajax.php`).
   - Implementasi parser khusus untuk `kusonime.com` (Home/Search `.kover`, Genre, Seasons, dan Batch Download `div#dl .smokeddlrh`).
   - Implementasi parser katalog SSR `z4.idlixku.com` (`section.sr-only` + `JSON-LD` untuk Home/Movie/Series/Genre/Collections).
3. **Stage 3 — Optional Local REST API Adapter (`core-http` atau Cargo feature `http-server`)**:
   - Tambahkan thin HTTP server menggunakan `axum` (hanya dikompilasi untuk Desktop/Dev, **tidak** masuk build Android `.so`).
   - Bind khusus `127.0.0.1:8787`, CORS dev, dan mapping semua endpoint di Section 3 ke `Arc<CoreEngine>`.
4. **Stage 4 — Pengujian End-to-End & OpenAPI / Postman Collection**:
   - Tambah integration test untuk setiap endpoint REST & pastikan `cargo test`, `cargo clippy -- -D warnings`, dan `cargo build --release` (tanpa feature `http-server`) tetap bersih.

---

## 5. Keputusan Terbuka Sebelum Eksekusi Kode

1. **Sumber Film SSR (`src_film_02`)**: Karena `z4.idlixku.com` CSR di halaman `/search?q=` dan player, apakah kamu ingin menambahkan 1 website film SSR tambahan sebagai `src_film_02` sebelum masuk Stage 2?
2. **Bentuk REST Adapter**: Apakah REST API ini ingin ditaruh sebagai:
   - **Opsi A (Disarankan)**: Binary/crate terpisah di workspace (`core-http/` yang memakai `core-rust` sebagai dependency) — sehingga `core-rust/Cargo.toml` 100% bersih persis sesuai PRD untuk Android Smart TV & Tauri.
   - **Opsi B**: Cargo optional feature `http-server` di dalam `core-rust`.
