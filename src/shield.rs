use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use url::Url;

const DEFAULT_BLOCKED_DOMAINS: &[&str] = &[
    // Ad networks & RTB exchanges
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
    "2mdn.net",
    "adnxs.com",
    "adsrvr.org",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "moatads.com",
    "adsafeprotected.com",
    "amazon-adsystem.com",
    "media.net",
    "popads.net",
    "popcash.net",
    "propellerads.com",
    "adsterra.com",
    "exoclick.com",
    "juicyads.com",
    "trafficjunky.net",
    "revcontent.com",
    "mgid.com",
    "teads.tv",
    "sharethrough.com",
    "smartadserver.com",
    "indexexchange.com",
    "3lift.com",
    "sovrn.com",
    "lijit.com",
    "zedo.com",
    "bidswitch.net",
    // Analytics, telemetry & cross-site trackers
    "google-analytics.com",
    "googletagmanager.com",
    "googletagservices.com",
    "connect.facebook.net",
    "pixel.facebook.com",
    "analytics.tiktok.com",
    "ads-twitter.com",
    "analytics.twitter.com",
    "t.co/i/adsct",
    "bat.bing.com",
    "clarity.ms",
    "scorecardresearch.com",
    "quantserve.com",
    "quantcount.com",
    "hotjar.com",
    "hotjar.io",
    "fullstory.com",
    "mouseflow.com",
    "luckyorange.com",
    "crazyegg.com",
    "mixpanel.com",
    "mxpnl.com",
    "amplitude.com",
    "segment.io",
    "segment.com",
    "heapanalytics.com",
    "newrelic.com",
    "nr-data.net",
    "Chartbeat.com",
    "chartbeat.net",
    "omtrdc.net",
    "2o7.net",
    "demdex.net",
    "everesttech.net",
    "krxd.net",
    "bluekai.com",
    "bkrtx.com",
    "exelator.com",
    "rlcdn.com",
    "tapad.com",
    "agkn.com",
    "mathtag.com",
    "turn.com",
    "liadm.com",
    "pippio.com",
    "crwdcntrl.net",
    "lotame.com",
    "branch.io",
    "app.link",
    "appsflyer.com",
    "adjust.com",
    "kochava.com",
    "braze.com",
    "iad-01.braze.com",
    "clevertap.com",
    "onesignal.com",
    "mc.yandex.ru",
    // Fingerprinting & cryptojacking / malware
    "fpjs.io",
    "fingerprintjs.com",
    "openfpcdn.io",
    "coinhive.com",
    "coin-hive.com",
    "authedmine.com",
    "cryptoloot.pro",
    "crypto-loot.com",
    "webminepool.com",
    "minero.cc",
    "jsecoin.com",
];

const TRACKING_QUERY_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "utm_name",
    "utm_reader",
    "utm_viz_id",
    "utm_pubreferrer",
    "utm_swu",
    "fbclid",
    "gclid",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "twclid",
    "ttclid",
    "li_fat_id",
    "mc_cid",
    "mc_eid",
    "igshid",
    "yclid",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
    "vero_id",
    "oly_enc_id",
    "oly_anon_id",
    "rb_clickid",
    "s_cid",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShieldConfig {
    pub ad_tracker_blocker: bool,
    pub https_only: bool,
    pub strip_tracking_params: bool,
    pub anti_fingerprint: bool,
    pub block_webrtc_leak: bool,
    pub strict_permissions: bool,
    pub allowlisted_hosts: Vec<String>,
    pub custom_blocked_domains: Vec<String>,
}

impl Default for ShieldConfig {
    fn default() -> Self {
        Self {
            ad_tracker_blocker: true,
            https_only: true,
            strip_tracking_params: true,
            anti_fingerprint: true,
            block_webrtc_leak: true,
            strict_permissions: true,
            allowlisted_hosts: Vec::new(),
            custom_blocked_domains: Vec::new(),
        }
    }
}

pub struct SecurityShield {
    pub config: ShieldConfig,
    blocked_domains: HashSet<String>,
    allowlist: HashSet<String>,
    pub total_blocked: u64,
    pub total_https_upgrades: u64,
    pub total_params_stripped: u64,
}

impl SecurityShield {
    pub fn load_or_default(config_path: &Path) -> Self {
        let config: ShieldConfig = fs::read_to_string(config_path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();

        let mut shield = Self {
            config,
            blocked_domains: HashSet::new(),
            allowlist: HashSet::new(),
            total_blocked: 0,
            total_https_upgrades: 0,
            total_params_stripped: 0,
        };
        shield.rebuild_sets();
        shield
    }

    pub fn save(&self, config_path: &Path) {
        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.config) {
            let _ = fs::write(config_path, json);
        }
    }

