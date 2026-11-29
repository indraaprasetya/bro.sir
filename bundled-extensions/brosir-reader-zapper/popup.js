const statusEl = document.getElementById('status');

async function runInActiveTab(mode) {
  try {
    const tabs = await chrome.tabs.query({});
    const target = (tabs || []).find(
      (t) => t.url && /^https?:\/\//i.test(t.url)
    );
    if (!target || !target.id) {
      statusEl.textContent = 'Buka halaman web HTTP/HTTPS terlebih dahulu.';
      return;
    }
    await chrome.tabs.sendMessage(target.id, { type: 'BROSIR_EXT_ACTION', mode });
    statusEl.textContent = 'Berhasil diterapkan pada tab aktif.';
  } catch (err) {
    statusEl.textContent = 'Muat ulang tab web agar skrip ekstensi aktif.';
  }
}

document.getElementById('btn-dark').addEventListener('click', () => runInActiveTab('toggle_dark'));
document.getElementById('btn-reader').addEventListener('click', () => runInActiveTab('toggle_reader'));
document.getElementById('btn-zap').addEventListener('click', () => runInActiveTab('start_zapper'));
