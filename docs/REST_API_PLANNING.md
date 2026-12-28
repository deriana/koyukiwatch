# REST API Reference — `core-http` (Modular Namespace `/api/v1`)

> **Versi**: v2.0.0 — Live Modular API Reference  
> **Base URL (Localhost Only)**: `http://127.0.0.1:8787/api/v1`  
> **Struktur Modul**: `/anime`, `/film`, `/music`, `/local`, `/system` (+ top-level `/home`, `/search`, `/health`)

---

## 1. Standar Response & Error

- **Sukses**: `{ "ok": true, "data": ..., "meta"?: { "page"?, "source_id"?, "count"? } }`
- **Error**: `{ "ok": false, "error": { "code": "INVALID_CONFIG | NOT_FOUND | UPSTREAM_NETWORK_ERROR | UPSTREAM_PARSE_ERROR | INTERNAL_STORAGE_ERROR", "message": "..." } }`

---

## 2. Top-Level Endpoints

| Method | Endpoint | Fungsi |
| :--- | :--- | :--- |
| `GET` | `/api/v1/health` | Status engine & daftar modul aktif |
| `GET` | `/api/v1/home` | Beranda gabungan (Hero + Continue Watching + Offline + Anime + Film/Series) |
| `GET` | `/api/v1/search?q=...&category=all\|anime\|movie&source_id?&page=1` | Pencarian global lintas sumber |

---

## 3. Modul `/api/v1/anime` (`otakudesu.host` + `kusonime.com` + Jikan/AniList)

| Method | Endpoint | Query Params | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/anime/home` | — | Tab Anime (On-Going, Complete, Batch BD terbaru) |
| `GET` | `/api/v1/anime/schedule` | `day=all\|senin\|...` | Jadwal rilis harian Senin–Minggu + Random |
| `GET` | `/api/v1/anime/ongoing` | `page=1` | Daftar anime on-going (paginated) |
| `GET` | `/api/v1/anime/complete` | `page=1` | Daftar anime complete (paginated) |
| `GET` | `/api/v1/anime/batch` | `type=all\|bd\|movie\|ova\|ona\|special`, `page=1` | Daftar anime batch Kusonime |
| `GET` | `/api/v1/anime/seasons` | — | Daftar semua season/tahun rilis (Kusonime) |
| `GET` | `/api/v1/anime/seasons/{slug}` | `page=1` | Katalog anime pada season tertentu |
| `GET` | `/api/v1/anime/genres` | — | Daftar genre anime (`otakudesu` + `kusonime`) |
| `GET` | `/api/v1/anime/genre/{slug}` | `source_id=src_anime_01\|src_anime_02`, `page=1` | Katalog anime per genre |
| `GET` | `/api/v1/anime/search` | `q`, `source_id?`, `page=1` | Pencarian anime |
| `GET` | `/api/v1/anime/detail` | `source_id?`, `page_url`, `enrich=true` | Detail anime + episode/batch + AniList/Jikan backdrop & 12 seiyuu |
| `GET` | `/api/v1/anime/streams` | `source_id?`, `page_url` | Direct MP4 bebas iklan (`360p`–`1080p`), default embed, mirror, & download |
| `GET` | `/api/v1/anime/streams/resolve-mirror` | `source_id?`, `data_content` | Resolve mirror AJAX Otakudesu |
| `GET` | `/api/v1/anime/batch-downloads` | `source_id?`, `page_url` | Link batch download Kusonime (Direct Pixeldrain `.rar` + GDrive `confirm=t`) |

---

## 4. Modul `/api/v1/film` (`tv2.layarkaca21.dad` + TMDB / Free TVMaze & IMDb CDN)

| Method | Endpoint | Query Params | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/film/home` | — | Tab Film & Series (Upload Terupdate, Serial Terbaru, Episode Terbaru, Latest Movies) |
| `GET` | `/api/v1/film/movies` | — | Katalog Film terbaru |
| `GET` | `/api/v1/film/series` | — | Katalog Serial TV terbaru |
| `GET` | `/api/v1/film/genres` | — | Daftar genre film |
| `GET` | `/api/v1/film/genre/{slug}` | `source_id?`, `page=1` | Katalog film per genre |
| `GET` | `/api/v1/film/collections` | — | Daftar koleksi/franchise |
| `GET` | `/api/v1/film/search` | `q`, `source_id?`, `page=1` | Pencarian film & series |
| `GET` | `/api/v1/film/detail` | `source_id?`, `page_url`, `enrich=true` | Detail film/series + daftar episode `/eps/` + metadata (TMDB atau free fallback TVMaze/IMDb CDN tanpa API key!) |
| `GET` | `/api/v1/film/streams` | `source_id?`, `page_url` | Embed player default + daftar Server 1/2/3 |
| `GET` | `/api/v1/film/streams/resolve-mirror` | `source_id?`, `data_content` | Resolve Server 2 / Server 3 (`?player=2`, `?player=3`) |
| `GET` | `/api/v1/film/metadata` | `title`, `type=movie\|series` | Lookup metadata film/series (otomatis jalan meski tanpa TMDB API key) |

