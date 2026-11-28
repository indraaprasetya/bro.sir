# Aegis Browser — Browser Chromium Aman, Ringan & Cepat (Rust + WebView2 Native)

Browser desktop berbasis **Rust** dan engine sistem **Chromium (Microsoft Edge WebView2)** tanpa duplikasi bundel Electron ratusan megabyte.

## Keunggulan Utama

1. **Sangat Ringan & Cepat**
   - Binary native Rust berukuran beberapa megabyte (`opt-level = "z"`, Thin LTO, symbol stripping).
   - Memakai bersama engine Chromium OS (`WebView2`) dengan flag akselerasi `ParallelDownloading`, `BackForwardCache`, `SmoothScrolling`, serta mematikan telemetri latar belakang (`--disable-background-networking`, `--no-pings`).
   - **Hibernasi Tab (`TrySuspend` + `MemoryUsageLevel::Low`)**: membekukan tab latar belakang untuk memangkas pemakaian RAM.

2. **Keamanan & Privasi Berlapis (`src/shield.rs`)**
   - **Pemblokir Iklan, Pelacak & Malware Level Jaringan (`WebResourceRequested`)**: memutus request ke 100+ domain jaringan iklan, analitik lintas situs, fingerprinter, dan cryptominer langsung di stack jaringan sebelum diunduh.
   - **HTTPS-Only Otomatis**: mengalihkan navigasi `http://` ke `https://` secara otomatis (mengecualikan `localhost` & IP privat LAN).
   - **Pembersih Parameter Pelacak URL**: menghapus `utm_*`, `fbclid`, `gclid`, `msclkid`, `mc_eid`, dan parameter pelacak lainnya saat bernavigasi.
   - **Anti-Fingerprinting & Global Privacy Control**: menyamarkan pembacaan sidik jari Canvas/Hardware dan mengaktifkan sinyal `GPC` & `DNT`.
   - **Zero-Trust Permission Firewall**: memblokir permintaan izin diam-diam (Kamera, Mikrofon, Lokasi, Sensor, MIDI, FileSystem, Notifikasi).
   - **Tab Privat Terisolasi (`InPrivate`)**: penyimpanan cookie/cache diisolasi penuh di memori dan hilang saat ditutup.

3. **Dukungan Penuh Plugin / Ekstensi Chromium (`src/crx.rs` & `src/extensions_com.rs`)**
   - **Langsung dari Chrome Web Store**: tempel URL Chrome Web Store atau 32-karakter Extension ID, klik preset 1-klik (uBlock Origin Lite, Dark Reader, Bitwarden, Privacy Badger, Vimium, SponsorBlock), atau klik tombol melayang **"+ Pasang Ekstensi ke Aegis Browser"** saat menjelajahi situs `chromewebstore.google.com`.
   - **Paket `.crx` (v2/v3) & `.zip` Lokal**: dekoder header `Cr24` dan ekstraktor ZIP aman dengan proteksi anti-Zip-Slip & verifikasi CRC32.
   - **Folder Unpacked (`manifest.json`)**: muat folder ekstensi Manifest V2/V3 layaknya Developer Mode di `chrome://extensions`.
   - **Ikon Toolbar, Popup, Enable/Disable, dan Uninstall Tanpa Restart**: didukung langsung oleh `ICoreWebView2Profile7`.

## Cara Menjalankan & Membangun

```powershell
cd D:\ai-workspaces\projects\secure-chromium-browser

# Jalankan unit test + verifikasi integrasi engine Chromium & MV3 extension
cargo test
.\target\release\aegis-browser.exe --self-test

# Jalankan browser
.\target\release\aegis-browser.exe
```

Binary hasil build rilis tersedia di `D:\ai-workspaces\projects\secure-chromium-browser\target\release\aegis-browser.exe`.
