# Daftar URL yang dipakai nahiwatch

Disusun dari kode per 28 Desember 2026, mengikuti alur pemakaian aplikasi. `{…}` adalah bagian yang berubah-ubah.

Alurnya selalu sama: **UI → engine lokal → situs atau API luar**. UI tidak mengambil data langsung dari situs sumber. UI hanya memuat gambar, stream, dan iframe dari alamat yang diberikan engine.

Endpoint engine di bawah ditulis tanpa awalan `http://127.0.0.1:8787/api/v1`. Daftar lengkap endpoint dan parameternya ada di [REST_API_PLANNING.md](../core-rust/docs/REST_API_PLANNING.md).

## Domain sumber

Nilai bawaan ada di `core-rust/src/config/defaults.rs`.

| ID | Alamat bawaan | Isi | Aktif |
| --- | --- | --- | --- |
| `src_anime_01` | `https://otakudesu.host` | Anime per episode | Ya |
| `src_anime_02` | `https://kusonime.com` | Anime batch dan BD | Ya |
| `src_film_01` | `https://z4.idlixku.com` | Film dan series (IDLIX JSON API + fallback SSR) | Ya |
| `src_film_02` | `https://tv2.layarkaca21.dad` | Film dan series (Layarkaca21) | Ya |
| `src_music_01` | `https://music.youtube.com` | Musik | Ya |
| `src_music_02` | `https://soundcloud.com` | Musik | Ya |

Domain bisa diganti dari Pengaturan, bagian Sumber. Engine juga mendeteksi pengalihan domain, jadi alamat yang aktif bisa berbeda dari tabel ini. Jangan menulis domain langsung di UI.

## 1. Aplikasi dibuka

- UI saat dev: `http://127.0.0.1:5180`
- Engine: `http://127.0.0.1:8787/api/v1` (UI bisa diarahkan ke alamat lain lewat `VITE_API_BASE`)
- Cek engine: `/system/health`

## 2. Beranda dan katalog

| Bagian | Endpoint engine | Halaman yang dibuka engine |
| --- | --- | --- |
| Beranda | `/home` | Gabungan halaman utama anime dan film |
| Anime terbaru | `/anime/home` | `https://otakudesu.host`, `https://kusonime.com` |
| Jadwal rilis | `/anime/schedule` | `https://otakudesu.host/jadwal-rilis/` |
| Sedang tayang | `/anime/ongoing` | `https://otakudesu.host/ongoing-anime/` |
| Tamat | `/anime/complete` | `https://otakudesu.host/complete-anime/` |
| Batch, semua | `/anime/batch` | `https://kusonime.com/` |
| Batch, BD | `/anime/batch?type=bd` | `https://kusonime.com/anime-list-bd/` |
| Batch, movie | `/anime/batch?type=movie` | `https://kusonime.com/anime-movie-list/` |
| Batch, OVA, ONA, special | `/anime/batch?type={jenis}` | `https://kusonime.com/seasons/{jenis}/` |
| Daftar musim | `/anime/seasons` | `https://kusonime.com/seasons-list/` |
| Satu musim | `/anime/seasons/{slug}` | `https://kusonime.com/seasons/{slug}/` |
| Daftar genre anime | `/anime/genres` | `https://otakudesu.host/genre-list/`, `https://kusonime.com/genres/` |
| Satu genre anime | `/anime/genre/{slug}` | `https://otakudesu.host/genres/{slug}/` atau `https://kusonime.com/genres/{slug}/` |
| Film (terbaru) | `/film/home?source_id={id}` | `https://z4.idlixku.com/api/homepage`, `https://tv2.layarkaca21.dad/` |
| Film (katalog) | `/film/movies?source_id={id}&page={n}` | `https://z4.idlixku.com/api/movies?page={n}`, `https://tv2.layarkaca21.dad/page/{n}/` |
| Series (katalog) | `/film/series?source_id={id}&page={n}` | `https://z4.idlixku.com/api/series?page={n}`, `https://tv2.layarkaca21.dad/page/{n}/?s=&post_type=tv` |
| Daftar genre film | `/film/genres` | `https://z4.idlixku.com/api/genres`, `https://tv2.layarkaca21.dad/` |
| Satu genre film | `/film/genre/{slug}?source_id={id}&page={n}` | `https://z4.idlixku.com/api/{movies\|series}?genre={slug}&page={n}`, `https://tv2.layarkaca21.dad/genre/{slug}/` |

Halaman kedua dan seterusnya umumnya memakai akhiran `/page/{n}/`.

## 3. Pencarian

Endpoint: `/search?q={kata}&category={kat}&source_id={id}`

