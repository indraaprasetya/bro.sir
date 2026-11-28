pub const CHROME_BAR_HEIGHT: f64 = 86.0;

pub fn chrome_shell_html() -> &'static str {
    r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>Aegis Browser Shell</title>
<style>
  :root {
    --bg-0: #090d16;
    --bg-1: #111827;
    --bg-2: #1e293b;
    --bg-3: #334155;
    --border: rgba(148, 163, 184, 0.18);
    --text-0: #f8fafc;
    --text-1: #cbd5e1;
    --text-2: #94a3b8;
    --emerald: #10b981;
    --emerald-dim: rgba(16, 185, 129, 0.16);
    --violet: #8b5cf6;
    --violet-dim: rgba(139, 92, 246, 0.2);
    --amber: #f59e0b;
    --danger: #ef4444;
  }
  * { box-sizing: border-box; margin: 0; padding: 0; user-select: none; }
  html, body {
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--bg-0);
    color: var(--text-0);
    font: 12.5px/1.35 'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif;
  }

  /* Top Tab Strip (40px) */
  .tabbar {
    display: flex;
    align-items: center;
    height: 40px;
    padding: 4px 8px 0 8px;
    gap: 5px;
    background: #070a12;
    border-bottom: 1px solid var(--border);
  }
  .brand-pill {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    border-radius: 8px;
    background: linear-gradient(135deg, rgba(16,185,129,0.18), rgba(6,95,70,0.22));
    border: 1px solid rgba(16,185,129,0.32);
    color: #6ee7b7;
    font-weight: 700;
    font-size: 11.5px;
    letter-spacing: 0.3px;
    flex-shrink: 0;
  }
  .tabs-scroll {
    display: flex;
    align-items: center;
    gap: 4px;
    flex: 1;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .tabs-scroll::-webkit-scrollbar { display: none; }
  .tab {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 120px;
    max-width: 215px;
    height: 31px;
    padding: 0 9px;
    border-radius: 8px 8px 4px 4px;
    background: rgba(30, 41, 59, 0.5);
    border: 1px solid transparent;
    color: var(--text-2);
    cursor: pointer;
    transition: background 0.12s, color 0.12s, border-color 0.12s;
  }
  .tab:hover { background: rgba(51, 65, 85, 0.65); color: var(--text-0); }
  .tab.active {
    background: var(--bg-1);
    border-color: var(--border);
    color: var(--text-0);
  }
  .tab.private.active {
    background: #1a1230;
    border-color: rgba(139, 92, 246, 0.45);
  }
  .tab-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--emerald);
    flex-shrink: 0;
  }
  .tab.private .tab-dot { background: var(--violet); }
  .tab.hibernated .tab-dot { background: var(--amber); opacity: 0.7; }
  .tab.loading .tab-dot {
    background: #38bdf8;
    animation: pulse 0.9s infinite alternate;
  }
  @keyframes pulse { from { opacity: 0.35; transform: scale(0.85); } to { opacity: 1; transform: scale(1.15); } }
  .tab-title {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
  }
  .tab-close {
    width: 18px;
    height: 18px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: var(--text-2);
    font-size: 13px;
    line-height: 1;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .tab-close:hover { background: rgba(239, 68, 68, 0.22); color: #fca5a5; }

  .icon-btn {
    height: 29px;
    min-width: 29px;
    padding: 0 8px;
    border-radius: 7px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-1);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    transition: background 0.12s, border-color 0.12s;
  }
  .icon-btn:hover { background: var(--bg-2); border-color: var(--border); color: #fff; }
  .icon-btn.private-btn { color: #c4b5fd; }
  .icon-btn.private-btn:hover { background: var(--violet-dim); border-color: rgba(139,92,246,0.4); }

  /* Navigation & Extension Toolbar (46px) */
  .navbar {
    display: flex;
    align-items: center;
    height: 46px;
    padding: 0 10px;
    gap: 6px;
    background: var(--bg-1);
    border-bottom: 1px solid var(--border);
  }
  .omnibox-wrap {
    flex: 1;
    display: flex;
    align-items: center;
    height: 32px;
    padding: 0 10px;
    gap: 8px;
    border-radius: 9px;
    background: #090e1a;
    border: 1px solid rgba(148, 163, 184, 0.24);
    transition: border-color 0.15s, box-shadow 0.15s;
  }
  .omnibox-wrap:focus-within {
    border-color: var(--emerald);
    box-shadow: 0 0 0 2px rgba(16, 185, 129, 0.18);
  }
  .lock-indicator {
    font-size: 11px;
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 5px;
    background: var(--emerald-dim);
    color: #6ee7b7;
    flex-shrink: 0;
  }
  .lock-indicator.insecure {
    background: rgba(245, 158, 11, 0.18);
    color: #fcd34d;
  }
  #omnibox {
    flex: 1;
    height: 100%;
    border: none;
    outline: none;
    background: transparent;
    color: var(--text-0);
    font: 13px 'Segoe UI', system-ui, sans-serif;
    user-select: text;
  }

  .ext-strip {
    display: flex;
    align-items: center;
    gap: 4px;
    padding-left: 4px;
    border-left: 1px solid var(--border);
  }
  .ext-icon-btn {
    width: 29px;
    height: 29px;
    border-radius: 7px;
    border: 1px solid var(--border);
    background: rgba(30, 41, 59, 0.75);
    color: #e2e8f0;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    font-size: 11.5px;
    position: relative;
  }
  .ext-icon-btn:hover { border-color: var(--emerald); background: var(--bg-2); }
  .ext-icon-btn img { width: 17px; height: 17px; border-radius: 3px; object-fit: contain; }

  .shield-pill {
    height: 30px;
    padding: 0 10px;
    border-radius: 8px;
    border: 1px solid rgba(16, 185, 129, 0.35);
    background: var(--emerald-dim);
    color: #6ee7b7;
    font-weight: 700;
    font-size: 11.5px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .shield-pill:hover { background: rgba(16, 185, 129, 0.26); }

  .plugin-pill {
    height: 30px;
    padding: 0 11px;
    border-radius: 8px;
    border: 1px solid rgba(56, 189, 248, 0.35);
    background: rgba(14, 165, 233, 0.15);
    color: #7dd3fc;
    font-weight: 700;
    font-size: 11.5px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .plugin-pill:hover { background: rgba(14, 165, 233, 0.26); }

  /* Full-Window Modal Drawers (Shield & Chromium Extension Manager) */
  .drawer-backdrop {
    display: none;
    position: fixed;
    inset: 86px 0 0 0;
    background: rgba(6, 10, 19, 0.92);
    backdrop-filter: blur(10px);
    padding: 22px 28px;
    overflow-y: auto;
    z-index: 100;
  }
  .drawer-backdrop.open { display: block; }
  .drawer-card {
    max-width: 920px;
    margin: 0 auto;
    background: #0f172a;
    border: 1px solid var(--border);
    border-radius: 14px;
    padding: 22px 24px;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55);
  }
  .drawer-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 16px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--border);
  }
  .drawer-header h2 { font-size: 17px; font-weight: 700; }
  .drawer-sub { color: var(--text-2); font-size: 12.5px; margin-top: 2px; }

  .stats-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin-bottom: 18px;
  }
  .stat-box {
    background: #090e1a;
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 14px;
  }
  .stat-num { font-size: 22px; font-weight: 800; color: #34d399; }
  .stat-label { font-size: 11.5px; color: var(--text-2); margin-top: 3px; }

  .toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 11px 14px;
    border-radius: 10px;
    background: rgba(30, 41, 59, 0.45);
    border: 1px solid var(--border);
    margin-bottom: 8px;
  }
  .toggle-title { font-weight: 600; font-size: 13px; }
  .toggle-desc { font-size: 11.5px; color: var(--text-2); margin-top: 2px; }
  input[type="checkbox"].switch {
    width: 38px;
    height: 20px;
    accent-color: var(--emerald);
    cursor: pointer;
  }

  /* Extension Installer Controls */
  .install-bar {
    display: flex;
    gap: 8px;
    margin-bottom: 14px;
  }
  .install-bar input {
    flex: 1;
    height: 36px;
    padding: 0 12px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: #090e1a;
    color: #fff;
    font-size: 13px;
    user-select: text;
    outline: none;
  }
  .install-bar input:focus { border-color: #38bdf8; }
  .btn {
    height: 36px;
    padding: 0 14px;
    border-radius: 9px;
    border: 1px solid var(--border);
    background: var(--bg-2);
    color: #fff;
    font-weight: 600;
    font-size: 12.5px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .btn:hover { background: var(--bg-3); }
  .btn.primary {
    background: linear-gradient(135deg, #10b981, #059669);
    border-color: rgba(16, 185, 129, 0.5);
  }
  .btn.primary:hover { filter: brightness(1.08); }
  .btn.danger {
    background: rgba(239, 68, 68, 0.16);
    border-color: rgba(239, 68, 68, 0.4);
    color: #fca5a5;
  }
  .btn.danger:hover { background: rgba(239, 68, 68, 0.28); }

  .action-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 16px;
  }
  .banner-msg {
    display: none;
    padding: 10px 14px;
    border-radius: 9px;
    margin-bottom: 14px;
    font-size: 12.5px;
    border: 1px solid rgba(56, 189, 248, 0.35);
    background: rgba(14, 165, 233, 0.14);
    color: #bae6fd;
  }
  .banner-msg.show { display: block; }
  .banner-msg.error {
    border-color: rgba(239, 68, 68, 0.45);
    background: rgba(239, 68, 68, 0.15);
    color: #fecaca;
  }

  .preset-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
    margin-bottom: 18px;
  }
  .preset-card {
    padding: 10px 12px;
    border-radius: 9px;
    background: #090e1a;
    border: 1px solid var(--border);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .preset-name { font-weight: 600; font-size: 12.5px; }
  .preset-cat { font-size: 11px; color: var(--text-2); }

  .ext-list { display: flex; flex-direction: column; gap: 10px; }
  .ext-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 13px 15px;
    border-radius: 11px;
    background: rgba(30, 41, 59, 0.5);
    border: 1px solid var(--border);
  }
  .ext-card-left { display: flex; align-items: center; gap: 12px; min-width: 0; flex: 1; }
  .ext-avatar {
    width: 38px;
    height: 38px;
    border-radius: 9px;
    background: #090e1a;
    border: 1px solid var(--border);
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 800;
    font-size: 15px;
    color: #38bdf8;
    flex-shrink: 0;
  }
  .ext-avatar img { width: 26px; height: 26px; object-fit: contain; }
  .ext-meta { min-width: 0; flex: 1; }
  .ext-title-row { display: flex; align-items: center; gap: 8px; }
  .ext-name { font-weight: 700; font-size: 13.5px; }
  .badge {
    font-size: 10.5px;
    padding: 1px 6px;
    border-radius: 99px;
    background: rgba(148, 163, 184, 0.16);
    color: var(--text-1);
  }
  .ext-desc {
    font-size: 11.5px;
    color: var(--text-2);
    margin-top: 2px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ext-id { font-size: 10.5px; color: #64748b; font-family: Consolas, monospace; margin-top: 2px; }
  .ext-actions { display: flex; align-items: center; gap: 7px; flex-shrink: 0; }
</style>
</head>
<body>
  <!-- Tab Strip -->
  <div class="tabbar">
    <div class="brand-pill" title="Aegis Chromium Native Browser">AEGIS</div>
    <div class="tabs-scroll" id="tabs-container"></div>
    <button class="icon-btn" id="btn-new-tab" title="Tab Baru (Ctrl+T)">+ Tab</button>
    <button class="icon-btn private-btn" id="btn-new-private" title="Tab Privat Terisolasi (Ctrl+Shift+N)">+ Privat</button>
    <button class="icon-btn" id="btn-hibernate" title="Hibernasi Tab Latar Belakang (Hemat RAM)">Hemat RAM</button>
  </div>

  <!-- Navigation & Toolbar -->
  <div class="navbar">
    <button class="icon-btn" id="btn-back" title="Kembali">&#8592;</button>
    <button class="icon-btn" id="btn-forward" title="Maju">&#8594;</button>
    <button class="icon-btn" id="btn-reload" title="Muat Ulang (Ctrl+R)">&#8635;</button>
    <button class="icon-btn" id="btn-home" title="Halaman Mulai Aegis">&#8962;</button>

    <div class="omnibox-wrap">
      <span class="lock-indicator" id="security-badge">AMAN</span>
      <input id="omnibox" type="text" spellcheck="false" placeholder="Ketik alamat situs atau pencarian aman DuckDuckGo..." />
    </div>

    <div class="ext-strip" id="toolbar-extensions"></div>

    <button class="plugin-pill" id="btn-plugins" title="Kelola & Pasang Plugin Ekstensi Chromium">
      Plugin (<span id="ext-count">0</span>)
    </button>
    <button class="shield-pill" id="btn-shield" title="Perisai Keamanan & Pemblokir Pelacak">
      Perisai: <span id="blocked-count">0</span>
    </button>
  </div>

  <!-- Drawer 1: Security Shield -->
  <div class="drawer-backdrop" id="drawer-shield">
    <div class="drawer-card">
      <div class="drawer-header">
        <div>
          <h2>Aegis Security &amp; Privacy Shield</h2>
          <div class="drawer-sub">Proteksi level jaringan Chromium (WebResourceRequested + Anti-Fingerprinting + Isolasi Izin)</div>
        </div>
        <button class="btn" onclick="closeDrawers()">Tutup</button>
      </div>

      <div class="stats-grid">
        <div class="stat-box">
          <div class="stat-num" id="stat-blocked">0</div>
          <div class="stat-label">Iklan, Pelacak &amp; Malware Diblokir</div>
        </div>
        <div class="stat-box">
          <div class="stat-num" id="stat-https">0</div>
          <div class="stat-label">Upgrade Otomatis ke HTTPS</div>
        </div>
        <div class="stat-box">
          <div class="stat-num" id="stat-params">0</div>
          <div class="stat-label">Parameter Pelacak URL Dihapus</div>
        </div>
      </div>

      <div class="toggle-row">
        <div>
          <div class="toggle-title">Pemblokir Iklan, Pelacak &amp; Cryptominer Native</div>
          <div class="toggle-desc">Memutus koneksi ke jaringan iklan, analitik lintas situs, dan domain berbahaya sebelum diunduh.</div>
        </div>
        <input type="checkbox" class="switch" id="chk-adblock" onchange="updateShield()" />
      </div>

      <div class="toggle-row">
        <div>
          <div class="toggle-title">Mode HTTPS-Only Otomatis</div>
          <div class="toggle-desc">Mengalihkan navigasi HTTP tak terenkripsi ke HTTPS secara otomatis (kecuali localhost/LAN).</div>
        </div>
        <input type="checkbox" class="switch" id="chk-https" onchange="updateShield()" />
      </div>

      <div class="toggle-row">
        <div>
          <div class="toggle-title">Pembersih Parameter Pelacak URL (utm_*, fbclid, gclid, msclkid)</div>
          <div class="toggle-desc">Menghapus token pelacakan pemasaran dari tautan secara transparan saat bernavigasi.</div>
        </div>
        <input type="checkbox" class="switch" id="chk-params" onchange="updateShield()" />
      </div>

      <div class="toggle-row">
        <div>
          <div class="toggle-title">Anti-Fingerprinting &amp; Global Privacy Control (GPC)</div>
          <div class="toggle-desc">Menyamarkan sidik jari Canvas/Hardware dan mengaktifkan sinyal Do-Not-Track &amp; GPC.</div>
        </div>
        <input type="checkbox" class="switch" id="chk-fp" onchange="updateShield()" />
      </div>

      <div class="toggle-row">
        <div>
          <div class="toggle-title">Firewall Izin Ketat (Zero-Trust Permissions)</div>
          <div class="toggle-desc">Menolak akses diam-diam ke Kamera, Mikrofon, Lokasi, Sensor, MIDI, dan Unduhan Otomatis Ganda.</div>
        </div>
        <input type="checkbox" class="switch" id="chk-perms" onchange="updateShield()" />
      </div>

      <div style="display:flex; justify-content:space-between; align-items:center; margin-top:16px; padding-top:14px; border-top:1px solid var(--border);">
        <button class="btn" id="btn-whitelist-site" onclick="sendCmd({cmd:'toggle_site_allowlist'})">Kecualikan Situs Aktif</button>
        <button class="btn danger" onclick="sendCmd({cmd:'clear_browsing_data'})">Hapus Semua Cookie &amp; Cache Sekarang</button>
      </div>
    </div>
  </div>

  <!-- Drawer 2: Chromium Plugin / Extension Manager -->
  <div class="drawer-backdrop" id="drawer-plugins">
    <div class="drawer-card">
      <div class="drawer-header">
        <div>
          <h2>Manajer Plugin &amp; Ekstensi Chromium (MV2 / MV3)</h2>
          <div class="drawer-sub">Pasang langsung dari Chrome Web Store, paket .crx / .zip lokal, atau folder unpacked developer</div>
        </div>
        <button class="btn" onclick="closeDrawers()">Tutup</button>
      </div>

      <div id="ext-banner" class="banner-msg"></div>

      <div class="install-bar">
        <input id="cws-input" type="text" spellcheck="false" placeholder="Tempel URL Chrome Web Store atau 32-karakter Extension ID (contoh: ddkjiahejlhfcafbddmgiahcphecmpfh)..." />
        <button class="btn primary" onclick="installFromCwsInput()">Pasang dari Web Store</button>
      </div>

      <div class="action-row">
        <button class="btn" onclick="sendCmd({cmd:'install_ext_archive'})">Pilih File .CRX / .ZIP Lokal...</button>
        <button class="btn" onclick="sendCmd({cmd:'install_ext_folder'})">Muat Folder Unpacked (manifest.json)...</button>
        <button class="btn" onclick="openWebStoreTab()">Buka Chrome Web Store di Tab Baru</button>
      </div>

      <div style="font-weight:700; font-size:12px; color:var(--text-1); margin-bottom:8px;">Pemasangan Cepat 1-Klik (Chrome Web Store Resmi):</div>
      <div class="preset-grid">
        <div class="preset-card">
          <div>
            <div class="preset-name">uBlock Origin Lite</div>
            <div class="preset-cat">Pemblokir Iklan MV3 Ringan</div>
          </div>
          <button class="btn" onclick="quickInstall('ddkjiahejlhfcafbddmgiahcphecmpfh', 'uBlock Origin Lite')">Pasang</button>
        </div>
        <div class="preset-card">
          <div>
            <div class="preset-name">Dark Reader</div>
            <div class="preset-cat">Mode Gelap Semua Situs</div>
          </div>
          <button class="btn" onclick="quickInstall('eimadpbcbfnmbkopoojfekhnkhdbieeh', 'Dark Reader')">Pasang</button>
        </div>
        <div class="preset-card">
          <div>
            <div class="preset-name">Bitwarden</div>
            <div class="preset-cat">Pengelola Kata Sandi Terenkripsi</div>
          </div>
          <button class="btn" onclick="quickInstall('nngceckbapebfimnlniiiahkandclblb', 'Bitwarden')">Pasang</button>
        </div>
        <div class="preset-card">
          <div>
            <div class="preset-name">Privacy Badger</div>
            <div class="preset-cat">Anti-Pelacak EFF</div>
          </div>
          <button class="btn" onclick="quickInstall('pkehgijcmpdhfbdbbnkijodmdjhbjlgp', 'Privacy Badger')">Pasang</button>
        </div>
        <div class="preset-card">
          <div>
            <div class="preset-name">Vimium</div>
            <div class="preset-cat">Navigasi Keyboard Cepat</div>
          </div>
          <button class="btn" onclick="quickInstall('dbepggeogbaibhgnhhndojpepiihcmeb', 'Vimium')">Pasang</button>
        </div>
        <div class="preset-card">
          <div>
            <div class="preset-name">SponsorBlock</div>
            <div class="preset-cat">Lewati Sponsor Video</div>
          </div>
          <button class="btn" onclick="quickInstall('mnjggcdmjocbbbhaepdhchncahnbgone', 'SponsorBlock')">Pasang</button>
        </div>
      </div>

      <div style="font-weight:700; font-size:12px; color:var(--text-1); margin-bottom:8px;">Ekstensi Terpasang di Profil Aktif:</div>
      <div class="ext-list" id="installed-ext-list"></div>
    </div>
  </div>

<script>
  let appState = {
    tabs: [],
    activeTabId: 0,
    extensions: [],
    shield: {},
    stats: { blocked: 0, httpsUpgrades: 0, paramsStripped: 0 }
  };
  let activeDrawer = null;

  function sendCmd(payload) {
    if (window.ipc) {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  }

  function openDrawer(which) {
    if (activeDrawer === which) {
      closeDrawers();
      return;
    }
    activeDrawer = which;
    document.getElementById('drawer-shield').classList.toggle('open', which === 'shield');
    document.getElementById('drawer-plugins').classList.toggle('open', which === 'plugins');
    sendCmd({ cmd: 'set_drawer_open', open: true });
    if (which === 'plugins') {
      sendCmd({ cmd: 'refresh_extensions' });
    }
  }

  function closeDrawers() {
    activeDrawer = null;
    document.getElementById('drawer-shield').classList.remove('open');
    document.getElementById('drawer-plugins').classList.remove('open');
    sendCmd({ cmd: 'set_drawer_open', open: false });
  }

  function installFromCwsInput() {
    const val = document.getElementById('cws-input').value.trim();
    if (!val) return;
    showBanner('Mengunduh & mengekstrak paket ekstensi dari Chrome Web Store...', false);
    sendCmd({ cmd: 'install_ext_cws', input: val });
  }

  function quickInstall(extId, label) {
    showBanner('Mengunduh ' + label + ' dari Chrome Web Store...', false);
    sendCmd({ cmd: 'install_ext_cws', input: extId });
  }

  function openWebStoreTab() {
    closeDrawers();
    sendCmd({ cmd: 'new_tab', url: 'https://chromewebstore.google.com', incognito: false });
  }

  function showBanner(msg, isError) {
    const el = document.getElementById('ext-banner');
    el.textContent = msg;
    el.className = 'banner-msg show' + (isError ? ' error' : '');
  }

  function updateShield() {
    sendCmd({
      cmd: 'update_shield',
      adTrackerBlocker: document.getElementById('chk-adblock').checked,
      httpsOnly: document.getElementById('chk-https').checked,
      stripTrackingParams: document.getElementById('chk-params').checked,
      antiFingerprint: document.getElementById('chk-fp').checked,
      strictPermissions: document.getElementById('chk-perms').checked
    });
  }

  function escapeHtml(str) {
    return String(str || '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  // Called from Rust via evaluate_script
  window.__aegisSync = function(nextState) {
    appState = nextState;

    // Render tabs
    const tabsEl = document.getElementById('tabs-container');
    tabsEl.innerHTML = appState.tabs.map(t => {
      const cls = [
        'tab',
        t.id === appState.activeTabId ? 'active' : '',
        t.incognito ? 'private' : '',
        t.hibernated ? 'hibernated' : '',
        t.loading ? 'loading' : ''
      ].filter(Boolean).join(' ');
      const prefix = t.incognito ? '[Privat] ' : (t.hibernated ? '[Hemat] ' : '');
      return `<div class="${cls}" onclick="sendCmd({cmd:'switch_tab', id:${t.id}})">
        <span class="tab-dot"></span>
        <span class="tab-title">${escapeHtml(prefix + (t.title || 'Tab Baru'))}</span>
        <button class="tab-close" onclick="event.stopPropagation(); sendCmd({cmd:'close_tab', id:${t.id}})">&times;</button>
      </div>`;
    }).join('');

    // Active tab omnibox & security lock
    const activeTab = appState.tabs.find(t => t.id === appState.activeTabId);
    const omni = document.getElementById('omnibox');
    if (activeTab && document.activeElement !== omni) {
      omni.value = activeTab.url.startsWith('data:') || activeTab.url === 'about:blank'
        ? 'aegis://newtab'
        : activeTab.url;
    }

    const badge = document.getElementById('security-badge');
    if (activeTab) {
      if (activeTab.incognito) {
        badge.textContent = 'PRIVAT';
        badge.className = 'lock-indicator';
      } else if (activeTab.url.startsWith('https://') || activeTab.url.startsWith('chrome-extension://') || activeTab.url.startsWith('data:') || activeTab.url === 'about:blank') {
        badge.textContent = 'AMAN';
        badge.className = 'lock-indicator';
      } else {
        badge.textContent = 'HTTP';
        badge.className = 'lock-indicator insecure';
      }
    }

    // Stats & shield switches
    document.getElementById('blocked-count').textContent = appState.stats.blocked;
    document.getElementById('stat-blocked').textContent = appState.stats.blocked;
    document.getElementById('stat-https').textContent = appState.stats.httpsUpgrades;
    document.getElementById('stat-params').textContent = appState.stats.paramsStripped;

    if (appState.shield) {
      document.getElementById('chk-adblock').checked = !!appState.shield.adTrackerBlocker;
      document.getElementById('chk-https').checked = !!appState.shield.httpsOnly;
      document.getElementById('chk-params').checked = !!appState.shield.stripTrackingParams;
      document.getElementById('chk-fp').checked = !!appState.shield.antiFingerprint;
      document.getElementById('chk-perms').checked = !!appState.shield.strictPermissions;
    }

    // Toolbar enabled extension icons
    const enabledExts = (appState.extensions || []).filter(e => e.enabled);
    document.getElementById('ext-count').textContent = (appState.extensions || []).length;
    const stripEl = document.getElementById('toolbar-extensions');
    stripEl.innerHTML = enabledExts.map(e => {
      const inner = e.iconDataUrl
        ? `<img src="${e.iconDataUrl}" alt="" />`
        : escapeHtml((e.name || 'E').slice(0, 2).toUpperCase());
      const clickTarget = e.popupUrl || e.optionsUrl || '';
      return `<button class="ext-icon-btn" title="${escapeHtml(e.name)}" onclick="onExtToolbarClick('${escapeHtml(e.id)}', '${escapeHtml(clickTarget)}')">${inner}</button>`;
    }).join('');

    // Extension drawer list
    const listEl = document.getElementById('installed-ext-list');
    if (!appState.extensions || appState.extensions.length === 0) {
      listEl.innerHTML = '<div style="color:var(--text-2); padding:12px;">Belum ada ekstensi tambahan. Gunakan kolom Chrome Web Store atau tombol di atas untuk memasang.</div>';
    } else {
      listEl.innerHTML = appState.extensions.map(e => {
        const avatar = e.iconDataUrl
          ? `<img src="${e.iconDataUrl}" alt="" />`
          : escapeHtml((e.name || 'E').slice(0, 2).toUpperCase());
        const popupBtn = e.popupUrl
          ? `<button class="btn" onclick="closeDrawers(); sendCmd({cmd:'open_ext_popup', url:'${escapeHtml(e.popupUrl)}'})">Popup</button>`
          : '';
        const optBtn = e.optionsUrl
          ? `<button class="btn" onclick="closeDrawers(); sendCmd({cmd:'new_tab', url:'${escapeHtml(e.optionsUrl)}', incognito:false})">Opsi</button>`
          : '';
        return `<div class="ext-card">
          <div class="ext-card-left">
            <div class="ext-avatar">${avatar}</div>
            <div class="ext-meta">
              <div class="ext-title-row">
                <span class="ext-name">${escapeHtml(e.name)}</span>
                <span class="badge">v${escapeHtml(e.version)}</span>
                <span class="badge">MV${e.manifestVersion}</span>
              </div>
              <div class="ext-desc">${escapeHtml(e.description || 'Ekstensi Chromium aktif')}</div>
              <div class="ext-id">ID: ${escapeHtml(e.id)}</div>
            </div>
          </div>
          <div class="ext-actions">
            ${popupBtn}
            ${optBtn}
            <input type="checkbox" class="switch" title="Aktifkan/Nonaktifkan" ${e.enabled ? 'checked' : ''} onchange="sendCmd({cmd:'toggle_ext', id:'${escapeHtml(e.id)}', enabled:this.checked})" />
            <button class="btn danger" onclick="sendCmd({cmd:'remove_ext', id:'${escapeHtml(e.id)}'})">Hapus</button>
          </div>
        </div>`;
      }).join('');
    }
  };

  window.__aegisNotify = function(msg, isError) {
    if (!activeDrawer) {
      openDrawer('plugins');
    }
    showBanner(msg, !!isError);
  };

  window.__aegisFocusOmnibox = function() {
    closeDrawers();
    const omni = document.getElementById('omnibox');
    omni.focus();
    omni.select();
  };

  function onExtToolbarClick(id, targetUrl) {
    if (targetUrl) {
      closeDrawers();
      sendCmd({ cmd: 'open_ext_popup', url: targetUrl });
    } else {
      openDrawer('plugins');
    }
  }

  document.getElementById('btn-new-tab').onclick = () => { closeDrawers(); sendCmd({ cmd: 'new_tab', url: '', incognito: false }); };
  document.getElementById('btn-new-private').onclick = () => { closeDrawers(); sendCmd({ cmd: 'new_tab', url: '', incognito: true }); };
  document.getElementById('btn-hibernate').onclick = () => sendCmd({ cmd: 'hibernate_background_tabs' });
  document.getElementById('btn-back').onclick = () => { closeDrawers(); sendCmd({ cmd: 'nav_back' }); };
  document.getElementById('btn-forward').onclick = () => { closeDrawers(); sendCmd({ cmd: 'nav_forward' }); };
  document.getElementById('btn-reload').onclick = () => { closeDrawers(); sendCmd({ cmd: 'nav_reload' }); };
  document.getElementById('btn-home').onclick = () => { closeDrawers(); sendCmd({ cmd: 'navigate', input: 'aegis://newtab' }); };
  document.getElementById('btn-plugins').onclick = () => openDrawer('plugins');
  document.getElementById('btn-shield').onclick = () => openDrawer('shield');

  document.getElementById('omnibox').addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      const val = e.target.value.trim();
      if (val) {
        closeDrawers();
        sendCmd({ cmd: 'navigate', input: val });
        e.target.blur();
      }
    }
  });

  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && activeDrawer) {
      closeDrawers();
    }
  });

  sendCmd({ cmd: 'ui_ready' });
