# TODO untuk CIARAN

Halo Ciaran. Ini daftar pekerjaan berikutnya untuk nahiwatch.

Baca dulu [README.md](README.md) untuk cara menjalankan, [core-rust/README.md](core-rust/README.md) untuk kontrak API, dan [docs/URLS.md](docs/URLS.md) untuk semua URL yang dipakai.

Poin bertanda **(usulan)** boleh diganti atau dilewati. Yang lain adalah permintaan utama.

## 1. Rombak UI

- [ ] Rancang ulang tampilan `core-desktop`. Tampilan sekarang boleh diganti seluruhnya.
- [ ] Tetapkan warna, huruf, dan jarak di `src/styles/tokens.css`, supaya bisa disamakan dengan aplikasi TV.
- [ ] Pastikan semua halaman ikut berubah: Beranda, Anime, Film & Series, Musik, File lokal, Perpustakaan, Pencarian, Pengaturan, halaman judul, dan halaman menonton.
- [ ] Sediakan keadaan memuat, kosong, dan gagal di setiap halaman.

**Selesai bila:** semua halaman memakai desain baru dan tetap rapi pada lebar 1080 px ke atas.

## 2. Tambah logo

- [ ] Buat logo nahiwatch dalam bentuk SVG: versi ikon dan versi ikon dengan nama.
- [ ] Ganti `core-desktop/public/icon.svg`, lalu buat ulang ikon aplikasi dengan `pnpm tauri icon public/icon.svg`.
- [ ] Ganti nama "Core" yang masih tampil di sidebar, judul jendela, dan `tauri.conf.json` menjadi nahiwatch.
- [ ] Siapkan banner 320x180 px untuk layar utama Android TV.

**Perhatian:** mengubah `identifier` di `tauri.conf.json` memindahkan folder data. Putuskan sebelum ada pengguna.

## 3. Buat video player sendiri

Saat ini `core-desktop/src/player/VideoPlayer.tsx` memakai `<video>` dan `hls.js` dengan kontrol sederhana. Server embed masih tampil lewat iframe.

- [ ] Buat player nahiwatch dengan kontrol sendiri: putar, geser posisi, volume, kecepatan, kualitas, layar penuh, dan picture-in-picture.
- [ ] Dukung MP4 langsung, HLS, dan file lokal.
- [ ] Dukung subtitle `.srt` dan `.vtt`, dengan pengaturan ukuran dan pergeseran waktu.
- [ ] Lanjutkan dari posisi terakhir dan tawarkan episode berikutnya.
- [ ] Lengkapi pintasan keyboard.
- [ ] **(usulan)** Lewati pembuka, dan pratinjau gambar saat menggeser posisi.

**Perhatian:** video dari server embed (iframe) tidak bisa dikendalikan player sendiri. Utamakan `direct_streams`, dan sisakan iframe sebagai cadangan.

**Selesai bila:** anime dari `direct_streams`, unduhan, dan file lokal semuanya diputar lewat player yang sama.

## 4. Aplikasi Smart TV dengan Kotlin

- [ ] Buat proyek baru di folder `nahiwatch-tv/`: Kotlin untuk Android TV, misalnya dengan Compose for TV dan Media3 ExoPlayer.
- [ ] Hubungkan ke engine lewat UniFFI. `core-rust` sudah mengekspor `CoreEngine`, tetapi binding Kotlin dan build Android belum pernah dibuat.
- [ ] Kompilasi `core-rust` untuk ABI Android yang dibutuhkan, minimal `arm64-v8a` dan `armeabi-v7a`.
- [ ] Buat semua layar bisa dipakai dengan remote (D-pad): fokus terlihat jelas dan tombol Kembali bekerja.
- [ ] Mulai dari Beranda, detail judul, player, dan lanjut menonton. Musik dan File lokal menyusul.
- [ ] Pasang banner dan `LEANBACK_LAUNCHER` supaya aplikasi muncul di layar utama TV.

**Selesai bila:** aplikasi terpasang di Android TV atau emulatornya, dan satu episode bisa dicari lalu diputar hanya dengan remote.

## 5. Tambah fitur lain

Semua ini usulan. Pilih yang paling berguna dan tambahkan ide sendiri.

- [ ] **(usulan)** Notifikasi episode baru untuk judul yang diikuti.
- [ ] **(usulan)** Rekomendasi berdasarkan riwayat.
- [ ] **(usulan)** Statistik tontonan dan musik.
- [ ] **(usulan)** Unduh banyak episode sekaligus.
- [ ] **(usulan)** Pindah data antara desktop dan TV, memakai backup JSON yang sudah ada.

## 6. Backend

Backend (`core-rust`) boleh diubah kalau diperlukan untuk menambah fitur. Kekurangan yang sudah diketahui:

- [ ] Sajikan isi file subtitle lewat HTTP. Tanpa ini, subtitle yang terdeteksi otomatis tidak bisa tampil di player.
- [ ] Sediakan stream HTTP untuk hasil unduhan. `playback/resolve` sekarang memberi `file://`, yang tidak bisa dibuka UI web.
- [ ] Jangan tambah `play_count` setiap kali posisi disimpan di `PUT /local/watch-history`.
- [ ] Simpan judul dan poster pada data unduhan. Sekarang disimpan di `localStorage` UI.
- [ ] Izinkan rating dihapus.
- [ ] Lengkapi `docs/openapi.json` dengan skema respons, supaya tipe TypeScript bisa dibuat otomatis.

Aturan saat mengubah backend:

- Jangan tambahkan web framework ke `core-rust/Cargo.toml`. Route HTTP tempatnya di `core-http`, supaya engine tetap ringan untuk Android.
- Nama field mengikuti `core-rust/src/models.rs`. Bila model berubah, perbarui juga `core-desktop/src/lib/types.ts` dan dokumen API.
- UI tidak boleh mengambil data langsung dari situs sumber. Semuanya lewat engine.
- Jalankan `cargo test` di `core-rust` dan di `core-rust/core-http` sebelum push.

## Urutan yang disarankan

1. Logo dan arah desain, karena dipakai di desktop dan TV.
2. Perbaikan backend untuk subtitle dan stream unduhan, karena dibutuhkan player.
3. Video player.
4. Rombak UI desktop.
5. Aplikasi TV.
6. Fitur tambahan.
