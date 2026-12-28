# `core-rust` — Local-First Embedded Media Backend Engine (AI & Frontend Handoff Guide)

> **Status**: Production-ready local backend (`core-rust` + `core-http`, 96 REST endpoints, 0 API keys required by default).  
> **Target Clients**: Desktop Web / Tauri v2 (React, Vue, Svelte, Next, etc.) & Android Smart TV (Kotlin via UniFFI).

Dokumen ini adalah panduan utama untuk **Frontend Developer maupun AI Agent** agar memahami arsitektur, alur data, kontrak API, dan aturan penting backend ini tanpa salah paham.

---

## 1. Apa Itu Project Ini?

`core-rust` adalah **mesin backend media 100% lokal (zero-VPS, tanpa server cloud)** yang menyatukan **4 dunia media** dalam satu aplikasi:

1. **Anime** — Streaming per episode bebas iklan (direct MP4) + jadwal rilis harian + download batch (BD/Movie/OVA) + metadata/seiyuu.
2. **Film & Series** — Streaming film & serial TV multi-server + metadata cast/sinopsis/backdrop.
3. **Music** — YouTube Music & SoundCloud + direct audio stream + **synced lyrics karaoke** (cache offline) + profil lengkap musisi.
4. **Local Media Library (Ala Plex/Jellyfin Lokal)** — Auto-detect folder video/audio di disk, upload/import file lokal, auto-attach subtitle `.srt`/`.vtt`, edit metadata manual, auto-search metadata online, & **HTTP Range streaming (`206 Partial Content`)**.

Seluruh fitur pengguna (**Playlist/Collections, Library/Favorites, Watch & Play History, Queue, Search History, Multi-Profile + PIN, Backup JSON, Storage Cleaner, Downloads, Subtitles**) bersifat **Unified (1 sistem lintas Anime, Film, Series, Music, & Local Media)** — bukan duplikasi per modul.

---

## 2. Struktur Folder & Path Penting

```text
D:\coding\core-rust/
├── README.md                              # Dokumen ini (overview & FE handoff)
├── Cargo.toml                             # Core Rust library crate (rlib, cdylib, staticlib + UniFFI) — TANPA axum
├── src/
│   ├── lib.rs                             # Entry point `CoreEngine` & seluruh kontrak UniFFI
│   ├── models.rs                          # Source of truth seluruh struct DTO request/response
│   ├── db/schema.sql                      # Skema SQLite WAL + Foreign Keys
│   ├── config/                            # Dynamic URLs, auto-redirect 301/302, ping, remote_config sync
│   ├── scraper/                           # Otakudesu, Kusonime, Layarkaca21 (LK21), IDLIX (disabled), direct extractor
│   ├── metadata/                          # Title sanitizer + TMDB (opsional) + 0-API-key fallback (IMDb CDN, TVMaze, Jikan→AniList)
│   ├── music/                             # YouTube Music, SoundCloud, LRCLIB synced lyrics, Deezer+Wikipedia artist info
│   ├── home/                              # Home feed orchestrator (global, anime, film)
│   ├── download/                          # Chunked download manager (.part -> rename) + Watch/Play history + local-first playback
│   ├── subtitle/                          # Local & external .srt/.vtt manager
│   └── library/                           # Unified Features 1–9 (collections, favorites, queue, search_history, storage, backup, profiles, local_media)
├── core-http/                             # Thin local REST API adapter (Axum 0.8 + CORS)
│   └── src/routes/                        # Modul router: anime.rs, film.rs, music.rs, local.rs, system.rs
├── docs/
│   ├── REST_API_PLANNING.md               # Tabel ringkas seluruh 96 endpoint & parameter
│   ├── UNIFIED_FEATURES_PLANNING.md       # Desain arsitektur Fitur Unified 1–8
│   ├── openapi.json                       # Spesifikasi OpenAPI 3.1.0 (78 paths, 96 ops)
│   └── core-rust.postman_collection.json  # Postman / Bruno Collection v2.1 (6 folder, 96 request)
└── scraping-specs/                        # Spesifikasi selector HTML JSON & remote_config.json
```

---

## 3. Cara Menjalankan & Menghubungkan Frontend

### Mode A — Web / Desktop Dev via REST API (`core-http`)
Jalankan server lokal (binding `127.0.0.1:8787`, CORS sudah dibuka untuk FE dev):
```powershell
cd D:\coding\core-rust\core-http
cargo run
```
- **Base URL**: `http://127.0.0.1:8787/api/v1`
- **Health Check**: `GET http://127.0.0.1:8787/api/v1/system/health`
- **Live OpenAPI 3.1 JSON**: `GET http://127.0.0.1:8787/api/v1/system/openapi.json`
- **Generate TypeScript Types otomatis untuk FE**:
  ```bash
  npx openapi-typescript http://127.0.0.1:8787/api/v1/system/openapi.json -o src/types/api.d.ts
  ```
  *(Atau baca file statis [docs/openapi.json](docs/openapi.json) tanpa perlu menyalakan server.)*

