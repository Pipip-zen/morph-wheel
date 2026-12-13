# Morph

Radial file converter untuk Windows. Tahan tombol mouse, radial wheel muncul di posisi kursor, arahkan ke format tujuan, lepas, file dari clipboard langsung dikonversi.

```
Hold mouse → aim → release → file ter-convert
```

## Fitur (MVP)

- Global trigger: tahan tombol tengah (default) di mana saja, tanpa fokuskan app
- Wheel kontekstual: slice mengikuti kategori file sumber (image, document, PDF, audio, video)
- Sumber file dari clipboard (copy file → gesture → hasil)
- Deteksi tipe via magic bytes; file tak dikenal menampilkan pesan, bukan wheel
- Konversi image pure-Rust (`image`), media via FFmpeg, dokumen/PDF via LibreOffice
- Output di folder yang sama dengan file sumber, nama `{stem}_converted.{ext}`, anti-overwrite `(n)`
- Feedback status di hub + toast error/sukses
- Config `config.ron` di samping executable
- 100% lokal saat runtime: tidak ada telemetry, tidak ada download otomatis

## Status

MVP berjalan. Lihat [TASK.md](TASK.md) untuk task board dan progres. Verifikasi live media/dokumen butuh FFmpeg/LibreOffice terpasang.

## Build

Butuh [Rust](https://rustup.rs) stable.

```bash
cargo build --release
```

Binary hasil: `target/release/morph.exe`. Ukuran ± 9 MB tanpa tool eksternal.

## Tool eksternal (manual)

Morph tidak mengunduh apa pun saat runtime. Pasang tool yang dibutuhkan, lalu taruh di `PATH` atau di folder `tools/` samping `Morph.exe`.

| Tool | Dipakai untuk | Contoh lokasi |
|---|---|---|
| `ffmpeg.exe` | audio/video (MP3, WAV, FLAC, AAC, OGG, MP4, WEBM, GIF) | `tools/ffmpeg.exe` |
| `soffice.exe` | dokumen & PDF (DOCX, ODT, RTF, TXT, PPTX, PDF) | `tools/LibreOffice/program/soffice.exe` |

Verifikasi unduhan manual dengan SHA-256 sebelum dipakai:

```powershell
Get-FileHash .\ffmpeg.zip -Algorithm SHA256
Get-FileHash .\LibreOffice.msi -Algorithm SHA256
```

Bandingkan hash dengan yang dipublikasikan di situs resmi masing-masing proyek. Jangan jalankan binary dari sumber yang tidak diverifikasi.

Bila tool tidak ditemukan, Morph menampilkan error yang menyebut tool dan lokasi yang dicari, bukan crash.

## Penggunaan

1. Jalankan `morph.exe` (background, tanpa tray icon).
2. Copy file yang mau dikonversi (Ctrl+C).
3. Tahan tombol tengah mouse sampai wheel muncul.
4. Arahkan kursor ke format tujuan, lepas tombol.
5. Hasil ada di folder file sumber, bernama `{stem}_converted.{ext}`.

`Esc` membatalkan gesture. `Ctrl+Alt+Q` keluar dari app.

## Config

File `config.ron` dibuat otomatis di samping executable saat pertama jalan. Contoh:

```ron
(
    trigger_hold_ms: 150,
    trigger_button: Middle,
    slices: (
        image: ["png", "jpg", "webp", "tiff", "bmp", "pdf"],
        document: ["pdf", "docx", "odt", "rtf", "txt"],
        pdf: ["txt", "png", "jpg"],
        presentation: ["pdf"],
        audio: ["mp3", "wav", "flac", "aac", "ogg"],
        video: ["mp4", "webm", "gif", "mp3"],
    ),
)
```

- `trigger_button`: `Middle`, `Left`, atau `Right`.
- Format sumber sendiri otomatis tidak ditawarkan (tidak ada PNG→PNG).
- `pdf` tidak menawarkan DOCX/ODT: LibreOffice mengimpor PDF sebagai Draw dan tidak bisa ekspor format Writer.
- Perubahan config dibaca saat startup (belum hot-reload).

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
  converter/       dispatcher, image, media, document, targets, output, tools
  feedback.rs      toast status
```

Spesifikasi lengkap ada di [PRD.md](PRD.md), aturan eksekusi di [AGENTS.md](AGENTS.md).

## License

Belum ditentukan.
