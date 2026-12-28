# nahiwatch

Aplikasi media lokal untuk anime, film, series, musik, dan file sendiri.

- [`core-rust/`](core-rust): engine Rust dan REST API lokal (`core-http`).
- [`core-desktop/`](core-desktop): aplikasi desktop, React di dalam Tauri v2.
- [`docs/URLS.md`](docs/URLS.md): semua URL yang dipakai, per langkah.
- [`TODO.md`](TODO.md): pekerjaan berikutnya.

## Menjalankan aplikasi desktop

Butuh Rust, Node.js, pnpm, dan [prasyarat Tauri](https://v2.tauri.app/start/prerequisites/).

```powershell
cd core-desktop
pnpm install
pnpm desktop
```

Engine ikut menyala di `127.0.0.1:8787`. Pengaturan lain ada di [core-desktop/README.md](core-desktop/README.md).