### Mode B — Native Embedded (Tauri v2 / Android Smart TV)
- **Tauri v2 (`src-tauri/Cargo.toml`)**: Tambahkan `core-rust = { path = "../../core-rust" }` dan panggil method `CoreEngine` langsung dari Tauri commands (tanpa HTTP overhead).
- **Android Smart TV**: Generate Kotlin bindings lewat `uniffi-bindgen` dari target `cdylib`/`staticlib` (`target/release/core_rust.dll` / `.so`).

---

## 4. Standar Response & Error API

Semua endpoint JSON (kecuali `/api/v1/local/media/{local_id}/stream` dan `/api/v1/system/openapi.json`) mengikuti envelope standar:

```json
// Sukses
{
  "ok": true,
  "data": { ... },
  "meta": { "page": 1, "source_id": "src_anime_01", "count": 20 }
}

// Error
{
  "ok": false,
  "error": {
    "code": "INVALID_CONFIG | NOT_FOUND | UPSTREAM_NETWORK_ERROR | UPSTREAM_PARSE_ERROR | INTERNAL_STORAGE_ERROR",
    "message": "Penjelasan error"
  }
}
```

---

## 5. Kontrak & Alur Tiap Modul (Jangan Sampai Salah Paham!)

### A. Modul Anime (`/api/v1/anime/...`)
- **Sumber aktif**:
  - `src_anime_01` (`https://otakudesu.host`): Home On-Going & Complete, jadwal rilis harian (`/anime/schedule`), genre, detail + daftar episode, & **streaming per episode**.
  - `src_anime_02` (`https://kusonime.com`): Katalog batch (`BD`, `Movie`, `OVA`, `ONA`, `Special`), seasons, genre, & **download batch** (`/anime/batch-downloads`).
- **Streaming bebas iklan**: `GET /api/v1/anime/streams?page_url=...` otomatis membuka redirect `link.desustream.com` dan menormalkan link Pixeldrain menjadi direct `video/mp4` (`360p`–`1080p`) pada field `direct_streams`. Gunakan `direct_streams` terlebih dahulu di `<video>` player; `default_embed_url` / `mirrors` hanya fallback iframe.
- **Metadata**: `GET /api/v1/anime/detail?page_url=...&enrich=true` otomatis mengambil sinopsis, backdrop HD, rating, dan hingga 12 seiyuu/karakter dari Jikan v4 dengan fallback otomatis ke AniList GraphQL (**0 API key**).

### B. Modul Film & Series (`/api/v1/film/...`)
- **Sumber aktif**: `src_film_02` (`https://tv2.layarkaca21.dad` — Layarkaca21).
- **Catatan penting**: `src_film_01` (IDLIX) sengaja **`is_enabled: false`** karena proteksi Cloudflare 403. Jangan hardcode `src_film_01` sebagai default.
- **Multi-server player**: `GET /api/v1/film/streams?page_url=...` mengembalikan embed utama + daftar tab server (`Server 1`, `Server 2`, `Server 3`). Untuk pindah server, panggil `GET /api/v1/film/streams/resolve-mirror?source_id=src_film_02&data_content=<mirror_data>`.
- **Metadata**: Jalan **tanpa API key** (fallback IMDb suggestion CDN untuk Movie & TVMaze + cast untuk Series). Jika user mengisi `tmdb_api_key` lewat `PUT /api/v1/system/settings/tmdb_api_key`, backend otomatis memakai TMDB.

### C. Modul Music (`/api/v1/music/...`)
- **Sumber aktif**: `src_music_01` (YouTube Music) & `src_music_02` (SoundCloud) — **0 API key**.
- **Audio stream**: `GET /api/v1/music/stream?source=...&track_id=...&stream_hint=...&title=...&artist=...` mengembalikan direct audio HLS `.m3u8` / `.mp3` untuk SoundCloud (bisa diputar langsung di `<audio>` / `hls.js`) dan fallback/embed untuk YouTube Music.
- **Synced Lyrics (Karaoke)**: `GET /api/v1/music/lyrics?track=...&artist=...&duration=...` mengembalikan:
  - `synced_lines`: array `[{ "time_ms": 12340, "text": "..." }]` yang **sudah di-parse backend** (FE cukup bandingkan dengan `audio.currentTime * 1000`, tidak perlu parse `.lrc` sendiri!).
  - Hasil lirik otomatis tersimpan di SQLite `lyrics_cache` agar bisa dibaca offline.
- **Profil Musisi**: `GET /api/v1/music/artist?name=...` mengembalikan foto HD, jumlah fans, bio Wikipedia, top tracks, dan daftar album (Deezer + Wikipedia, **0 API key**).

### D. Modul Unified Local (`/api/v1/local/...`)
Gunakan nilai `media_type` yang konsisten: `"anime"`, `"movie"`, `"series"`, `"music"`, atau `"local"`.

