#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod crx;
mod dialogs;
mod extensions_com;
mod shield;
mod ui;

use crx::{install_from_archive_file, install_from_cws};
use dialogs::{pick_extension_archive_file, pick_unpacked_extension_folder};
use extensions_com::{
    ExtensionRegistry, InstalledExtensionView, add_extension_to_profile, list_profile_extensions,
    remove_profile_extension, set_profile_extension_enabled,
};
use serde::{Deserialize, Serialize};
use shield::{SecurityShield, ShieldConfig};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use url::Url;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, ICoreWebView2, ICoreWebView2_3,
    ICoreWebView2Environment,
};
use webview2_com::{
    NavigationStartingEventHandler, SourceChangedEventHandler, TrySuspendCompletedHandler,
    WebResourceRequestedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
};
use windows_core::{HSTRING, Interface, PWSTR};
use wry::{
    MemoryUsageLevel, NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse, Rect,
    Theme, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows,
};

type EventRegistrationToken = i64;

#[derive(Debug)]
enum AppEvent {
    ShellIpc(String),
    ContentIpc { tab_id: u64, origin_url: String, body: String },
    TabTitleChanged { tab_id: u64, title: String },
    TabUrlChanged { tab_id: u64, url: String },
    TabLoadingChanged { tab_id: u64, loading: bool },
    OpenNewTab { url: String, incognito: bool },
    RedirectSanitized {
        tab_id: u64,
        clean_url: String,
        upgraded: bool,
        stripped: usize,
    },
    IncrementBlocked,
    ExtensionPackageReady(Result<PathBuf, String>),
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum ShellCommand {
    UiReady,
    SetDrawerOpen { open: bool },
    NewTab { url: String, incognito: bool },
    SwitchTab { id: u64 },
    CloseTab { id: u64 },
    Navigate { input: String },
    NavBack,
    NavForward,
    NavReload,
    HibernateBackgroundTabs,
    UpdateShield {
        #[serde(rename = "adTrackerBlocker")]
        ad_tracker_blocker: bool,
        #[serde(rename = "httpsOnly")]
        https_only: bool,
        #[serde(rename = "stripTrackingParams")]
        strip_tracking_params: bool,
        #[serde(rename = "antiFingerprint")]
        anti_fingerprint: bool,
        #[serde(rename = "strictPermissions")]
        strict_permissions: bool,
    },
    ToggleSiteAllowlist,
    ClearBrowsingData,
    RefreshExtensions,
    InstallExtCws { input: String },
    InstallExtArchive,
    InstallExtFolder,
    ToggleExt { id: String, enabled: bool },
    RemoveExt { id: String },
    OpenExtPopup { url: String },
}

struct BrowserTab {
    id: u64,
    title: String,
    url: String,
    incognito: bool,
    hibernated: bool,
    loading: bool,
    webview: WebView,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TabViewDto {
    id: u64,
    title: String,
    url: String,
    incognito: bool,
    hibernated: bool,
    loading: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatsDto {
    blocked: u64,
    https_upgrades: u64,
    params_stripped: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiStatePayload<'a> {
    tabs: Vec<TabViewDto>,
    active_tab_id: u64,
    extensions: &'a [InstalledExtensionView],
    shield: &'a ShieldConfig,
    stats: StatsDto,
}

struct BrowserApp {
    window: Window,
    chrome_webview: WebView,
    content_web_context: WebContext,
    shared_content_env: Option<ICoreWebView2Environment>,
    popup_webview: Option<(String, WebView)>,
    tabs: Vec<BrowserTab>,
    active_tab_id: u64,
    next_tab_id: u64,
    drawer_open: bool,
    shield: Arc<RwLock<SecurityShield>>,
    shield_path: PathBuf,
    ext_registry: ExtensionRegistry,
    ext_registry_path: PathBuf,
    extensions_dir: PathBuf,
    cached_extensions: Vec<InstalledExtensionView>,
    webview_version: String,
    proxy: EventLoopProxy<AppEvent>,
}

impl BrowserApp {
    fn logical_window_size(&self) -> LogicalSize<f64> {
        self.window
            .inner_size()
            .to_logical::<f64>(self.window.scale_factor())
    }

    fn content_bounds(&self) -> Rect {
        let size = self.logical_window_size();
        let content_h = (size.height - ui::CHROME_BAR_HEIGHT).max(60.0);
        Rect {
            position: LogicalPosition::new(0.0, ui::CHROME_BAR_HEIGHT).into(),
            size: LogicalSize::new(size.width.max(200.0), content_h).into(),
        }
    }

    fn chrome_bounds(&self) -> Rect {
        let size = self.logical_window_size();
        let h = if self.drawer_open {
            size.height.max(ui::CHROME_BAR_HEIGHT)
        } else {
            ui::CHROME_BAR_HEIGHT
        };
        Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(size.width.max(200.0), h).into(),
        }
    }

    fn popup_bounds(&self) -> Rect {
        let size = self.logical_window_size();
        let w = 330.0_f64.min((size.width - 24.0).max(240.0));
        let h = 400.0_f64.min((size.height - ui::CHROME_BAR_HEIGHT - 20.0).max(220.0));
        let x = (size.width - w - 14.0).max(8.0);
        Rect {
            position: LogicalPosition::new(x, ui::CHROME_BAR_HEIGHT + 6.0).into(),
            size: LogicalSize::new(w, h).into(),
        }
    }

    fn relayout(&mut self) {
        let _ = self.chrome_webview.set_bounds(self.chrome_bounds());
        let content_rect = self.content_bounds();
        let active_id = self.active_tab_id;
        let hide_for_drawer = self.drawer_open;

        for tab in &self.tabs {
            let _ = tab.webview.set_bounds(content_rect);
            let should_show = !hide_for_drawer && tab.id == active_id;
            let _ = tab.webview.set_visible(should_show);
        }

        if hide_for_drawer {
            self.close_popup();
            unsafe {
                let _ = SetWindowPos(
                    self.chrome_webview.hwnd(),
                    Some(HWND_TOP),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        } else if let Some((_, popup)) = &self.popup_webview {
            let _ = popup.set_bounds(self.popup_bounds());
            unsafe {
                let _ = SetWindowPos(
                    popup.hwnd(),
                    Some(HWND_TOP),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    fn close_popup(&mut self) {
        if let Some((_, popup)) = self.popup_webview.take() {
            let _ = popup.set_visible(false);
        }
    }

    fn toggle_extension_popup(&mut self, popup_url: &str) {
        if let Some((existing_url, _)) = &self.popup_webview {
            if existing_url == popup_url {
                self.close_popup();
                return;
            }
        }
        self.close_popup();

        let Some(env) = self.shared_content_env.clone() else {
            return;
        };

        let rect = self.popup_bounds();
        let built = WebViewBuilder::new()
            .with_environment(env)
            .with_browser_extensions_enabled(true)
            .with_bounds(rect)
            .with_url(popup_url)
            .with_theme(Theme::Dark)
            .with_background_color((15, 23, 42, 255))
            .build_as_child(&self.window);

        if let Ok(wv) = built {
            unsafe {
                let _ = SetWindowPos(
                    wv.hwnd(),
                    Some(HWND_TOP),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            let _ = wv.focus();
            self.popup_webview = Some((popup_url.to_string(), wv));
        }
    }

    fn primary_profile_webview(&self) -> Option<ICoreWebView2> {
        self.tabs
            .iter()
            .find(|t| !t.incognito)
            .or_else(|| self.tabs.first())
            .map(|t| t.webview.webview())
    }

    fn seed_bundled_extension_if_needed(&mut self) {
        if self.ext_registry.seeded_bundled {
            return;
        }
        let Some(src_bundled) = locate_bundled_extension_dir() else {
            return;
        };
        let dest_bundled = self.extensions_dir.join("aegis-reader-zapper");
        if copy_dir_recursive(&src_bundled, &dest_bundled).is_ok() {
            if let Some(wv) = self.primary_profile_webview() {
                if let Ok((ext_id, _)) = add_extension_to_profile(&wv, &dest_bundled) {
                    self.ext_registry
                        .id_to_folder
                        .insert(ext_id, dest_bundled.to_string_lossy().into_owned());
                    self.ext_registry.seeded_bundled = true;
                    self.ext_registry.save(&self.ext_registry_path);
                }
            }
        }
    }

    fn refresh_extensions_cache(&mut self) {
        if let Some(wv) = self.primary_profile_webview() {
            if let Ok(list) = list_profile_extensions(&wv, &self.ext_registry) {
                self.cached_extensions = list;
            }
        }
    }

    fn create_tab(&mut self, initial_input: &str, incognito: bool) {
        self.close_popup();
        let tab_id = self.next_tab_id;
        self.next_tab_id += 1;

        let resolved = resolve_omnibox_input(initial_input);
        let is_newtab = resolved == "aegis://newtab";

        let init_js = self.shield.read().unwrap().content_initialization_script();
        let shield_for_perms = self.shield.clone();
        let shield_for_popups = self.shield.clone();
        let content_rect = self.content_bounds();
        let start_html = ui::new_tab_html(
            incognito,
            self.shield.read().unwrap().total_blocked,
            self.cached_extensions.len(),
        );

        let proxy_ipc = self.proxy.clone();
        let proxy_title = self.proxy.clone();
        let proxy_load = self.proxy.clone();
        let proxy_new_win = self.proxy.clone();

        let mut builder = if let Some(env) = &self.shared_content_env {
            WebViewBuilder::new().with_environment(env.clone())
        } else {
            WebViewBuilder::new_with_web_context(&mut self.content_web_context)
                .with_additional_browser_args(
                    "--disable-features=msWebOOUI,msPdfOOUI --enable-features=ParallelDownloading,BackForwardCache,SmoothScrolling --disable-background-networking --disable-breakpad --disable-domain-reliability --no-pings",
                )
        };

        builder = builder
            .with_browser_extensions_enabled(true)
            .with_incognito(incognito)
            .with_theme(Theme::Dark)
            .with_background_color((8, 12, 21, 255))
            .with_bounds(content_rect)
            .with_visible(false)
            .with_devtools(true)
            .with_initialization_script(&init_js)
            .with_ipc_handler(move |req| {
                let origin = req.uri().to_string();
                let body = req.into_body();
                let _ = proxy_ipc.send_event(AppEvent::ContentIpc {
                    tab_id,
                    origin_url: origin,
                    body,
                });
            })
            .with_document_title_changed_handler(move |title| {
                let _ = proxy_title.send_event(AppEvent::TabTitleChanged { tab_id, title });
            })
            .with_on_page_load_handler(move |event, url| {
                let loading = matches!(event, PageLoadEvent::Started);
                let _ = proxy_load.send_event(AppEvent::TabLoadingChanged { tab_id, loading });
                let _ = proxy_load.send_event(AppEvent::TabUrlChanged { tab_id, url });
            })
            .with_permission_handler(move |kind| {
                let strict = shield_for_perms.read().unwrap().config.strict_permissions;
                if !strict {
                    return PermissionResponse::Default;
                }
                match kind {
                    PermissionKind::Camera
                    | PermissionKind::Microphone
                    | PermissionKind::Geolocation
                    | PermissionKind::Sensors
                    | PermissionKind::Midi
                    | PermissionKind::FileSystemAccess
                    | PermissionKind::AutomaticDownloads
                    | PermissionKind::WindowManagement
                    | PermissionKind::Notifications => PermissionResponse::Deny,
                    _ => PermissionResponse::Default,
                }
            })
            .with_new_window_req_handler(move |uri, _features| {
                if shield_for_popups.read().unwrap().should_block_request(&uri, None) {
                    return NewWindowResponse::Deny;
                }
                if uri.starts_with("http://")
                    || uri.starts_with("https://")
                    || uri.starts_with("chrome-extension://")
                {
                    let _ = proxy_new_win.send_event(AppEvent::OpenNewTab {
                        url: uri,
                        incognito,
                    });
                }
                NewWindowResponse::Deny
            });

        if is_newtab {
            builder = builder.with_html(&start_html);
        } else {
            builder = builder.with_url(&resolved);
        }

        let Ok(webview) = builder.build_as_child(&self.window) else {
            return;
        };

        if self.shared_content_env.is_none() {
            self.shared_content_env = Some(webview.environment());
        }

        attach_tab_security_hooks(
            tab_id,
            &webview.webview(),
            &webview.environment(),
            self.shield.clone(),
            self.proxy.clone(),
        );

        let initial_title = if incognito {
            "Tab Privat".to_string()
        } else if is_newtab {
            "Tab Baru".to_string()
        } else {
            resolved.clone()
        };

        self.tabs.push(BrowserTab {
            id: tab_id,
            title: initial_title,
            url: resolved,
            incognito,
            hibernated: false,
            loading: !is_newtab,
            webview,
        });

        self.switch_to_tab(tab_id);
    }

    fn switch_to_tab(&mut self, target_id: u64) {
        if !self.tabs.iter().any(|t| t.id == target_id) {
            return;
        }
        self.close_popup();
        self.active_tab_id = target_id;

        for tab in &mut self.tabs {
            if tab.id == target_id {
                if tab.hibernated {
                    unsafe {
                        if let Ok(wv3) = tab.webview.webview().cast::<ICoreWebView2_3>() {
                            let _ = wv3.Resume();
                        }
                    }
                    tab.hibernated = false;
                }
                let _ = tab.webview.set_memory_usage_level(MemoryUsageLevel::Normal);
                if !self.drawer_open {
                    let _ = tab.webview.set_visible(true);
                    let _ = tab.webview.focus();
                }
            } else {
                let _ = tab.webview.set_visible(false);
                let _ = tab.webview.set_memory_usage_level(MemoryUsageLevel::Low);
            }
        }

        if let Some(active) = self.tabs.iter().find(|t| t.id == target_id) {
            self.window
                .set_title(&format!("{} — Aegis Chromium Browser", active.title));
        }
        self.sync_shell_ui();
    }

    fn close_tab(&mut self, target_id: u64) {
        self.close_popup();
        if self.tabs.len() <= 1 {
            if let Some(first) = self.tabs.first_mut() {
                let html = ui::new_tab_html(
                    first.incognito,
                    self.shield.read().unwrap().total_blocked,
                    self.cached_extensions.len(),
                );
                let _ = first.webview.load_html(&html);
                first.url = "aegis://newtab".to_string();
                first.title = "Tab Baru".to_string();
            }
            self.sync_shell_ui();
            return;
        }

        if let Some(idx) = self.tabs.iter().position(|t| t.id == target_id) {
            let removed = self.tabs.remove(idx);
            let _ = removed.webview.set_visible(false);
            if self.active_tab_id == target_id {
                let next_idx = idx.saturating_sub(1).min(self.tabs.len() - 1);
                let next_id = self.tabs[next_idx].id;
                self.switch_to_tab(next_id);
            } else {
                self.sync_shell_ui();
            }
        }
    }

    fn navigate_active(&mut self, raw_input: &str) {
        self.close_popup();
        let target_url = resolve_omnibox_input(raw_input);
        let blocked_total = self.shield.read().unwrap().total_blocked;
        let ext_len = self.cached_extensions.len();

        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == self.active_tab_id) {
            if target_url == "aegis://newtab" {
                let html = ui::new_tab_html(tab.incognito, blocked_total, ext_len);
                let _ = tab.webview.load_html(&html);
                tab.url = "aegis://newtab".to_string();
                tab.title = if tab.incognito {
                    "Tab Privat".to_string()
                } else {
                    "Tab Baru".to_string()
                };
            } else {
                let final_url = if let Some((clean, upgraded, stripped)) =
                    self.shield.read().unwrap().sanitize_navigation_url(&target_url)
                {
                    let mut sh = self.shield.write().unwrap();
                    if upgraded {
                        sh.total_https_upgrades += 1;
                    }
                    sh.total_params_stripped += stripped as u64;
                    clean
                } else {
                    target_url
                };
                tab.url = final_url.clone();
                let _ = tab.webview.load_url(&final_url);
            }
        }
        self.sync_shell_ui();
    }

    fn hibernate_background_tabs(&mut self) {
        let active_id = self.active_tab_id;
        let mut count = 0usize;
        for tab in &mut self.tabs {
            if tab.id != active_id && !tab.hibernated {
                let _ = tab.webview.set_visible(false);
                let _ = tab.webview.set_memory_usage_level(MemoryUsageLevel::Low);
                unsafe {
                    if let Ok(wv3) = tab.webview.webview().cast::<ICoreWebView2_3>() {
                        let handler =
                            TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
                        let _ = wv3.TrySuspend(&handler);
                    }
                }
                tab.hibernated = true;
                count += 1;
            }
        }
        self.sync_shell_ui();
        if count > 0 {
            self.notify_shell(&format!("{count} tab latar belakang dihibernasi untuk menghemat RAM."), false);
        }
    }

    fn sync_shell_ui(&self) {
        let shield_ref = self.shield.read().unwrap();
        let payload = UiStatePayload {
            tabs: self
                .tabs
                .iter()
                .map(|t| TabViewDto {
                    id: t.id,
                    title: t.title.clone(),
                    url: t.url.clone(),
                    incognito: t.incognito,
                    hibernated: t.hibernated,
                    loading: t.loading,
                })
                .collect(),
            active_tab_id: self.active_tab_id,
            extensions: &self.cached_extensions,
            shield: &shield_ref.config,
            stats: StatsDto {
                blocked: shield_ref.total_blocked,
                https_upgrades: shield_ref.total_https_upgrades,
                params_stripped: shield_ref.total_params_stripped,
            },
        };

        if let Ok(json) = serde_json::to_string(&payload) {
            let script = format!("window.__aegisSync && window.__aegisSync({json});");
            let _ = self.chrome_webview.evaluate_script(&script);
        }
    }

    fn notify_shell(&self, msg: &str, is_error: bool) {
        if let Ok(escaped) = serde_json::to_string(msg) {
            let err_lit = if is_error { "true" } else { "false" };
            let script = format!("window.__aegisNotify && window.__aegisNotify({escaped}, {err_lit});");
            let _ = self.chrome_webview.evaluate_script(&script);
        }
    }

    fn install_unpacked_folder(&mut self, folder: PathBuf) {
        let Some(wv) = self.primary_profile_webview() else {
            self.notify_shell("Tidak ada profil aktif untuk memasang ekstensi.", true);
            return;
        };

        match add_extension_to_profile(&wv, &folder) {
            Ok((ext_id, ext_name)) => {
                self.ext_registry
                    .id_to_folder
                    .insert(ext_id.clone(), folder.to_string_lossy().into_owned());
                self.ext_registry.save(&self.ext_registry_path);
                self.refresh_extensions_cache();
                self.sync_shell_ui();
                self.notify_shell(
                    &format!("Ekstensi '{ext_name}' ({ext_id}) berhasil dipasang & langsung aktif!"),
                    false,
                );
            }
            Err(err) => {
                self.notify_shell(&err, true);
            }
        }
    }

    fn spawn_cws_download(&self, input: String) {
        let ext_root = self.extensions_dir.clone();
        let ver = self.webview_version.clone();
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let res = install_from_cws(&input, &ext_root, &ver);
            let _ = proxy.send_event(AppEvent::ExtensionPackageReady(res));
        });
    }

    fn handle_shell_command(&mut self, raw: &str) {
        let Ok(cmd) = serde_json::from_str::<ShellCommand>(raw) else {
            return;
        };

        match cmd {
            ShellCommand::UiReady => {
                self.refresh_extensions_cache();
                self.sync_shell_ui();
            }
            ShellCommand::SetDrawerOpen { open } => {
                self.drawer_open = open;
                self.relayout();
            }
            ShellCommand::NewTab { url, incognito } => {
                self.drawer_open = false;
                self.create_tab(&url, incognito);
                self.relayout();
            }
            ShellCommand::SwitchTab { id } => {
                self.drawer_open = false;
                self.switch_to_tab(id);
                self.relayout();
            }
            ShellCommand::CloseTab { id } => {
                self.close_tab(id);
            }
            ShellCommand::Navigate { input } => {
                self.drawer_open = false;
                self.navigate_active(&input);
                self.relayout();
            }
            ShellCommand::NavBack => {
                self.close_popup();
                if let Some(t) = self.tabs.iter().find(|t| t.id == self.active_tab_id) {
                    let _ = t.webview.go_back();
                }
            }
            ShellCommand::NavForward => {
                self.close_popup();
                if let Some(t) = self.tabs.iter().find(|t| t.id == self.active_tab_id) {
                    let _ = t.webview.go_forward();
                }
            }
            ShellCommand::NavReload => {
                self.close_popup();
                if let Some(t) = self.tabs.iter().find(|t| t.id == self.active_tab_id) {
                    let _ = t.webview.reload();
                }
            }
            ShellCommand::HibernateBackgroundTabs => {
                self.hibernate_background_tabs();
            }
            ShellCommand::UpdateShield {
                ad_tracker_blocker,
                https_only,
                strip_tracking_params,
                anti_fingerprint,
                strict_permissions,
            } => {
                {
                    let mut sh = self.shield.write().unwrap();
                    sh.config.ad_tracker_blocker = ad_tracker_blocker;
                    sh.config.https_only = https_only;
                    sh.config.strip_tracking_params = strip_tracking_params;
                    sh.config.anti_fingerprint = anti_fingerprint;
                    sh.config.strict_permissions = strict_permissions;
                    sh.save(&self.shield_path);
                }
                self.sync_shell_ui();
            }
            ShellCommand::ToggleSiteAllowlist => {
                let host_opt = self
                    .tabs
                    .iter()
                    .find(|t| t.id == self.active_tab_id)
                    .and_then(|t| Url::parse(&t.url).ok())
                    .and_then(|u| u.host_str().map(str::to_string));

                if let Some(host) = host_opt {
                    let added = {
                        let mut sh = self.shield.write().unwrap();
                        let res = sh.toggle_allowlist_host(&host);
                        sh.save(&self.shield_path);
                        res
                    };
                    let status = if added {
                        format!("Situs '{host}' ditambahkan ke daftar pengecualian perisai.")
                    } else {
                        format!("Proteksi perisai diaktifkan kembali untuk '{host}'.")
                    };
                    self.sync_shell_ui();
                    self.notify_shell(&status, false);
                }
            }
            ShellCommand::ClearBrowsingData => {
                if let Some(t) = self.tabs.iter().find(|t| t.id == self.active_tab_id) {
                    let _ = t.webview.clear_all_browsing_data();
                    self.notify_shell(
                        "Seluruh cookie, cache, dan penyimpanan situs berhasil dibersihkan.",
                        false,
                    );
                }
            }
            ShellCommand::RefreshExtensions => {
                self.refresh_extensions_cache();
                self.sync_shell_ui();
            }
            ShellCommand::InstallExtCws { input } => {
                self.spawn_cws_download(input);
            }
            ShellCommand::InstallExtArchive => {
                let owner: Option<HWND> = Some(self.chrome_webview.hwnd());
                if let Some(archive) = pick_extension_archive_file(owner) {
                    let ext_root = self.extensions_dir.clone();
                    match install_from_archive_file(&archive, &ext_root) {
                        Ok(folder) => self.install_unpacked_folder(folder),
                        Err(err) => self.notify_shell(&err, true),
                    }
                }
            }
            ShellCommand::InstallExtFolder => {
                let owner: Option<HWND> = Some(self.chrome_webview.hwnd());
                if let Some(folder) = pick_unpacked_extension_folder(owner) {
                    self.install_unpacked_folder(folder);
                }
            }
            ShellCommand::ToggleExt { id, enabled } => {
                if let Some(wv) = self.primary_profile_webview() {
                    if let Err(err) = set_profile_extension_enabled(&wv, &id, enabled) {
                        self.notify_shell(&err, true);
                    } else {
                        self.refresh_extensions_cache();
                        self.sync_shell_ui();
                    }
                }
            }
            ShellCommand::RemoveExt { id } => {
                if let Some(wv) = self.primary_profile_webview() {
                    match remove_profile_extension(&wv, &id) {
                        Ok(()) => {
                            self.ext_registry.id_to_folder.remove(&id);
                            self.ext_registry.save(&self.ext_registry_path);
                            self.refresh_extensions_cache();
                            self.sync_shell_ui();
                            self.notify_shell("Ekstensi berhasil dihapus dari profil.", false);
                        }
                        Err(err) => self.notify_shell(&err, true),
                    }
                }
            }
            ShellCommand::OpenExtPopup { url } => {
                self.drawer_open = false;
                self.relayout();
                self.toggle_extension_popup(&url);
            }
        }
    }

    fn handle_content_ipc(&mut self, _tab_id: u64, origin_url: &str, body: &str) {
        let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else {
            return;
        };
        let Some(kind) = val.get("kind").and_then(|v| v.as_str()) else {
            return;
        };

        match kind {
            "hotkey" => {
                if let Some(action) = val.get("action").and_then(|v| v.as_str()) {
                    match action {
                        "new_tab" => self.create_tab("", false),
                        "new_private_tab" => self.create_tab("", true),
                        "close_tab" => self.close_tab(self.active_tab_id),
                        "reload" => {
                            if let Some(t) = self.tabs.iter().find(|t| t.id == self.active_tab_id) {
                                let _ = t.webview.reload();
                            }
                        }
                        "focus_omnibox" => {
                            let _ = self.chrome_webview.focus();
                            let _ = self.chrome_webview.evaluate_script(
                                "window.__aegisFocusOmnibox && window.__aegisFocusOmnibox();",
                            );
                        }
                        _ => {}
                    }
                }
            }
            "cws_install" => {
                // Strictly verify origin is official Chrome Web Store before honoring install request
                let trusted_cws = Url::parse(origin_url)
                    .ok()
                    .and_then(|u| {
                        let h = u.host_str()?.to_ascii_lowercase();
                        Some(
                            u.scheme() == "https"
                                && (h == "chromewebstore.google.com" || h == "chrome.google.com"),
                        )
                    })
                    .unwrap_or(false);

                if !trusted_cws {
                    return;
                }
                if let Some(ext_id) = val.get("extId").and_then(|v| v.as_str()) {
                    if crx::is_valid_ext_id(ext_id) {
                        self.spawn_cws_download(ext_id.to_string());
                    }
                }
            }
            _ => {}
        }
    }
}

fn attach_tab_security_hooks(
    tab_id: u64,
    webview: &ICoreWebView2,
    env: &ICoreWebView2Environment,
    shield: Arc<RwLock<SecurityShield>>,
    proxy: EventLoopProxy<AppEvent>,
) {
    unsafe {
        let mut token: EventRegistrationToken = 0;
        let filter = HSTRING::from("*");
        let _ =
            webview.AddWebResourceRequestedFilter(&filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);

        let shield_net = shield.clone();
        let env_net = env.clone();
        let proxy_net = proxy.clone();
        let _ = webview.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |wv_opt, args_opt| {
                let Some(args) = args_opt else {
                    return Ok(());
                };
                let req = args.Request()?;
                let mut uri_pw = PWSTR::null();
                req.Uri(&mut uri_pw)?;
                let req_uri = take_pwstr(uri_pw);

                let page_host = wv_opt.and_then(|wv| {
                    let mut src_pw = PWSTR::null();
                    wv.Source(&mut src_pw).ok()?;
                    let src = take_pwstr(src_pw);
                    Url::parse(&src)
                        .ok()
                        .and_then(|u| u.host_str().map(str::to_string))
                });

                if shield_net
                    .read().unwrap()
                    .should_block_request(&req_uri, page_host.as_deref())
                {
                    let reason = HSTRING::from("Blocked by Aegis Shield");
                    let headers = HSTRING::from("Content-Type: text/plain\r\n");
                    if let Ok(resp) = env_net.CreateWebResourceResponse(None, 403, &reason, &headers)
                    {
                        let _ = args.SetResponse(&resp);
                        let _ = proxy_net.send_event(AppEvent::IncrementBlocked);
                    }
                }
                Ok(())
            })),
            &mut token,
        );

        let shield_nav = shield;
        let proxy_nav = proxy.clone();
        let _ = webview.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args_opt| {
                let Some(args) = args_opt else {
                    return Ok(());
                };
                let mut uri_pw = PWSTR::null();
                args.Uri(&mut uri_pw)?;
                let uri = take_pwstr(uri_pw);

                let lower = uri.trim().to_ascii_lowercase();
                if lower.starts_with("javascript:") || lower.starts_with("vbscript:") {
                    args.SetCancel(true)?;
                    return Ok(());
                }

                if let Some((clean_url, upgraded, stripped)) =
                    shield_nav.read().unwrap().sanitize_navigation_url(&uri)
                {
                    if clean_url != uri {
                        args.SetCancel(true)?;
                        let _ = proxy_nav.send_event(AppEvent::RedirectSanitized {
                            tab_id,
                            clean_url,
                            upgraded,
                            stripped,
                        });
                    }
                }
                Ok(())
            })),
            &mut token,
        );

        let proxy_src = proxy;
        let _ = webview.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |wv_opt, _| {
                if let Some(wv) = wv_opt {
                    let mut src_pw = PWSTR::null();
                    if wv.Source(&mut src_pw).is_ok() {
                        let url = take_pwstr(src_pw);
                        let _ = proxy_src.send_event(AppEvent::TabUrlChanged { tab_id, url });
                    }
                }
                Ok(())
            })),
            &mut token,
        );
    }
}

