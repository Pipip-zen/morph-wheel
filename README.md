# Morph

Radial file converter untuk Windows. Tahan tombol tengah mouse, radial wheel muncul di posisi kursor, arahkan ke format tujuan, lepas, file dari clipboard langsung dikonversi.

```
Hold middle-click → aim → release → file ter-convert
```

## Fitur (MVP)

- Global trigger: hold middle-click di mana saja, tanpa fokuskan app
- Radial wheel 8 slice: PNG, JPG, WEBP, PDF, MP3, MP4, GIF, WEBM
- Sumber file dari clipboard (copy file → gesture → hasil)
- Deteksi tipe file via magic bytes, slice tidak valid otomatis disabled
- Konversi image (ImageMagick/libvips) dan audio/video (FFmpeg), async
- Toast feedback + tombol buka folder output
- Config file untuk folder output dan daftar slice
- 100% lokal, tanpa telemetry, tanpa network

## Status

Sedang dibangun. Lihat [TASK.md](TASK.md) untuk task board dan progres.

## Build

Butuh [Rust](https://rustup.rs) (stable) dan [FFmpeg](https://ffmpeg.org) di PATH untuk konversi media.

```bash
cargo build --release
```

Binary hasil: `target/release/morph.exe`.

## Penggunaan

1. Jalankan `morph.exe` (berjalan di background, tray icon).
2. Copy file yang mau dikonversi (Ctrl+C).
3. Tahan tombol tengah mouse, wheel muncul.
4. Arahkan kursor ke format tujuan, lepas tombol.
5. Hasil ada di folder output (default `~/Downloads/converted`), bisa dibuka dari toast.

Esc atau klik di luar wheel membatalkan gesture.

## Struktur Project

```
src/
  main.rs          bootstrap, lifecycle
  config.rs        load/save config (RON)
  input_hook.rs    global mouse hook (listen-only)
  overlay.rs       window transparan non-activating
  wheel/           render + hit detection radial wheel
  clipboard.rs     baca + validasi path file dari clipboard
  detect.rs        magic bytes → kategori file
  converter/       dispatcher, image engine, media engine
  feedback.rs      toast + progress
```

Spesifikasi lengkap ada di [PRD.md](PRD.md), aturan eksekusi di [AGENTS.md](AGENTS.md).

## License

Belum ditentukan.