- `https://otakudesu.host/?s={kata}&post_type=anime`
- `https://kusonime.com/?s={kata}&post_type=post`
- `https://z4.idlixku.com/api/search?q={kata}`
- `https://tv2.layarkaca21.dad/?s={kata}`

Pencarian musik memakai `/music/search`, lihat bagian 6.

## 4. Halaman judul

Endpoint: `/anime/detail`, `/film/detail`. Engine membuka halaman judul di situs sumber, lalu melengkapinya dari:

| Jenis | Alamat |
| --- | --- |
| Anime | `https://api.jikan.moe/v4/anime`, `https://api.jikan.moe/v4/anime/{id}/characters` |
| Anime, cadangan | `https://graphql.anilist.co` |
| Series | `https://api.tvmaze.com/singlesearch/shows` |
| Film, dan cadangan series | `https://v3.sg.media-imdb.com/suggestion/x/{judul}.json` |
| Film dan series, bila `tmdb_api_key` diisi | `https://api.themoviedb.org/3/search/{movie\|tv}`, `https://api.themoviedb.org/3/{movie\|tv}/{id}` |
| Gambar TMDB | `https://image.tmdb.org/t/p/{w500\|w1280\|w185}/…` |
| Trailer, dibuka dari UI | `https://www.youtube.com/watch?v={id}` |

## 5. Menonton

1. `/local/playback/resolve` mengecek apakah sudah ada unduhan.
2. `/anime/streams` atau `/film/streams` membaca halaman episode atau film di situs sumber.
3. Khusus anime, `https://link.desustream.com/?id=…` dibuka menjadi `https://pixeldrain.com/u/{id}`, lalu diubah menjadi `https://pixeldrain.com/api/file/{id}`. Itu video langsungnya, dan masuk ke `direct_streams`.
4. Ganti server:
   - Anime: `/anime/streams/resolve-mirror` memanggil `https://otakudesu.host/wp-admin/admin-ajax.php`.
   - Film: `/film/streams/resolve-mirror` membuka halaman film dengan `?player={n}`.
5. `/local/watch-history` menyimpan posisi.

Alamat server embed diambil dari halaman sumber, jadi tidak tetap.

## 6. Musik

| Bagian | Endpoint engine | Alamat luar |
| --- | --- | --- |
| Beranda | `/music/home` | `https://music.youtube.com/youtubei/v1/browse`, `https://api-v2.soundcloud.com/search/tracks` |
| Pencarian | `/music/search` | `https://music.youtube.com/youtubei/v1/search`, `https://api-v2.soundcloud.com/search/tracks` |
| `client_id` SoundCloud | otomatis | `https://soundcloud.com/`, `https://a-v2.sndcdn.com/assets/{nama}.js` |
| Putar | `/music/stream` | Stream dari SoundCloud. Untuk YouTube Music, ada juga `https://www.youtube.com/embed/{id}` |
| Lirik | `/music/lyrics` | `https://lrclib.net/api/get`, `https://lrclib.net/api/search` |
| Artis | `/music/artist` | `https://api.deezer.com/search/artist`, `/artist/{id}/top`, `/artist/{id}/albums` |
| Biografi artis | `/music/artist` | `https://en.wikipedia.org/api/rest_v1/page/summary/{nama}` |

Lirik yang sudah pernah diambil dibaca dari cache lokal.

## 7. Data lokal dan pengaturan

| Bagian | Endpoint engine |
| --- | --- |
| Favorit dan status | `/local/library` |
| Koleksi | `/local/collections` |
| Riwayat | `/local/watch-history`, `/local/search-history` |
| Antrean | `/local/queue` |
| File lokal | `/local/folders`, `/local/media`, `/local/media/{id}/stream` |
| Unduhan | `/local/downloads` |
| Profil | `/local/profiles` |
| Penyimpanan dan cadangan | `/local/storage`, `/local/backup/export`, `/local/backup/import` |
| Sumber | `/system/sources`, `/system/sources/ping`, `/system/sources/sync` |
| Kunci TMDB | `/system/settings/tmdb_api_key` |

Sebagian tetap menghubungi alamat luar: unduhan membuka alamat stream, pencocokan metadata file lokal memakai layanan metadata, pengecekan sumber membuka semua domain, dan sinkronisasi membuka URL `remote_config.json` yang diisi pengguna.

## Saat menambah atau mengganti URL

- Domain sumber: ubah `core-rust/src/config/defaults.rs`.
- Metadata: `core-rust/src/metadata/`. Musik dan lirik: `core-rust/src/music/`.
- Path halaman katalog: `core-rust/src/home/mod.rs`.
- Perbarui file ini juga.
