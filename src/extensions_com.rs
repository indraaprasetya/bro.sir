use crate::crx::{LocalExtensionMeta, read_extension_manifest_meta};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2_13, ICoreWebView2BrowserExtension, ICoreWebView2Profile7,
};
use webview2_com::{
    BrowserExtensionEnableCompletedHandler, BrowserExtensionRemoveCompletedHandler,
    ProfileAddBrowserExtensionCompletedHandler, ProfileGetBrowserExtensionsCompletedHandler,
    take_pwstr, wait_with_pump,
};
use windows_core::{BOOL, HSTRING, Interface, PWSTR};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionRegistry {
    /// Maps WebView2 runtime extension ID -> unpacked folder path on disk
    pub id_to_folder: HashMap<String, String>,
    /// Tracks whether bundled starter extension has already been seeded
    pub seeded_bundled: bool,
}

impl ExtensionRegistry {
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(raw) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, raw);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledExtensionView {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub version: String,
    pub description: String,
    pub manifest_version: u32,
    pub popup_url: Option<String>,
    pub options_url: Option<String>,
    pub icon_data_url: Option<String>,
    pub folder_path: Option<String>,
    pub permissions: Vec<String>,
}

fn get_profile7(webview: &ICoreWebView2) -> Result<ICoreWebView2Profile7, String> {
    unsafe {
        let wv13: ICoreWebView2_13 = webview
            .cast()
            .map_err(|e| format!("Runtime WebView2 terlalu lama (butuh ICoreWebView2_13): {e}"))?;
        let profile = wv13
            .Profile()
            .map_err(|e| format!("Gagal mengakses profil WebView2: {e}"))?;
        profile.cast::<ICoreWebView2Profile7>().map_err(|e| {
            format!("Runtime WebView2 belum mendukung API Ekstensi (ICoreWebView2Profile7): {e}")
        })
    }
}

/// Installs an unpacked Chromium extension folder into the active WebView2 profile and returns its runtime ID & Name.
pub fn add_extension_to_profile(
    webview: &ICoreWebView2,
    unpacked_folder: &Path,
) -> Result<(String, String), String> {
    if !unpacked_folder.join("manifest.json").is_file() {
        return Err(format!(
            "Folder '{}' tidak memiliki manifest.json.",
            unpacked_folder.display()
        ));
    }

    let profile7 = get_profile7(webview)?;
    let (tx, rx) = mpsc::channel();
    let folder_h = HSTRING::from(unpacked_folder);

    unsafe {
        let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(
            move |hr, ext_opt: Option<ICoreWebView2BrowserExtension>| {
                let res = (|| -> Result<(String, String), String> {
                    hr.map_err(|e| format!("Gagal memasang ekstensi di engine Chromium: {e}"))?;
                    let ext = ext_opt.ok_or_else(|| "Objek ekstensi kosong.".to_string())?;
                    let mut id_pw = PWSTR::null();
                    ext.Id(&mut id_pw)
                        .map_err(|e| format!("Gagal membaca ID ekstensi: {e}"))?;
                    let id = take_pwstr(id_pw);

                    let mut name_pw = PWSTR::null();
                    ext.Name(&mut name_pw)
                        .map_err(|e| format!("Gagal membaca nama ekstensi: {e}"))?;
                    let name = take_pwstr(name_pw);
                    Ok((id, name))
                })();
                let _ = tx.send(res);
                Ok(())
            },
        ));

        profile7
            .AddBrowserExtension(&folder_h, &handler)
            .map_err(|e| format!("Panggilan AddBrowserExtension gagal: {e}"))?;
    }

    wait_with_pump(rx)
        .map_err(|e| format!(" Komunikasi antrean ekstensi terputus: {e}"))?
}

