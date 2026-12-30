# nahiwatch

Aplikasi media lokal untuk anime, film, series, musik, dan file sendiri.

- [`core-rust/`](core-rust): engine Rust dan REST API lokal (`core-http`).
- [`core-desktop/`](core-desktop): aplikasi desktop, React di dalam Tauri v2.
- [`docs/URLS.md`](docs/URLS.md): semua URL yang dipakai, per langkah.
- [`TODO.md`](TODO.md): pekerjaan berikutnya.

## Fitur Utama

- **Tampilan KinoPoisk Dark Cinema & Mode Terang**: desain gelap tenang (`#141414`) dengan font lokal `Inter`, topbar transparan melayang, kontainer terpusat `1200px`, tombol pill putih, serta toggle mode gelap/terang.
- **Beranda, Detail, Pemutar & Perpustakaan**: banner hero tajam berdimensi terkunci (dengan upgrade HD TMDB/IMDb/MAL/WordPress otomatis tanpa blur), grid episode visual 5 kolom (16:9), panggung pemutar video terpusat, dan perpustakaan dengan segmented tabs (`Favorit & Status`, `Koleksi`, `Riwayat`, `Unduhan`).
- **Multi-Sumber & Filter Lengkap**: mendukung sumber scraping aktif (`IDLIX`, `Layarkaca21`, `Otakudesu`, `Kusonime`, `YouTube Music`, `SoundCloud`), filter sumber, penyaringan judul cepat, dan pengurutan di halaman **Film & Series**, **Anime**, **Musik**, **Pencarian**, dan **Perpustakaan**.
- **Filter Server Bermasalah**: deteksi dan sembunyikan otomatis server embed/mirror yang tidak bisa diakses di halaman Tonton & Pengaturan, plus fallback player browser resmi IDLIX dengan pencarian alternatif Layarkaca21 di dalam aplikasi.

## Menjalankan aplikasi desktop

Butuh Rust, Node.js, pnpm, dan [prasyarat Tauri](https://v2.tauri.app/start/prerequisites/).

```powershell
cd core-desktop
pnpm install
pnpm desktop
```

Engine ikut menyala di `127.0.0.1:8787`. Pengaturan lain ada di [core-desktop/README.md](core-desktop/README.md).