---

## 5. Modul `/api/v1/music` (`music.youtube.com` + `soundcloud.com` + LRCLIB + Deezer/Wikipedia)

| Method | Endpoint | Query Params | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/music/home` | — | Tab Music (YouTube Music Home Shelves + SoundCloud Picks) |
| `GET` | `/api/v1/music/search` | `q`, `source=all\|ytmusic\|soundcloud`, `limit=10` | Cari lagu dari YouTube Music & SoundCloud (0 API key) |
| `GET` | `/api/v1/music/stream` | `source`, `track_id`, `stream_hint?`, `title?`, `artist?` | Resolve direct audio `.m3u8`/`.mp3` SoundCloud (bebas iklan) & embed/fallback audio untuk YouTube Music |
| `GET` | `/api/v1/music/lyrics` | `track`, `artist?`, `duration?` | Lirik lagu synced (`.lrc` mentah + array siap pakai `synced_lines: [{ time_ms, text }]`) & plain text via LRCLIB (0 API key) |
| `GET` | `/api/v1/music/artist` | `name` | Profil musisi lengkap: foto HD, bio Wikipedia, jumlah fans, top tracks, & daftar album via Deezer (0 API key) |

---

## 6. Modul `/api/v1/local` (Playback, Watch History, Download Manager, Subtitles)

| Method | Endpoint | Body / Query | Fungsi |
| :--- | :--- | :--- | :--- |
| `POST` | `/api/v1/local/playback/resolve` | `{ media_id, episode_id, fallback_stream }` | Local-first playback resolver (`is_local: true` jika ada file offline) |
| `GET` | `/api/v1/local/watch-history` | `limit=20` | Daftar "Lanjutkan Menonton" |
| `PUT` | `/api/v1/local/watch-history` | `{ media_id, episode_id, position_ms, duration_ms }` | Simpan progress tontonan |
| `DELETE` | `/api/v1/local/watch-history/{media_id}/{episode_id}` | — | Hapus item history |
| `GET` | `/api/v1/local/downloads` | `status?` | Daftar job download |
| `POST` | `/api/v1/local/downloads` | `{ media_id, episode_id, stream_url, headers? }` | Mulai chunked download `.part` → rename |
| `GET` | `/api/v1/local/downloads/{download_id}` | — | Status & progress byte download |
| `DELETE` | `/api/v1/local/downloads/{download_id}` | — | Clean delete video + managed subtitle + DB |
| `GET` | `/api/v1/local/subtitles` | `media_id`, `episode_id` | Daftar subtitle terdaftar |
| `POST` | `/api/v1/local/subtitles/local` | `{ media_id, episode_id, language, file_path }` | Pasang `.srt`/`.vtt` lokal |
| `POST` | `/api/v1/local/subtitles/download` | `{ media_id, episode_id, language, sub_url }` | Unduh `.srt`/`.vtt` eksternal |

---

## 7. Modul `/api/v1/system` (Health, Dynamic URL, Ping, Settings)

| Method | Endpoint | Body / Query | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/system/health` | — | Health check engine |
| `GET` | `/api/v1/system/sources` | — | Daftar semua sumber scraping (anime, film, music) |
| `GET` | `/api/v1/system/sources/ping` | — | Ping paralel semua sumber (`reachable`, `http_status`, `latency_ms`, `redirected`) |
| `GET` | `/api/v1/system/sources/{source_id}/ping` | — | Ping 1 sumber tertentu |
| `PATCH` | `/api/v1/system/sources/{source_id}` | `{ base_url?, search_path_template?, is_enabled? }` | Edit URL, search template, atau status aktif sumber |
| `PATCH` | `/api/v1/system/sources/{source_id}/url` | `{ new_url }` | Edit URL sumber saja |
| `POST` | `/api/v1/system/sources/sync` | `{ config_url }` | Sinkronisasi atomik `remote_config.json` |
| `GET` | `/api/v1/system/settings/{key}` | — | Baca setting |
| `PUT` | `/api/v1/system/settings/{key}` | `{ value }` | Simpan/hapus setting |