/// Lists all Chromium extensions currently registered in the WebView2 profile, enriched with manifest metadata.
pub fn list_profile_extensions(
    webview: &ICoreWebView2,
    registry: &ExtensionRegistry,
) -> Result<Vec<InstalledExtensionView>, String> {
    let profile7 = get_profile7(webview)?;
    let (tx, rx) = mpsc::channel();

    unsafe {
        let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(
            move |hr, list_opt| {
                let res = (|| -> Result<Vec<(String, String, bool)>, String> {
                    hr.map_err(|e| format!("Gagal mengambil daftar ekstensi: {e}"))?;
                    let Some(list) = list_opt else {
                        return Ok(Vec::new());
                    };
                    let mut count: u32 = 0;
                    list.Count(&mut count)
                        .map_err(|e| format!("Gagal membaca jumlah ekstensi: {e}"))?;

                    let mut items = Vec::with_capacity(count as usize);
                    for idx in 0..count {
                        let ext = list
                            .GetValueAtIndex(idx)
                            .map_err(|e| format!("Gagal membaca ekstensi indeks {idx}: {e}"))?;

                        let mut id_pw = PWSTR::null();
                        ext.Id(&mut id_pw)
                            .map_err(|e| format!("Gagal membaca ID ekstensi: {e}"))?;
                        let id = take_pwstr(id_pw);

                        let mut name_pw = PWSTR::null();
                        ext.Name(&mut name_pw)
                            .map_err(|e| format!("Gagal membaca nama ekstensi: {e}"))?;
                        let name = take_pwstr(name_pw);

                        let mut enabled_bool = BOOL::default();
                        ext.IsEnabled(&mut enabled_bool)
                            .map_err(|e| format!("Gagal membaca status ekstensi: {e}"))?;

                        items.push((id, name, enabled_bool.as_bool()));
                    }
                    Ok(items)
                })();
                let _ = tx.send(res);
                Ok(())
            },
        ));

        profile7
            .GetBrowserExtensions(&handler)
            .map_err(|e| format!("Panggilan GetBrowserExtensions gagal: {e}"))?;
    }

    let raw_items =
        wait_with_pump(rx).map_err(|e| format!("Gagal menunggu daftar ekstensi: {e}"))??;

    let mut views = Vec::new();
    for (id, runtime_name, enabled) in raw_items {
        // Filter internal Edge/WebView2 built-in hidden extensions (such as WebView2 PDF/Clipboard internals) unless registered or user-visible
        if is_internal_system_extension(&id, &runtime_name)
            && !registry.id_to_folder.contains_key(&id)
        {
            continue;
        }

        let meta: Option<LocalExtensionMeta> = registry
            .id_to_folder
            .get(&id)
            .map(PathBuf::from)
            .and_then(|p| read_extension_manifest_meta(&p));

        let popup_url = meta
            .as_ref()
            .and_then(|m| m.popup_rel_path.as_ref())
            .map(|rel| format!("chrome-extension://{id}/{rel}"));

        let options_url = meta
            .as_ref()
            .and_then(|m| m.options_rel_path.as_ref())
            .map(|rel| format!("chrome-extension://{id}/{rel}"));

        views.push(InstalledExtensionView {
            id: id.clone(),
            name: meta
                .as_ref()
                .map(|m| m.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or(runtime_name),
            enabled,
            version: meta
                .as_ref()
                .map(|m| m.version.clone())
                .unwrap_or_else(|| "1.0".to_string()),
            description: meta
                .as_ref()
                .map(|m| m.description.clone())
                .unwrap_or_default(),
            manifest_version: meta.as_ref().map(|m| m.manifest_version).unwrap_or(3),
            popup_url,
            options_url,
            icon_data_url: meta.as_ref().and_then(|m| m.icon_data_url.clone()),
            folder_path: registry.id_to_folder.get(&id).cloned(),
            permissions: meta
                .as_ref()
                .map(|m| m.permissions.clone())
                .unwrap_or_default(),
        });
    }

    Ok(views)
}

pub fn set_profile_extension_enabled(
    webview: &ICoreWebView2,
    target_id: &str,
    enabled: bool,
) -> Result<(), String> {
    let ext = find_runtime_extension(webview, target_id)?;
    let (tx, rx) = mpsc::channel();
    unsafe {
        let handler = BrowserExtensionEnableCompletedHandler::create(Box::new(move |hr| {
            let _ = tx.send(hr.map_err(|e| format!("Gagal mengubah status ekstensi: {e}")));
            Ok(())
        }));
        ext.Enable(enabled, &handler)
            .map_err(|e| format!("Panggilan Enable gagal: {e}"))?;
    }
    wait_with_pump(rx).map_err(|e| format!("Antrean Enable terputus: {e}"))?
}

pub fn remove_profile_extension(webview: &ICoreWebView2, target_id: &str) -> Result<(), String> {
    let ext = find_runtime_extension(webview, target_id)?;
    let (tx, rx) = mpsc::channel();
    unsafe {
        let handler = BrowserExtensionRemoveCompletedHandler::create(Box::new(move |hr| {
            let _ = tx.send(hr.map_err(|e| format!("Gagal menghapus ekstensi: {e}")));
            Ok(())
        }));
        ext.Remove(&handler)
            .map_err(|e| format!("Panggilan Remove gagal: {e}"))?;
    }
    wait_with_pump(rx).map_err(|e| format!("Antrean Remove terputus: {e}"))?
}

fn find_runtime_extension(
    webview: &ICoreWebView2,
    target_id: &str,
) -> Result<ICoreWebView2BrowserExtension, String> {
    let profile7 = get_profile7(webview)?;
    let (tx, rx) = mpsc::channel();
    let needle = target_id.to_string();

    unsafe {
        let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(
            move |hr, list_opt| {
                let res = (|| -> Result<ICoreWebView2BrowserExtension, String> {
                    hr.map_err(|e| format!("Gagal membaca daftar ekstensi: {e}"))?;
                    let list = list_opt.ok_or_else(|| "Daftar ekstensi kosong.".to_string())?;
                    let mut count: u32 = 0;
                    list.Count(&mut count)
                        .map_err(|e| format!("Gagal membaca jumlah ekstensi: {e}"))?;
                    for idx in 0..count {
                        let ext = list
                            .GetValueAtIndex(idx)
                            .map_err(|e| format!("Gagal membaca ekstensi: {e}"))?;
                        let mut id_pw = PWSTR::null();
                        ext.Id(&mut id_pw)
                            .map_err(|e| format!("Gagal membaca ID: {e}"))?;
                        let id = take_pwstr(id_pw);
                        if id == needle {
                            return Ok(ext);
                        }
                    }
                    Err(format!("Ekstensi dengan ID '{needle}' tidak ditemukan."))
                })();
                let _ = tx.send(res);
                Ok(())
            },
        ));
        profile7
            .GetBrowserExtensions(&handler)
            .map_err(|e| format!("GetBrowserExtensions gagal: {e}"))?;
    }

    wait_with_pump(rx).map_err(|e| format!("Gagal menunggu pencarian ekstensi: {e}"))?
}

fn is_internal_system_extension(id: &str, name: &str) -> bool {
    let lower_name = name.to_ascii_lowercase();
    id == "ahfgeienlihckogmohjhadlkjgocpleb" // Web Store internal
        || id == "mhjfbmdgcfjbbpaeojofohoefgiehjai" // Chromium PDF Viewer internal
        || lower_name.contains("microsoft clipboard extension")
        || lower_name.contains("edge pdf")
}
