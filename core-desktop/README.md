# core-desktop

Aplikasi desktop untuk engine [`core-rust`](../core-rust). UI React berjalan di jendela Tauri, dan engine (`core-http`) berjalan di dalam proses yang sama pada `127.0.0.1:8787`.

## Menjalankan

Folder ini harus bersebelahan dengan `core-rust`, karena `src-tauri/Cargo.toml` memakainya lewat path.

```powershell
pnpm install
pnpm desktop         # jendela aplikasi, engine ikut menyala
pnpm desktop:build   # installer
```

UI saja di browser, dengan engine yang dijalankan terpisah dari `core-rust`:

```powershell
pnpm dev             # http://127.0.0.1:5180
```

Memilih folder lewat dialog hanya tersedia di jendela Tauri.

| Variabel | Dibaca saat | Bawaan |
| --- | --- | --- |
| `CORE_DATA_DIR` | aplikasi dibuka | `core_data` di folder data lokal aplikasi. Unduhan tersimpan di sini. |
| `VITE_API_BASE` | build atau dev UI | `http://127.0.0.1:8787/api/v1` |

Bila port 8787 sudah dipakai, aplikasi menganggap itu engine yang berjalan terpisah dan memakainya.

## Susunan

- `src/lib/types.ts`: tipe respons, ditulis dari `core-rust/src/models.rs`. `docs/openapi.json` tidak memuat skema respons, jadi perubahan model perlu disalin ke sini.
- `src/lib/api.ts`: semua panggilan ke engine.
- `src/player/`: pemutar musik, panel lirik dan antrean, pemutar video.
- `src/pages/`: satu file per halaman.
- `src/styles/tokens.css`: warna, huruf, dan jarak.
- `src-tauri/`: jendela dan engine.

## Batas dari engine

- `playback/resolve` memberi URI `file://` yang tidak bisa dibuka halaman web. Unduhan yang diputar didaftarkan ke media lokal, jadi ikut muncul di File lokal.
- Tidak ada endpoint yang menyajikan isi file subtitle. Buka `.srt` atau `.vtt` dari tombol di pemutar.
- `PUT /local/watch-history` menambah `play_count` setiap kali posisi disimpan, jadi angkanya untuk video lebih besar dari jumlah tontonan.
- Server embed tidak melaporkan posisi, sehingga tontonan dari sana tidak bisa dilanjutkan tepat di menitnya.
- Audio YouTube Music dicarikan padanannya di SoundCloud dan bisa meleset. Tombol "Versi YouTube" memutar aslinya.