fn resolve_omnibox_input(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("aegis://newtab") {
        return "aegis://newtab".to_string();
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("chrome-extension://")
        || lower.starts_with("edge://")
    {
        return trimmed.to_string();
    }

    if lower.starts_with("localhost")
        || lower.starts_with("127.0.0.1")
        || (!trimmed.contains(' ') && trimmed.contains('.'))
    {
        if lower.starts_with("localhost") || lower.starts_with("127.0.0.1") {
            return format!("http://{trimmed}");
        }
        return format!("https://{trimmed}");
    }

    let encoded: String = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect();
    format!("https://duckduckgo.com/?q={encoded}")
}

fn app_data_root() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AegisBrowser")
}

fn locate_bundled_extension_dir() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().take(5) {
            let candidate = ancestor
                .join("bundled-extensions")
                .join("aegis-reader-zapper");
            if candidate.join("manifest.json").is_file() {
                return Some(candidate);
            }
        }
    }
    let cwd_cand = PathBuf::from("bundled-extensions").join("aegis-reader-zapper");
    if cwd_cand.join("manifest.json").is_file() {
        return Some(cwd_cand);
    }
    None
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_path)?;
        } else {
            fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}

fn run_self_test() -> Result<(), String> {
    let ver = wry::webview_version().map_err(|e| format!("WebView2 runtime error: {e}"))?;
    let temp_root = std::env::temp_dir().join("AegisBrowserSelfTest");
    let _ = fs::remove_dir_all(&temp_root);
    fs::create_dir_all(&temp_root).map_err(|e| e.to_string())?;

    let shield = SecurityShield::load_or_default(&temp_root.join("shield.json"));
    assert!(
        shield.should_block_request(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            Some("news-portal.com")
        ),
        "Tracker blocker failed"
    );
    let (sanitized, upgraded, stripped) = shield
        .sanitize_navigation_url("http://example.com/article?utm_source=ads&fbclid=123&id=42")
        .expect("Sanitizer should rewrite URL");
    assert!(upgraded);
    assert_eq!(stripped, 2);
    assert_eq!(sanitized, "https://example.com/article?id=42");

    let event_loop = EventLoopBuilder::<()>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_visible(false)
        .with_inner_size(LogicalSize::new(800.0, 600.0))
        .build(&event_loop)
        .map_err(|e| e.to_string())?;

    let mut ctx = WebContext::new(Some(temp_root.join("UserData")));
    let wv = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_browser_extensions_enabled(true)
        .with_visible(false)
        .with_html("<html><body>ok</body></html>")
        .build_as_child(&window)
        .map_err(|e| format!("Failed building WebView2: {e}"))?;

    let bundled = locate_bundled_extension_dir()
        .ok_or_else(|| "Bundled MV3 extension folder not found".to_string())?;
    let (ext_id, ext_name) = add_extension_to_profile(&wv.webview(), &bundled)?;
    let mut reg = ExtensionRegistry::default();
    reg.id_to_folder
        .insert(ext_id.clone(), bundled.to_string_lossy().into_owned());
    let listed = list_profile_extensions(&wv.webview(), &reg)?;
    assert!(
        listed.iter().any(|e| e.id == ext_id && e.enabled),
        "Installed MV3 extension missing from active profile list"
    );

    println!(
        "{}",
        serde_json::json!({
            "status": "ok",
            "chromiumRuntime": ver,
            "verifiedExtensionId": ext_id,
            "verifiedExtensionName": ext_name,
            "installedCount": listed.len(),
            "shieldHttpsUpgrade": sanitized,
        })
    );

    drop(wv);
    drop(window);
    let _ = fs::remove_dir_all(&temp_root);
    Ok(())
}

