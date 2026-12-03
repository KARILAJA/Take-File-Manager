# Changelog

Semua perubahan penting pada **Take File Manager (TFM)** dicatat dalam berkas ini.

---

## [0.3.0] - 2026-12-02

### Ditambahkan
- **Integrasi Add-on Resmi Mozilla Firefox:**
  - Menghubungkan kartu **Mozilla Firefox** di menu Integrasi Browser langsung ke halaman resmi Mozilla Add-ons: https://addons.mozilla.org/en-US/firefox/addon/take-file-manager/ (menggantikan status *Soon on Store Addon*), dilengkapi deteksi otomatis ekstensi Firefox yang terpasang serta registrasi otomatis Native Messaging Host `com.turboget.host`.

### Diperbaiki
- **Perbaikan Gagal Download MP3 / Audio (`invalid utf-8 sequence`):**
  - Mengatur `PYTHONUTF8=1`, `PYTHONIOENCODING=utf-8`, dan `--encoding utf-8` saat menjalankan `yt-dlp`, serta mengganti pembaca stdout/stderr `.lines()` di `ytdlp.rs` dengan decoder raw-byte yang mendukung UTF-8 maupun Windows-1252 agar nama file beraksen/Unicode (seperti `Maître Gims`) tidak gagal di akhir unduhan.
  - Mempertahankan ekstensi & kategori **Musik** untuk opsi unduhan audio langsung (`.m4a`, `.webm`, `.mp3`, dll.).
- **Perbaikan Pemilihan Folder Riwayat 1-Klik:**
  - Memperbaiki dependency `useEffect` pada `AddUrlModal.tsx` agar memilih folder dari riwayat lokasi langsung memperbarui tujuan folder pada **klik pertama** tanpa tertimpa balik ke `pendingPrompt.save_dir`.
- **Single Instance & Fokus Jendela dari Start Menu / Tray:**
  - Menambahkan guard mutex Windows bernama `Local\TakeFileManager_SingleInstance_v1` di `lib.rs` agar membuka shortcut Start Menu saat aplikasi sudah berjalan di System Tray tidak lagi memunculkan proses atau ikon tray ganda.
  - Menambahkan endpoint Local API `POST /v1/window/show` (`routes.rs`, `server.rs`) dan `DownloadManager::wake_ui()` (`manager/mod.rs`) sehingga instance kedua membangunkan serta menampilkan jendela aplikasi yang sudah berjalan ke depan lalu keluar dengan bersih.
- **Perbaikan Deteksi Ekstensi Browser (`Core Offline`) pada Instalasi Baru:**
  - Membundel companion binary `turboget-host.exe` (`externalBin`) dan folder `extension/` (`resources`) langsung ke dalam installer NSIS & MSI melalui `tauri.conf.json` + `scripts/prepare-sidecar.mjs` + `src-tauri/build.rs`, sehingga ekstensi Firefox Store maupun Chrome/Edge/Opera langsung menemukan `turboget-host.exe` saat dipasang di komputer lain.
  - Memperbaiki hook installer NSIS (`windows-hooks.nsh`) agar tidak menimpa registry Native Messaging Host ke berkas `$INSTDIR\com.turboget.host.json` yang tidak ada, serta memperluas registrasi dan pencarian profil browser ke Chromium & Vivaldi di `native_host.rs`.

### Diubah
- Memperbarui versi aplikasi desktop, installer MSI & NSIS, CLI, Native Messaging Host, serta ekstensi browser (Chrome/Edge/Opera & Firefox) ke **`0.3.0`**.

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
