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

## 6. Modul `/api/v1/local` (Unified Cross-Module: Collections, Library, History, Queue, Search History, Storage, Backup, Downloads, Subtitles)

| Method | Endpoint | Body / Query | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` / `POST` | `/api/v1/local/collections` | `kind?` / `{ name, description?, kind?, cover_url? }` | List & buat unified playlist/collection (Music, Film, Anime, Mixed) |
| `PATCH` / `DELETE` | `/api/v1/local/collections/{id}` | `{ name?, description?, cover_url? }` | Edit / hapus collection (cascade items) |
| `GET` / `POST` | `/api/v1/local/collections/{id}/items` | `media_type?` / `AddCollectionItemInput` | List & tambah item ke collection |
| `DELETE` | `/api/v1/local/collections/{id}/items/{media_id}` | — | Hapus item dari collection |
| `PUT` | `/api/v1/local/collections/{id}/reorder` | `{ media_ids: [...] }` | Atur ulang urutan item |
| `GET` / `PUT` | `/api/v1/local/library` | `media_type?`, `status?`, `favorite_only?` | List & upsert unified library (status, ❤️, rating 1–10, notes) |
| `POST` | `/api/v1/local/library/{media_id}/favorite` | `{ is_favorite }` | Toggle favorit ❤️ |
| `DELETE` | `/api/v1/local/library/{media_id}` | — | Hapus item dari library |
| `GET` / `PUT` / `DELETE` | `/api/v1/local/watch-history` | `media_type?`, `sort=recent\|most_played`, `limit=20` | Continue Watching / Recently Played / Most Played / Clear History |
| `DELETE` | `/api/v1/local/watch-history/{media_id}/{episode_id}` | — | Hapus 1 entri history |
| `GET` / `POST` / `DELETE` | `/api/v1/local/queue` | `{ items, mode: "append"\|"play_next"\|"replace" }` | Unified Playback Queue (`Up Next`) |
| `DELETE` | `/api/v1/local/queue/{queue_id}` | — | Hapus 1 item dari queue |
| `GET` / `POST` / `DELETE` | `/api/v1/local/search-history` | `scope?`, `limit=15`, `query?` | Unified Search History lintas modul |
| `GET` | `/api/v1/local/storage` | — | Ringkasan pemakaian disk + jumlah cache metadata & lirik offline |
| `POST` | `/api/v1/local/storage/clean-cache` | — | Hapus metadata cache kedaluwarsa + SQLite `VACUUM` |
| `GET` / `POST` | `/api/v1/local/backup/export` & `/import` | `{ backup_json, merge? }` | Export & import/restore backup JSON antar perangkat secara atomik |
| `GET` / `POST` | `/api/v1/local/profiles` | `{ name, avatar_color?, pin?, is_kids? }` | List & buat profil lokal (isolasi data per profil) |
| `GET` | `/api/v1/local/profiles/active` | — | Profil yang sedang aktif |
| `PATCH` / `DELETE` | `/api/v1/local/profiles/{id}` | `{ name?, avatar_color?, pin?, is_kids? }` | Edit / hapus profil non-default |
| `POST` | `/api/v1/local/profiles/{id}/switch` | `{ pin? }` | Pindah profil aktif (verifikasi PIN bila ada) |
| `POST` | `/api/v1/local/playback/resolve` | `{ media_id, episode_id, fallback_stream }` | Local-first playback resolver (`is_local: true` jika ada file offline) |
| `GET` / `POST` | `/api/v1/local/downloads` | `status?` / `{ media_id, episode_id, stream_url, headers? }` | Daftar & mulai chunked download `.part` → rename |
| `GET` / `DELETE` | `/api/v1/local/downloads/{download_id}` | — | Status progress & clean delete video + managed subtitle + DB |
| `GET` | `/api/v1/local/subtitles` | `media_id`, `episode_id` | Daftar subtitle terdaftar |
| `POST` | `/api/v1/local/subtitles/local` | `{ media_id, episode_id, language, file_path }` | Pasang `.srt`/`.vtt` lokal |
| `POST` | `/api/v1/local/subtitles/download` | `{ media_id, episode_id, language, sub_url }` | Unduh `.srt`/`.vtt` eksternal |
| `GET` / `POST` | `/api/v1/local/folders` | `{ path, media_type?, recursive? }` | Daftar & daftarkan folder lokal untuk auto-detect scan (`auto`/`movie`/`series`/`anime`/`music`) |
| `DELETE` | `/api/v1/local/folders/{folder_id}` | — | Hapus folder dari daftar pantauan (file di disk tetap aman) |
| `POST` | `/api/v1/local/folders/{folder_id}/scan` | `{ auto_match?, prune_missing? }` | Scan rekursif video/audio lokal + auto-deteksi subtitle `.srt`/`.vtt` pendamping & opsional auto-match metadata |
| `GET` | `/api/v1/local/media` | `media_type?`, `q?` | Daftar & cari koleksi file media lokal |
| `POST` | `/api/v1/local/media/import` | `{ file_path, media_type?, auto_match? }` | Import 1 file video/audio lokal dari path disk |
| `POST` | `/api/v1/local/media/upload` | Query `filename`, `media_type?`, `auto_match?` + raw binary body | Upload file video/audio lokal (streaming O(1) RAM ke `uploads/`) lalu otomatis terindeks |
| `GET` / `PATCH` / `DELETE` | `/api/v1/local/media/{local_id}` | `UpdateLocalMediaInput` / `delete_file=false\|true` | Detail, edit manual metadata (judul, poster, sinopsis, artist, tahun, subtitle), & hapus entri (opsional hapus file fisik) |
| `POST` | `/api/v1/local/media/{local_id}/auto-match` | `{ query?, media_type? }` | Auto-search & isi metadata online (TMDB/TVMaze/IMDb/AniList/Deezer+LRCLIB) untuk file lokal |
| `GET` | `/api/v1/local/media/{local_id}/stream` | Header `Range: bytes=start-end` | Stream video/audio lokal dengan dukungan HTTP Range (`206 Partial Content`) untuk seek player HTML5/TV |

---

## 7. Modul `/api/v1/system` (Health, Dynamic URL, Ping, Settings)

| Method | Endpoint | Body / Query | Fungsi |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/system/health` | — | Health check engine |
| `GET` | `/api/v1/system/openapi.json` | — | Serve spesifikasi OpenAPI 3.1.0 JSON secara langsung |
| `GET` | `/api/v1/system/sources` | — | Daftar semua sumber scraping (anime, film, music) |
| `GET` | `/api/v1/system/sources/ping` | — | Ping paralel semua sumber (`reachable`, `http_status`, `latency_ms`, `redirected`) |
| `GET` | `/api/v1/system/sources/{source_id}/ping` | — | Ping 1 sumber tertentu |
| `PATCH` | `/api/v1/system/sources/{source_id}` | `{ base_url?, search_path_template?, is_enabled? }` | Edit URL, search template, atau status aktif sumber |
| `PATCH` | `/api/v1/system/sources/{source_id}/url` | `{ new_url }` | Edit URL sumber saja |
| `POST` | `/api/v1/system/sources/sync` | `{ config_url }` | Sinkronisasi atomik `remote_config.json` |
| `GET` | `/api/v1/system/settings/{key}` | — | Baca setting |
| `PUT` | `/api/v1/system/settings/{key}` | `{ value }` | Simpan/hapus setting |

---

## 8. Dev Tooling untuk Frontend

- **OpenAPI 3.1 Spec**: `docs/openapi.json` (atau langsung via `GET http://127.0.0.1:8787/api/v1/system/openapi.json`)
  - Generate tipe TypeScript otomatis untuk FE:
    ```bash
    npx openapi-typescript http://127.0.0.1:8787/api/v1/system/openapi.json -o src/types/api.d.ts
    ```
- **Postman / Bruno Collection v2.1**: Import `docs/core-rust.postman_collection.json` (6 folder, 96 request siap tes dengan variabel `{{baseUrl}}`).