    pub fn rebuild_sets(&mut self) {
        self.blocked_domains.clear();
        for &domain in DEFAULT_BLOCKED_DOMAINS {
            self.blocked_domains.insert(domain.to_ascii_lowercase());
        }
        for domain in &self.config.custom_blocked_domains {
            let cleaned = domain.trim().trim_start_matches("||").trim_end_matches('^').to_ascii_lowercase();
            if !cleaned.is_empty() {
                self.blocked_domains.insert(cleaned);
            }
        }

        self.allowlist.clear();
        for host in &self.config.allowlisted_hosts {
            let cleaned = host.trim().to_ascii_lowercase();
            if !cleaned.is_empty() {
                self.allowlist.insert(cleaned);
            }
        }
    }

    pub fn is_host_allowlisted(&self, page_host: &str) -> bool {
        if page_host.is_empty() {
            return false;
        }
        let lower = page_host.to_ascii_lowercase();
        self.allowlist.contains(&lower)
    }

    pub fn toggle_allowlist_host(&mut self, host: &str) -> bool {
        let lower = host.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return false;
        }
        if let Some(pos) = self
            .config
            .allowlisted_hosts
            .iter()
            .position(|h| h.eq_ignore_ascii_case(&lower))
        {
            self.config.allowlisted_hosts.remove(pos);
            self.rebuild_sets();
            false
        } else {
            self.config.allowlisted_hosts.push(lower);
            self.rebuild_sets();
            true
        }
    }

    /// Checks whether a network request URI should be blocked by the domain filter.
    pub fn should_block_request(&self, request_uri: &str, current_page_host: Option<&str>) -> bool {
        if !self.config.ad_tracker_blocker {
            return false;
        }
        if let Some(page_host) = current_page_host {
            if self.is_host_allowlisted(page_host) {
                return false;
            }
        }

        let Ok(parsed) = Url::parse(request_uri) else {
            return false;
        };
        let scheme = parsed.scheme();
        if scheme != "http" && scheme != "https" {
            return false;
        }
        let Some(host) = parsed.host_str() else {
            return false;
        };

        let lower_host = host.to_ascii_lowercase();

        // Check exact host and parent domain suffixes in O(k) where k = label count
        let mut cursor = lower_host.as_str();
        loop {
            if self.blocked_domains.contains(cursor) {
                return true;
            }
            match cursor.find('.') {
                Some(dot_idx) => {
                    cursor = &cursor[dot_idx + 1..];
                    if !cursor.contains('.') {
                        break;
                    }
                }
                None => break,
            }
        }

        // Common ad/pixel path signatures on third-party requests
        let path_lower = parsed.path().to_ascii_lowercase();
        if (path_lower.contains("/pagead/")
            || path_lower.contains("/adserver/")
            || path_lower.ends_with("/ads.js")
            || path_lower.ends_with("/prebid.js"))
            && current_page_host.map_or(true, |ph| !lower_host.ends_with(&ph.to_ascii_lowercase()))
        {
            return true;
        }

        false
    }

    /// Rewrites navigation URL for HTTPS-Only upgrade and tracking parameter removal.
    /// Returns `(rewritten_url, upgraded_https, stripped_params_count)` if changed.
    pub fn sanitize_navigation_url(&self, raw_url: &str) -> Option<(String, bool, usize)> {
        let Ok(mut parsed) = Url::parse(raw_url) else {
            return None;
        };

        let scheme = parsed.scheme().to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return None;
        }

        let mut changed = false;
        let mut upgraded = false;
        let mut stripped_count = 0usize;

        if scheme == "http" && self.config.https_only {
            let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
            if !is_local_or_private_host(&host) && !self.is_host_allowlisted(&host) {
                if parsed.set_scheme("https").is_ok() {
                    changed = true;
                    upgraded = true;
                }
            }
        }

        if self.config.strip_tracking_params && parsed.query().is_some() {
            let kept: Vec<(String, String)> = parsed
                .query_pairs()
                .filter(|(k, _)| {
                    let key_lower = k.to_ascii_lowercase();
                    let is_tracker = TRACKING_QUERY_PARAMS.contains(&key_lower.as_str())
                        || key_lower.starts_with("utm_");
                    if is_tracker {
                        stripped_count += 1;
                    }
                    !is_tracker
                })
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect();

            if stripped_count > 0 {
                changed = true;
                if kept.is_empty() {
                    parsed.set_query(None);
                } else {
                    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
                    for (k, v) in kept {
                        serializer.append_pair(&k, &v);
                    }
                    let new_query = serializer.finish();
                    parsed.set_query(Some(&new_query));
                }
            }
        }

        if changed {
            Some((parsed.into(), upgraded, stripped_count))
        } else {
            None
        }
    }

    /// Generates document-start hardening & Chrome Web Store helper script.
    pub fn content_initialization_script(&self) -> String {
        let anti_fp = if self.config.anti_fingerprint { "true" } else { "false" };
        let webrtc_guard = if self.config.block_webrtc_leak { "true" } else { "false" };

        format!(
            r#"(() => {{
  try {{
    Object.defineProperty(navigator, 'globalPrivacyControl', {{ value: true, configurable: false }});
    Object.defineProperty(navigator, 'doNotTrack', {{ value: '1', configurable: false }});
  }} catch (_) {{}}

  if ({anti_fp}) {{
    try {{
      if (window.top === window && window.name && window.name.length > 64) {{
        window.name = '';
      }}
      Object.defineProperty(navigator, 'deviceMemory', {{ get: () => 8 }});
      Object.defineProperty(navigator, 'hardwareConcurrency', {{ get: () => 8 }});

      const origGetImageData = CanvasRenderingContext2D.prototype.getImageData;
      CanvasRenderingContext2D.prototype.getImageData = function(sx, sy, sw, sh) {{
        const img = origGetImageData.call(this, sx, sy, sw, sh);
        if (img && img.data && img.data.length >= 16) {{
          img.data[0] = img.data[0] ^ 1;
          img.data[4] = img.data[4] ^ 1;
        }}
        return img;
      }};
    }} catch (_) {{}}
  }}

  if ({webrtc_guard} && window.RTCPeerConnection) {{
    try {{
      const OrigPeerConnection = window.RTCPeerConnection;
      window.RTCPeerConnection = function(config, constraints) {{
        const safeConfig = Object.assign({{}}, config || {{}});
        if (!safeConfig.iceTransportPolicy) {{
          safeConfig.iceCanditatePoolSize = 0;
        }}
        return new OrigPeerConnection(safeConfig, constraints);
      }};
      window.RTCPeerConnection.prototype = OrigPeerConnection.prototype;
    }} catch (_) {{}}
  }}

  // Keyboard shortcuts forwarded safely via non-privileged content IPC
  window.addEventListener('keydown', (e) => {{
    if (e.ctrlKey && !e.altKey) {{
      const key = e.key.toLowerCase();
      if (key === 't' && !e.shiftKey) {{
        e.preventDefault();
        window.ipc?.postMessage(JSON.stringify({{ kind: 'hotkey', action: 'new_tab' }}));
      }} else if (key === 'n' && e.shiftKey) {{
        e.preventDefault();
        window.ipc?.postMessage(JSON.stringify({{ kind: 'hotkey', action: 'new_private_tab' }}));
      }} else if (key === 'w' && !e.shiftKey) {{
        e.preventDefault();
        window.ipc?.postMessage(JSON.stringify({{ kind: 'hotkey', action: 'close_tab' }}));
      }} else if (key === 'l' && !e.shiftKey) {{
        e.preventDefault();
        window.ipc?.postMessage(JSON.stringify({{ kind: 'hotkey', action: 'focus_omnibox' }}));
      }} else if (key === 'r' && !e.shiftKey) {{
        e.preventDefault();
        window.ipc?.postMessage(JSON.stringify({{ kind: 'hotkey', action: 'reload' }}));
      }}
    }}
  }}, true);

  // 1-Click Chrome Web Store integration when browsing extension pages
  const injectCwsButton = () => {{
    if (location.hostname !== 'chromewebstore.google.com' && location.hostname !== 'chrome.google.com') return;
    const match = location.pathname.match(/\/([a-p]{{32}})(?:\/|$)/);
    const existing = document.getElementById('aegis-cws-install-fab');
    if (!match) {{
      if (existing) existing.remove();
      return;
    }}
    const extId = match[1];
    if (existing && existing.dataset.extId === extId) return;
    if (existing) existing.remove();

    const btn = document.createElement('button');
    btn.id = 'aegis-cws-install-fab';
    btn.dataset.extId = extId;
    btn.textContent = '+ Pasang Ekstensi ke Aegis Browser';
    btn.style.cssText = 'position:fixed;right:24px;bottom:24px;z-index:2147483647;background:linear-gradient(135deg,#10b981,#059669);color:#fff;border:1px solid rgba(255,255,255,0.2);border-radius:999px;padding:12px 20px;font:600 13px/1 system-ui,-apple-system,Segoe UI,sans-serif;box-shadow:0 12px 28px rgba(0,0,0,0.45);cursor:pointer;transition:transform .15s ease;';
    btn.onmouseenter = () => btn.style.transform = 'translateY(-2px)';
    btn.onmouseleave = () => btn.style.transform = 'translateY(0)';
    btn.onclick = () => {{
      btn.textContent = 'Mengunduh & Memasang...';
      btn.style.opacity = '0.85';
      window.ipc?.postMessage(JSON.stringify({{ kind: 'cws_install', extId }}));
      setTimeout(() => {{
        btn.textContent = 'Terpasang / Cek Panel Plugin';
        btn.style.opacity = '1';
      }}, 3000);
    }};
    document.documentElement.appendChild(btn);
  }};

  if (document.readyState === 'loading') {{
    document.addEventListener('DOMContentLoaded', injectCwsButton);
  }} else {{
    injectCwsButton();
  }}
  setInterval(injectCwsButton, 1500);
}})();"#,
        )
    }
}

fn is_local_or_private_host(host: &str) -> bool {
    if host.is_empty()
        || host == "localhost"
        || host == "127.0.0.1"
        || host == "::1"
        || host == "[::1]"
        || host.ends_with(".local")
        || host.ends_with(".localhost")
        || host.ends_with(".internal")
        || host.ends_with(".test")
    {
        return true;
    }

    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        return ip.is_loopback() || ip.is_private() || ip.is_link_local();
    }
    false
}