fn main() {
    if std::env::args().any(|a| a == "--self-test") {
        match run_self_test() {
            Ok(()) => std::process::exit(0),
            Err(err) => {
                eprintln!("SELF_TEST_FAILED: {err}");
                std::process::exit(1);
            }
        }
    }

    let root = app_data_root();
    let shell_data_dir = root.join("UserData").join("ChromeShell");
    let content_data_dir = root.join("UserData").join("Content");
    let extensions_dir = root.join("Extensions");
    let shield_path = root.join("shield_config.json");
    let ext_registry_path = root.join("extension_registry.json");

    let _ = fs::create_dir_all(&shell_data_dir);
    let _ = fs::create_dir_all(&content_data_dir);
    let _ = fs::create_dir_all(&extensions_dir);

    let webview_version = wry::webview_version().unwrap_or_else(|_| "158.0.4370.45".to_string());
    let shield = Arc::new(RwLock::new(SecurityShield::load_or_default(&shield_path)));
    let ext_registry = ExtensionRegistry::load(&ext_registry_path);

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Aegis Chromium Browser")
        .with_inner_size(LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(LogicalSize::new(720.0, 480.0))
        .build(&event_loop)
        .expect("Gagal membuat jendela native Aegis Browser");

    let mut shell_context = WebContext::new(Some(shell_data_dir));
    let proxy_shell = proxy.clone();
    let win_size = window.inner_size().to_logical::<f64>(window.scale_factor());

    let chrome_webview = WebViewBuilder::new_with_web_context(&mut shell_context)
        .with_bounds(Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(win_size.width, ui::CHROME_BAR_HEIGHT).into(),
        })
        .with_theme(Theme::Dark)
        .with_background_color((9, 13, 22, 255))
        .with_default_context_menus(false)
        .with_html(ui::chrome_shell_html())
        .with_ipc_handler(move |req| {
            let _ = proxy_shell.send_event(AppEvent::ShellIpc(req.into_body()));
        })
        .build_as_child(&window)
        .expect("Gagal menginisialisasi antarmuka kontrol browser");

    let content_web_context = WebContext::new(Some(content_data_dir));

    let mut app = BrowserApp {
        window,
        chrome_webview,
        content_web_context,
        shared_content_env: None,
        popup_webview: None,
        tabs: Vec::new(),
        active_tab_id: 0,
        next_tab_id: 1,
        drawer_open: false,
        shield,
        shield_path,
        ext_registry,
        ext_registry_path,
        extensions_dir,
        cached_extensions: Vec::new(),
        webview_version,
        proxy,
    };

    let startup_url = std::env::args()
        .nth(1)
        .filter(|a| !a.starts_with('-'))
        .unwrap_or_default();
    app.create_tab(&startup_url, false);
    app.seed_bundled_extension_if_needed();
    app.refresh_extensions_cache();
    app.sync_shell_ui();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. },
                ..
            } => {
                app.relayout();
            }
            Event::UserEvent(user_ev) => match user_ev {
                AppEvent::ShellIpc(raw) => app.handle_shell_command(&raw),
                AppEvent::ContentIpc {
                    tab_id,
                    origin_url,
                    body,
                } => app.handle_content_ipc(tab_id, &origin_url, &body),
                AppEvent::TabTitleChanged { tab_id, title } => {
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if tab.url != "aegis://newtab" && !title.trim().is_empty() {
                            tab.title = title.clone();
                        }
                        if tab_id == app.active_tab_id {
                            app.window
                                .set_title(&format!("{} — Aegis Chromium Browser", tab.title));
                        }
                    }
                    app.sync_shell_ui();
                }
                AppEvent::TabUrlChanged { tab_id, url } => {
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        if !url.starts_with("data:") && url != "about:blank" {
                            tab.url = url;
                        }
                    }
                    app.sync_shell_ui();
                }
                AppEvent::TabLoadingChanged { tab_id, loading } => {
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.loading = loading;
                    }
                    app.sync_shell_ui();
                }
                AppEvent::OpenNewTab { url, incognito } => {
                    app.create_tab(&url, incognito);
                }
                AppEvent::RedirectSanitized {
                    tab_id,
                    clean_url,
                    upgraded,
                    stripped,
                } => {
                    {
                        let mut sh = app.shield.write().unwrap();
                        if upgraded {
                            sh.total_https_upgrades += 1;
                        }
                        sh.total_params_stripped += stripped as u64;
                    }
                    if let Some(tab) = app.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.url = clean_url.clone();
                        let _ = tab.webview.load_url(&clean_url);
                    }
                    app.sync_shell_ui();
                }
                AppEvent::IncrementBlocked => {
                    let count = {
                        let mut sh = app.shield.write().unwrap();
                        sh.total_blocked += 1;
                        sh.total_blocked
                    };
                    if count <= 10 || count % 5 == 0 {
                        app.sync_shell_ui();
                    }
                }
                AppEvent::ExtensionPackageReady(res) => match res {
                    Ok(folder) => app.install_unpacked_folder(folder),
                    Err(err) => app.notify_shell(&err, true),
                },
            },
            _ => {}
        }
    });
}