</script>
</body>
</html>"#
}

pub fn new_tab_html(incognito: bool, blocked_total: u64, ext_count: usize) -> String {
    let mode_title = if incognito {
        "Mode Privat Terisolasi (InPrivate RAM)"
    } else {
        "Aegis Secure Chromium Browser"
    };
    let accent = if incognito { "#8b5cf6" } else { "#10b981" };
    let subtitle = if incognito {
        "Cookie, riwayat, dan penyimpanan situs tidak disimpan ke disk setelah tab ditutup."
    } else {
        "Ringan (native Rust binary), cepat (shared Chromium 158 engine), dengan Perisai Pelacak & dukungan Ekstensi Chrome."
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="UTF-8" />
<title>{mode_title}</title>
<style>
  * {{ box-sizing: border-box; margin: 0; padding: 0; }}
  body {{
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 32px 20px;
    background: radial-gradient(circle at 50% 0%, rgba(16,185,129,0.12), transparent 55%), #080c15;
    color: #f8fafc;
    font: 14px/1.5 'Segoe UI Variable Display', 'Segoe UI', system-ui, sans-serif;
  }}
  .hero {{ max-width: 680px; width: 100%; text-align: center; }}
  .pill {{
    display: inline-block;
    padding: 4px 12px;
    border-radius: 999px;
    border: 1px solid {accent}66;
    background: {accent}22;
    color: #e2e8f0;
    font-size: 11.5px;
    font-weight: 700;
    margin-bottom: 14px;
  }}
  h1 {{ font-size: 30px; font-weight: 800; letter-spacing: -0.5px; margin-bottom: 8px; }}
  p.sub {{ color: #94a3b8; font-size: 13.5px; margin-bottom: 26px; }}
  .search-box {{
    display: flex;
    width: 100%;
    height: 48px;
    border-radius: 12px;
    background: #111827;
    border: 1px solid rgba(148, 163, 184, 0.28);
    overflow: hidden;
    margin-bottom: 24px;
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.38);
  }}
  .search-box:focus-within {{ border-color: {accent}; }}
  .search-box input {{
    flex: 1;
    padding: 0 18px;
    background: transparent;
    border: none;
    outline: none;
    color: #fff;
    font-size: 14.5px;
  }}
  .search-box button {{
    padding: 0 22px;
    border: none;
    background: {accent};
    color: #fff;
    font-weight: 700;
    cursor: pointer;
  }}
  .cards {{
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
    margin-bottom: 24px;
  }}
  a.shortcut {{
    text-decoration: none;
    padding: 13px 10px;
    border-radius: 11px;
    background: rgba(30, 41, 59, 0.55);
    border: 1px solid rgba(148, 163, 184, 0.16);
    color: #e2e8f0;
    font-weight: 600;
    font-size: 12.5px;
    transition: transform 0.12s, border-color 0.12s;
  }}
  a.shortcut:hover {{ transform: translateY(-2px); border-color: {accent}; }}
  .metrics {{
    display: flex;
    justify-content: center;
    gap: 24px;
    color: #94a3b8;
    font-size: 12px;
  }}
  .metrics strong {{ color: #34d399; font-size: 14px; }}
</style>
</head>
<body>
  <div class="hero">
    <span class="pill">ENGINE CHROMIUM NATIVE &bull; ZERO TELEMETRY</span>
    <h1>{mode_title}</h1>
    <p class="sub">{subtitle}</p>
    <form class="search-box" onsubmit="goSearch(event)">
      <input id="q" type="text" autofocus placeholder="Cari privat dengan DuckDuckGo atau masukkan URL situs..." />
      <button type="submit">Jelajahi</button>
    </form>
    <div class="cards">
      <a class="shortcut" href="https://duckduckgo.com">DuckDuckGo</a>
      <a class="shortcut" href="https://chromewebstore.google.com">Chrome Web Store</a>
      <a class="shortcut" href="https://github.com">GitHub</a>
      <a class="shortcut" href="https://wikipedia.org">Wikipedia</a>
    </div>
    <div class="metrics">
      <span>Pelacak Diblokir: <strong>{blocked_total}</strong></span>
      <span>Ekstensi Chromium Terpasang: <strong>{ext_count}</strong></span>
      <span>Mesin Pencari Default: <strong>DuckDuckGo HTTPS</strong></span>
    </div>
  </div>
  <script>
    function goSearch(e) {{
      e.preventDefault();
      const raw = document.getElementById('q').value.trim();
      if (!raw) return;
      if (/^https?:\/\//i.test(raw)) {{
        location.href = raw;
      }} else if (!raw.includes(' ') && raw.includes('.')) {{
        location.href = 'https://' + raw;
      }} else {{
        location.href = 'https://duckduckgo.com/?q=' + encodeURIComponent(raw);
      }}
    }}
  </script>
</body>
</html>"#
    )
}