1. **Collections / Playlists** (`/local/collections`): Satu endpoint untuk semua jenis playlist (`kind`: `"mixed"`, `"music"`, `"film"`, `"anime"`), dukung reorder item (`PUT .../reorder`).
2. **Library & Favorites** (`/local/library`): Bookmark, status (`"active"`, `"planned"`, `"completed"`, `"on_hold"`, `"dropped"`), toggle favorit ❤️, rating 1–10, dan catatan pribadi.
3. **Watch & Play History** (`/local/watch-history`): Simpan progres `position_ms` & `duration_ms` (mendukung Continue Watching, Recently Played, & `sort=most_played`).
4. **Playback Queue / Up Next** (`/local/queue`): Mode `"append"`, `"play_next"`, atau `"replace"`.
5. **Search History** (`/local/search-history`): Tercatat otomatis saat search, bisa difilter per `scope` atau dihapus.
6. **Offline Storage & Cache** (`/local/storage`, `/local/storage/clean-cache`): Ringkasan ukuran `downloads/`, `uploads/`, `subtitles/`, SQLite DB, jumlah cache metadata/lirik, & vacuum DB.
7. **Backup Export / Import JSON** (`/local/backup/export`, `/local/backup/import`): Pindah data antar perangkat secara atomik (tidak pernah mengekspor secret seperti `tmdb_api_key`).
8. **Multi-Profile Lokal + PIN** (`/local/profiles`): Profil `"default"` selalu ada. Setelah `POST /local/profiles/{id}/switch`, **FE wajib me-refetch/invalidate** data `collections`, `library`, `watch-history`, `queue`, `search-history`, `folders`, dan `local/media` karena seluruh data tersebut otomatis terisolasi per profil aktif!
9. **Local Media Library (Auto-Detect, Upload, Edit, Auto-Match, Range Stream)**:
   - **Auto-Detect Folder**: `POST /local/folders` lalu `POST /local/folders/{folder_id}/scan` (mendukung video `mp4/mkv/webm/avi/mov/m4v` & audio `mp3/flac/m4a/wav/ogg/opus/aac`, smart filename parser, & auto-attach `.srt`/`.vtt` pendamping).
   - **Upload File Lokal**: `POST /api/v1/local/media/upload?filename=Film.2024.mp4&media_type=movie&auto_match=true` dengan **raw binary body** (`Content-Type: application/octet-stream`), **BUKAN `multipart/form-data`**! Streaming O(1) RAM tanpa batas 2 MB.
   - **Edit Manual**: `PATCH /api/v1/local/media/{local_id}` untuk ubah judul, kategori, artist/album, sinopsis, poster, tahun, atau path subtitle.
   - **Auto-Search Metadata**: `POST /api/v1/local/media/{local_id}/auto-match` (opsional body `{ "query": "...", "media_type": "movie|series|anime|music" }`) untuk otomatis mengisi poster, backdrop, sinopsis, rating, dll.
   - **Streaming Video/Audio Lokal**: `GET /api/v1/local/media/{local_id}/stream` mendukung **`Range: bytes=start-end` (`206 Partial Content`)** sehingga bisa langsung dipasang sebagai `src` pada tag `<video>` / `<audio>` HTML5 lengkap dengan seek bar.
10. **Local-First Playback, Downloads & Subtitles**:
    - Sebelum memutar episode online, panggil `POST /api/v1/local/playback/resolve`: jika sudah di-download, backend mengembalikan `is_local: true` + `uri` file lokal agar hemat kuota dan bebas buffering.

### E. Modul System & Resiliensi Sumber (`/api/v1/system/...`)
- Karena situs scraping bisa ganti domain sewaktu-waktu, sediakan halaman **Settings → Scraping Sources** di FE yang memanggil:
  - `GET /api/v1/system/sources` — daftar semua sumber.
  - `GET /api/v1/system/sources/ping` — cek status live, HTTP status, latency (ms), & deteksi redirect domain baru secara paralel.
  - `PATCH /api/v1/system/sources/{source_id}` — edit `base_url`, `search_path_template`, atau `is_enabled` tanpa update aplikasi.
  - `POST /api/v1/system/sources/sync` — sinkronisasi otomatis dari URL `remote_config.json`.

---

## 6. Aturan Keras untuk AI Agent / Developer

1. **Jangan modifikasi `core-rust/Cargo.toml` untuk menambah web framework (`axum`/dll)** — `core-rust` harus tetap ringan untuk Tauri & Android UniFFI; semua HTTP route ada di `core-http`.
2. **Jangan mengarang nama field JSON** — selalu rujuk [src/models.rs](src/models.rs) dan [docs/openapi.json](docs/openapi.json) sebagai *source of truth*.
3. **Semua query FE ke backend lokal** mengarah ke `http://127.0.0.1:8787/api/v1` (atau via Tauri invoke jika embedded). Jangan pernah scrape situs target langsung dari Frontend/Browser (terkena CORS & melanggar arsitektur).
4. **Rekomendasi Struktur UI Frontend**:
   - Navigasi utama 5–6 tab bersih: **Home**, **Anime**, **Film & Series**, **Music**, **Local Media**, dan **Library** (Playlists, Favorites, History, Downloads) + tombol **Profile Switcher** & **Settings (Sources Health, Storage, Backup)**.
   - Persistent mini-player musik (dengan tombol **Synced Lyrics** & **Up Next Queue**).
