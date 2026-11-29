(() => {
  let zapperActive = false;
  let hoveredEl = null;

  function toggleDarkMode() {
    const id = 'brosir-ext-smart-dark';
    const existing = document.getElementById(id);
    if (existing) {
      existing.remove();
      return;
    }
    const style = document.createElement('style');
    style.id = id;
    style.textContent = `
      html { filter: invert(0.92) hue-rotate(180deg) !important; background: #111 !important; }
      img, video, picture, canvas, iframe, svg { filter: invert(1) hue-rotate(180deg) !important; }
    `;
    document.documentElement.appendChild(style);
  }

  function toggleReaderMode() {
    const id = 'brosir-ext-reader-focus';
    const existing = document.getElementById(id);
    if (existing) {
      existing.remove();
      return;
    }
    const style = document.createElement('style');
    style.id = id;
    style.textContent = `
      aside, footer, nav, [role="banner"], [role="complementary"], .sidebar, .ads, .cookie-banner {
        display: none !important;
      }
      body {
        max-width: 780px !important;
        margin: 32px auto !important;
        padding: 0 24px !important;
        line-height: 1.75 !important;
        font-size: 18px !important;
      }
    `;
    document.documentElement.appendChild(style);
  }

  function startZapper() {
    if (zapperActive) return;
    zapperActive = true;

    const onMove = (e) => {
      if (hoveredEl && hoveredEl !== e.target) {
        hoveredEl.style.outline = '';
      }
      hoveredEl = e.target;
      if (hoveredEl) {
        hoveredEl.style.outline = '2px solid #ef4444';
      }
    };

    const stop = () => {
      zapperActive = false;
      if (hoveredEl) hoveredEl.style.outline = '';
      hoveredEl = null;
      document.removeEventListener('mousemove', onMove, true);
      document.removeEventListener('click', onClick, true);
      document.removeEventListener('keydown', onKey, true);
    };

    const onClick = (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.target && e.target !== document.documentElement && e.target !== document.body) {
        e.target.remove();
      }
      stop();
    };

    const onKey = (e) => {
      if (e.key === 'Escape') stop();
    };

    document.addEventListener('mousemove', onMove, true);
    document.addEventListener('click', onClick, true);
    document.addEventListener('keydown', onKey, true);
  }

  if (typeof chrome !== 'undefined' && chrome.runtime && chrome.runtime.onMessage) {
    chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
      if (!msg || msg.type !== 'BROSIR_EXT_ACTION') return;
      if (msg.mode === 'toggle_dark') toggleDarkMode();
      else if (msg.mode === 'toggle_reader') toggleReaderMode();
      else if (msg.mode === 'start_zapper') startZapper();
      sendResponse({ ok: true });
    });
  }
})();
