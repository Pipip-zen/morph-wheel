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
- Konversi image pure-Rust (`image`), media via FFmpeg, dokumen via Microsoft Word, presentasi via Microsoft PowerPoint (COM)
- Output di folder yang sama dengan file sumber, nama `{stem}_converted.{ext}`, anti-overwrite `(n)`
- Feedback status di hub + toast error/sukses
- Config `config.ron` di samping executable
- 100% lokal saat runtime: tidak ada telemetry, tidak ada download otomatis

## Status

MVP berjalan. Lihat [TASK.md](TASK.md) untuk task board dan progres. Konversi media butuh FFmpeg; konversi dokumen/presentasi butuh Microsoft Office (Word/PowerPoint) terpasang.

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
| Microsoft Word (Office) | dokumen (DOCX/ODT/RTF/TXT → PDF/DOCX/ODT/RTF/TXT) | install Office; dideteksi via registry/PATH |
| Microsoft PowerPoint (Office) | presentasi (PPT/PPTX → PDF) | install Office; dideteksi via registry/PATH |

Office tidak bisa dibundel — pasang Microsoft Office di mesin. PDF → TXT tidak butuh tool apa pun (pure Rust).

Verifikasi unduhan manual FFmpeg dengan SHA-256 sebelum dipakai:

```powershell
Get-FileHash .\ffmpeg.zip -Algorithm SHA256
```

Bandingkan hash dengan yang dipublikasikan di situs resmi. Jangan jalankan binary dari sumber yang tidak diverifikasi.

Bila tool tidak ditemukan, Morph menyembunyikan slice yang membutuhkannya dan menampilkan pesan di hub (mis. "Butuh Microsoft Word untuk konversi ini"), bukan crash.

## Penggunaan

1. Jalankan `morph.exe` (background, tanpa tray icon).
2. Copy file yang mau dikonversi (Ctrl+C).
3. Tahan tombol tengah mouse sampai wheel muncul.
4. Arahkan kursor ke format tujuan, lepas tombol.
5. Hasil ada di folder file sumber, bernama `{stem}_converted.{ext}`.

`Esc` membatalkan gesture. `Ctrl+Alt+O` membuka folder hasil terakhir. `Ctrl+Alt+Q` keluar dari app.

## Config

File `config.ron` dibuat otomatis di samping executable saat pertama jalan. Contoh:

```ron
(
    trigger_hold_ms: 150,
    trigger_button: Middle,
    slices: (
        image: ["png", "jpg", "webp", "tiff", "bmp"],
        document: ["pdf", "docx", "odt", "rtf", "txt"],
        pdf: ["txt"],
        presentation: [],
        audio: ["mp3", "wav", "flac", "aac", "ogg"],
        video: ["mp4", "webm", "gif", "mp3"],
    ),
)
```

- `trigger_button`: `Middle`, `Left`, atau `Right`.
- Format sumber sendiri otomatis tidak ditawarkan (tidak ada PNG→PNG).
- `pdf` hanya menawarkan TXT: Word tidak bisa membuka PDF, jadi teks diekstrak pure Rust. Mode Office tidak melakukan `image→PDF` maupun `pdf→PNG/JPG`.
- Presentasi (PPTX/PPT) hanya menawarkan PDF lewat Microsoft PowerPoint; slice disembunyikan bila PowerPoint tidak terpasang.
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
  converter/       dispatcher, image, media, word, powerpoint, document, targets, output, tools, exec
  feedback.rs      toast status
```

Spesifikasi lengkap ada di [PRD.md](PRD.md), aturan eksekusi di [AGENTS.md](AGENTS.md).

## License

Belum ditentukan.
