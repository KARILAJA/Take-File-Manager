# Changelog

Semua perubahan penting pada **Take File Manager (TFM)** dicatat dalam berkas ini.

---

## [0.2.0] - 2026-11-29

### Ditambahkan
- **Memori Folder Terakhir & Riwayat Lokasi Simpan:**
  - Aplikasi kini menyimpan lokasi folder download terakhir secara persisten di database SQLite (`last_save_dir` & `save_dir_history`, hingga 12 lokasi terbaru) untuk unduhan dari UI desktop, Video Grabber, Batch Grabber, maupun prompt ekstensi browser.
  - Menambahkan komponen pemilih folder dengan tombol **Riwayat Lokasi** (`SaveDirPicker`) di dialog **Tambah Unduhan** dan **Batch/Video Grabber** lengkap dengan tombol reset ke folder `Downloads` bawaan OS dan hapus entri riwayat.
- **Daftar File Hilang (`Missing`):**
  - Mendeteksi secara otomatis unduhan berstatus `completed` yang berkas fisiknya sudah dipindahkan atau dihapus dari folder simpan (`file_missing`).
  - Menambahkan kategori filter **File Hilang (`Missing`)** pada sidebar dan bar filter cepat, lencana status khusus, serta aksi **Unduh Ulang** (`redownload_download`) untuk mengunduh ulang langsung ke folder tujuan.
- **Auto-Dismiss Pemberitahuan Unduhan Selesai:**
  - Notifikasi toast **Unduhan Selesai** di sudut kanan bawah kini otomatis menghilang setelah 5 detik, dan otomatis terjeda sementara ketika kursor diarahkan ke kartu notifikasi.

### Diperbaiki
- **Perbaikan File `.zip` / Arsip Korup pada Unduhan Multi-Segmen:**
  - Mempertahankan nilai `ETag` asli beserta tanda kutip di `probe.rs` dan memformat header `If-Range` sesuai RFC 9110 (serta tidak mengirim weak ETag `W/"..."`), sehingga server CDN tidak lagi mengabaikan `Range` dan membalas `200 OK` dari byte 0.
  - Menambahkan `Accept-Encoding: identity` pada `probe`, `single`, dan `worker` agar offset byte selalu cocok dengan ukuran file mentah.
  - Memastikan worker (`worker.rs`) menolak respons `200 OK` atau ketidaksesuaian `Content-Range` pada request segmen, menghapus file `.part` pra-alokasi, lalu fallback bersih ke `SingleStreamDownloader` tanpa menimpa offset segmen dengan byte awal file; sekaligus menambahkan retry per segmen, validasi ukuran akhir, dan pembersihan `.part` usang saat metadata remote berubah.
- **Perbaikan Error YouTube Video Grabber (`[WinError 448]`):**
  - Menambahkan sanitasi `PATH`, `TEMP`/`TMP`, working directory, dan jalur biner (`yt-dlp`, `ffmpeg`, `deno`, `node`) di `ytdlp.rs` untuk me-resolve directory junction/reparse point ke folder asli atau melewatinya jika diblokir kebijakan mount point Windows.

### Diubah
- Memperbarui versi aplikasi desktop, installer MSI & NSIS, CLI (`turboget`), Native Messaging Host (`turboget-host`), serta ekstensi browser (Chrome/Edge/Opera & Firefox) ke **`0.2.0`**.

---

## [0.1.0] - 2026-11-25

### Rilis Awal
- Mesin download multi-segmen HTTP/1.1 & HTTP/2 hingga 32 segmen dengan resume checkpoint SQLite, pembatas kecepatan, FTP/FTPS, dan BitTorrent (`magnet:` & `.torrent`).
- Video & Streaming Grabber ala IDM (overlay browser, popup ekstensi, dukungan HLS `.m3u8`, DASH `.mpd`, `yt-dlp`, dan merge `ffmpeg`).
- Batch & Pola URL (`[001-100]`), Site Grabber, Penjadwal Antrean & aksi daya OS, Inspektor Checksum SHA-256/SHA-512, CLI (`turboget`), MCP Server, AutoStart `--minimized`, serta Integrasi Browser 1-klik.
