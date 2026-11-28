use base64::Engine;
use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use url::Url;
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest,
};
use windows_core::{HSTRING, PCWSTR};

const MAX_DOWNLOAD_BYTES: usize = 128 * 1024 * 1024;
const MAX_UNPACKED_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalExtensionMeta {
    pub folder_path: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub manifest_version: u32,
    pub popup_rel_path: Option<String>,
    pub options_rel_path: Option<String>,
    pub icon_data_url: Option<String>,
    pub permissions: Vec<String>,
}

/// Extracts a valid 32-character Chromium extension ID (`[a-p]{32}`) from a raw ID or Chrome Web Store URL.
pub fn parse_cws_extension_id(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if is_valid_ext_id(trimmed) {
        return Some(trimmed.to_ascii_lowercase());
    }

    if let Ok(parsed) = Url::parse(trimmed) {
        if let Some(segments) = parsed.path_segments() {
            for seg in segments.rev() {
                let candidate = seg.trim();
                if is_valid_ext_id(candidate) {
                    return Some(candidate.to_ascii_lowercase());
                }
            }
        }
    }

    None
}

pub fn is_valid_ext_id(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() && (b'a'..=b'p').contains(&b)
                || b.is_ascii_uppercase() && (b'A'..=b'P').contains(&b))
}

/// Downloads a Chrome Web Store extension `.crx` package and extracts it to `extensions_root/<ext_id>`.
pub fn install_from_cws(
    cws_input: &str,
    extensions_root: &Path,
    browser_version: &str,
) -> Result<PathBuf, String> {
    let chrom_ver = browser_version
        .split_whitespace()
        .next()
        .filter(|v| !v.is_empty())
        .unwrap_or("158.0.4370.45");

    let (download_url, folder_slug) = if let Some(ext_id) = parse_cws_extension_id(cws_input) {
        let cws_url = format!(
            "https://clients2.google.com/service/update2/crx?response=redirect&acceptformat=crx2,crx3&prodversion={chrom_ver}&x=id%3D{ext_id}%26installsource%3Dondemand%26uc"
        );
        (cws_url, ext_id)
    } else if cws_input.trim().starts_with("https://")
        && (cws_input.trim().ends_with(".crx") || cws_input.trim().ends_with(".zip"))
    {
        let mut hasher = Sha256::new();
        hasher.update(cws_input.trim().as_bytes());
        let hex_short = hex_encode(&hasher.finalize()[..8]);
        (cws_input.trim().to_string(), format!("remote-{hex_short}"))
    } else {
        return Err(
            "Masukkan URL Chrome Web Store, ID Ekstensi 32 karakter (a-p), atau URL HTTPS file .crx/.zip."
                .to_string(),
        );
    };

    let bytes = download_https_bytes(&download_url)?;
    if bytes.is_empty() {
        return Err(
            "Server Chrome Web Store mengembalikan respons kosong (ekstensi mungkin tidak publik atau khusus OS lain)."
                .to_string(),
        );
    }

    let zip_slice = strip_crx_header(&bytes)?;
    let target_dir = extensions_root.join(&folder_slug);
    if target_dir.exists() {
        let _ = fs::remove_dir_all(&target_dir);
    }
    fs::create_dir_all(&target_dir).map_err(|e| format!("Gagal membuat folder ekstensi: {e}"))?;

    extract_zip_bytes(zip_slice, &target_dir)?;
    let resolved_dir = resolve_manifest_root(&target_dir)?;
    Ok(resolved_dir)
}

/// Unpacks a local `.crx` or `.zip` file into `extensions_root/<slug>` and returns the manifest root path.
pub fn install_from_archive_file(
    archive_path: &Path,
    extensions_root: &Path,
) -> Result<PathBuf, String> {
    let bytes =
        fs::read(archive_path).map_err(|e| format!("Gagal membaca paket ekstensi lokal: {e}"))?;
    let zip_slice = strip_crx_header(&bytes)?;

    let stem = archive_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom-ext")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect::<String>();

    let mut hasher = Sha256::new();
    hasher.update(&bytes[..bytes.len().min(4096)]);
    let suffix = hex_encode(&hasher.finalize()[..4]);

    let target_dir = extensions_root.join(format!("{stem}-{suffix}"));
    if target_dir.exists() {
        let _ = fs::remove_dir_all(&target_dir);
    }
    fs::create_dir_all(&target_dir).map_err(|e| format!("Gagal menyiapkan folder tujuan: {e}"))?;

    extract_zip_bytes(zip_slice, &target_dir)?;
    resolve_manifest_root(&target_dir)
}

/// Strips CRX2 or CRX3 header and returns the embedded ZIP slice, or returns the input slice if already a ZIP.
pub fn strip_crx_header(bytes: &[u8]) -> Result<&[u8], String> {
    if bytes.len() < 4 {
        return Err("Ukuran paket ekstensi terlalu kecil / rusak.".to_string());
    }

    if &bytes[0..4] == b"PK\x03\x04" || &bytes[0..4] == b"PK\x05\x06" {
        return Ok(bytes);
    }

    if &bytes[0..4] != b"Cr24" {
        return Err(
            "Format paket tidak dikenali (bukan arsip .crx maupun .zip Chromium yang valid)."
                .to_string(),
        );
    }

    if bytes.len() < 12 {
        return Err("Header CRX terpotong.".to_string());
    }

    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let zip_offset = match version {
        3 => {
            let header_len =
                u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            12usize
                .checked_add(header_len)
                .ok_or_else(|| "Overflow panjang header CRX3.".to_string())?
        }
        2 => {
            if bytes.len() < 16 {
                return Err("Header CRX2 terpotong.".to_string());
            }
            let pubkey_len =
                u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            let sig_len =
                u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
            16usize
                .checked_add(pubkey_len)
                .and_then(|v| v.checked_add(sig_len))
                .ok_or_else(|| "Overflow panjang header CRX2.".to_string())?
        }
        other => {
            return Err(format!("Versi header CRX ({other}) tidak didukung."));
        }
    };

    if zip_offset >= bytes.len() {
        return Err("Offset payload ZIP CRX melebihi ukuran file.".to_string());
    }

    let zip_slice = &bytes[zip_offset..];
    if zip_slice.len() < 4 || (&zip_slice[0..4] != b"PK\x03\x04" && &zip_slice[0..4] != b"PK\x05\x06")
    {
        return Err("Payload ZIP di dalam file CRX tidak valid.".to_string());
    }

    Ok(zip_slice)
}

/// Safe Central-Directory ZIP extractor supporting Stored (0) & Deflate (8) with Zip-Slip & Zip-Bomb protection.
pub fn extract_zip_bytes(zip_bytes: &[u8], out_dir: &Path) -> Result<(), String> {
    let eocd_pos = find_eocd(zip_bytes)
        .ok_or_else(|| "Direktori tengah arsip ZIP (EOCD) tidak ditemukan.".to_string())?;

    let total_entries = u16::from_le_bytes([zip_bytes[eocd_pos + 10], zip_bytes[eocd_pos + 11]]) as usize;
    let cd_size = u32::from_le_bytes([
        zip_bytes[eocd_pos + 12],
        zip_bytes[eocd_pos + 13],
        zip_bytes[eocd_pos + 14],
        zip_bytes[eocd_pos + 15],
    ]) as usize;
    let cd_offset = u32::from_le_bytes([
        zip_bytes[eocd_pos + 16],
        zip_bytes[eocd_pos + 17],
        zip_bytes[eocd_pos + 18],
        zip_bytes[eocd_pos + 19],
    ]) as usize;

    if cd_offset.saturating_add(cd_size) > zip_bytes.len() {
        return Err("Batas Central Directory ZIP korup.".to_string());
    }

    let mut cursor = cd_offset;
    let mut cumulative_bytes = 0usize;

    for _ in 0..total_entries {
        if cursor + 46 > zip_bytes.len() {
            return Err("Entri Central Directory ZIP terpotong.".to_string());
        }
        let sig = u32::from_le_bytes([
            zip_bytes[cursor],
            zip_bytes[cursor + 1],
            zip_bytes[cursor + 2],
            zip_bytes[cursor + 3],
        ]);
        if sig != 0x0201_4b50 {
            return Err("Signature Central Directory ZIP tidak cocok.".to_string());
        }

        let compression_method =
            u16::from_le_bytes([zip_bytes[cursor + 10], zip_bytes[cursor + 11]]);
        let expected_crc32 = u32::from_le_bytes([
            zip_bytes[cursor + 16],
            zip_bytes[cursor + 17],
            zip_bytes[cursor + 18],
            zip_bytes[cursor + 19],
        ]);
        let compressed_size = u32::from_le_bytes([
            zip_bytes[cursor + 20],
            zip_bytes[cursor + 21],
            zip_bytes[cursor + 22],
            zip_bytes[cursor + 23],
        ]) as usize;
        let uncompressed_size = u32::from_le_bytes([
            zip_bytes[cursor + 24],
            zip_bytes[cursor + 25],
            zip_bytes[cursor + 26],
            zip_bytes[cursor + 27],
        ]) as usize;
        let name_len =
            u16::from_le_bytes([zip_bytes[cursor + 28], zip_bytes[cursor + 29]]) as usize;
        let extra_len =
            u16::from_le_bytes([zip_bytes[cursor + 30], zip_bytes[cursor + 31]]) as usize;
        let comment_len =
            u16::from_le_bytes([zip_bytes[cursor + 32], zip_bytes[cursor + 33]]) as usize;
        let local_header_offset = u32::from_le_bytes([
            zip_bytes[cursor + 42],
            zip_bytes[cursor + 43],
            zip_bytes[cursor + 44],
            zip_bytes[cursor + 45],
        ]) as usize;

        let name_start = cursor + 46;
        let name_end = name_start + name_len;
        if name_end + extra_len + comment_len > zip_bytes.len() {
            return Err("Nama entri ZIP melebihi batas buffer.".to_string());
        }

        let raw_name = String::from_utf8_lossy(&zip_bytes[name_start..name_end]).to_string();
        cursor = name_end + extra_len + comment_len;

        // Skip _metadata folder (Chrome Web Store verified_contents.json signature metadata can conflict on local load)
        let normalized_name = raw_name.replace('\\', "/");
        if normalized_name == "_metadata" || normalized_name.starts_with("_metadata/") {
            continue;
        }

        let safe_rel = sanitize_relative_zip_path(&normalized_name)?;
        if safe_rel.as_os_str().is_empty() {
            continue;
        }

        let dest_path = out_dir.join(&safe_rel);
        if normalized_name.ends_with('/') {
            fs::create_dir_all(&dest_path)
                .map_err(|e| format!("Gagal membuat direktori {}: {e}", dest_path.display()))?;
            continue;
        }

        cumulative_bytes = cumulative_bytes.saturating_add(uncompressed_size);
        if cumulative_bytes > MAX_UNPACKED_BYTES {
            return Err("Ukuran ekstraksi ekstensi melampaui batas aman (256 MB).".to_string());
        }

        if local_header_offset + 30 > zip_bytes.len() {
            return Err("Offset local file header ZIP tidak valid.".to_string());
        }
        let local_sig = u32::from_le_bytes([
            zip_bytes[local_header_offset],
            zip_bytes[local_header_offset + 1],
            zip_bytes[local_header_offset + 2],
            zip_bytes[local_header_offset + 3],
        ]);
        if local_sig != 0x0403_4b50 {
            return Err("Signature local file header ZIP tidak valid.".to_string());
        }

        let local_name_len = u16::from_le_bytes([
            zip_bytes[local_header_offset + 26],
            zip_bytes[local_header_offset + 27],
        ]) as usize;
        let local_extra_len = u16::from_le_bytes([
            zip_bytes[local_header_offset + 28],
            zip_bytes[local_header_offset + 29],
        ]) as usize;

        let data_start = local_header_offset + 30 + local_name_len + local_extra_len;
        let data_end = data_start.saturating_add(compressed_size);
        if data_end > zip_bytes.len() {
            return Err("Data terkompresi ZIP terpotong.".to_string());
        }

        let compressed_slice = &zip_bytes[data_start..data_end];
        let decoded = match compression_method {
            0 => compressed_slice.to_vec(),
            8 => {
                let decoder = DeflateDecoder::new(compressed_slice);
                let mut buf = Vec::with_capacity(uncompressed_size.min(16 * 1024 * 1024));
                decoder
                    .take((MAX_UNPACKED_BYTES as u64) + 1)
                    .read_to_end(&mut buf)
                    .map_err(|e| format!("Gagal mendekompresi file {normalized_name}: {e}"))?;
                buf
            }
            other => {
                return Err(format!(
                    "Metode kompresi ZIP ({other}) pada {normalized_name} tidak didukung."
                ));
            }
        };

        if decoded.len() > MAX_UNPACKED_BYTES {
            return Err("Ukuran dekompresi file melampaui batas aman.".to_string());
        }

        let actual_crc = crc32fast::hash(&decoded);
        if expected_crc32 != 0 && actual_crc != expected_crc32 {
            return Err(format!("Checksum CRC32 gagal pada file {normalized_name}."));
        }

        if let Some(parent) = dest_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Gagal membuat folder {}: {e}", parent.display()))?;
        }
        fs::write(&dest_path, &decoded)
            .map_err(|e| format!("Gagal menulis file {}: {e}", dest_path.display()))?;
    }

    Ok(())
}

fn find_eocd(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 22 {
        return None;
    }
    let min_pos = bytes.len().saturating_sub(22 + 65535);
    let mut pos = bytes.len() - 22;
    loop {
        if &bytes[pos..pos + 4] == b"PK\x05\x06" {
            return Some(pos);
        }
        if pos == min_pos {
            break;
        }
        pos -= 1;
    }
    None
}

fn sanitize_relative_zip_path(raw: &str) -> Result<PathBuf, String> {
    let mut clean = PathBuf::new();
    for comp in Path::new(raw).components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Path berbahaya di dalam arsip ekstensi ditolak: {raw}"));
            }
        }
    }
    Ok(clean)
}

fn resolve_manifest_root(extracted_dir: &Path) -> Result<PathBuf, String> {
    if extracted_dir.join("manifest.json").is_file() {
        return Ok(extracted_dir.to_path_buf());
    }

    if let Ok(entries) = fs::read_dir(extracted_dir) {
        let subdirs: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.is_dir())
            .collect();
        if subdirs.len() == 1 && subdirs[0].join("manifest.json").is_file() {
            return Ok(subdirs[0].clone());
        }
    }

    Err("File manifest.json tidak ditemukan di dalam paket ekstensi.".to_string())
}

/// Reads `manifest.json` (MV2 / MV3), resolves `_locales` messages, and encodes icon to base64 data URI.
pub fn read_extension_manifest_meta(folder: &Path) -> Option<LocalExtensionMeta> {
    let manifest_raw = fs::read_to_string(folder.join("manifest.json")).ok()?;
    let manifest: Value = serde_json::from_str(&manifest_raw).ok()?;

    let default_locale = manifest
        .get("default_locale")
        .and_then(|v| v.as_str())
        .unwrap_or("en");
    let locale_map = load_locale_messages(folder, default_locale);

    let raw_name = manifest
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Chromium Extension");
    let name = resolve_i18n_placeholder(raw_name, &locale_map);

    let version = manifest
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.0")
        .to_string();

    let raw_desc = manifest
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let description = resolve_i18n_placeholder(raw_desc, &locale_map);

    let manifest_version = manifest
        .get("manifest_version")
        .and_then(|v| v.as_u64())
        .unwrap_or(3) as u32;

    let popup_rel_path = manifest
        .pointer("/action/default_popup")
        .or_else(|| manifest.pointer("/browser_action/default_popup"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim_start_matches('/').to_string())
        .filter(|s| !s.is_empty());

    let options_rel_path = manifest
        .pointer("/options_ui/page")
        .or_else(|| manifest.get("options_page"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim_start_matches('/').to_string())
        .filter(|s| !s.is_empty());

    let icon_rel = pick_best_icon_path(&manifest);
    let icon_data_url = icon_rel.and_then(|rel| encode_icon_file(&folder.join(rel)));

    let mut permissions = Vec::new();
    if let Some(arr) = manifest.get("permissions").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(p) = item.as_str() {
                permissions.push(p.to_string());
            }
        }
    }

    Some(LocalExtensionMeta {
        folder_path: folder.to_string_lossy().into_owned(),
        name,
        version,
        description,
        manifest_version,
        popup_rel_path,
        options_rel_path,
        icon_data_url,
        permissions,
    })
}

fn load_locale_messages(folder: &Path, locale: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let candidates = [locale, "en", "en_US", "id"];
    for cand in candidates {
        let msg_path = folder.join("_locales").join(cand).join("messages.json");
        if let Ok(raw) = fs::read_to_string(&msg_path) {
            if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&raw) {
                for (k, v) in obj {
                    if let Some(m) = v.get("message").and_then(|m| m.as_str()) {
                        map.insert(k.to_ascii_lowercase(), m.to_string());
                    }
                }
                if !map.is_empty() {
                    break;
                }
            }
        }
    }
    map
}

fn resolve_i18n_placeholder(raw: &str, messages: &HashMap<String, String>) -> String {
    let trimmed = raw.trim();
    if let Some(stripped) = trimmed
        .strip_prefix("__MSG_")
        .and_then(|s| s.strip_suffix("__"))
    {
        if let Some(found) = messages.get(&stripped.to_ascii_lowercase()) {
            return found.clone();
        }
    }
    trimmed.to_string()
}

fn pick_best_icon_path(manifest: &Value) -> Option<String> {
    for ptr in [
        "/icons/48",
        "/icons/32",
        "/icons/64",
        "/icons/128",
        "/icons/16",
        "/action/default_icon/48",
        "/action/default_icon/32",
        "/action/default_icon/16",
        "/browser_action/default_icon/48",
        "/browser_action/default_icon/32",
    ] {
        if let Some(s) = manifest.pointer(ptr).and_then(|v| v.as_str()) {
            return Some(s.trim_start_matches('/').to_string());
        }
    }
    for ptr in ["/action/default_icon", "/browser_action/default_icon"] {
        if let Some(s) = manifest.pointer(ptr).and_then(|v| v.as_str()) {
            return Some(s.trim_start_matches('/').to_string());
        }
    }
    None
}

fn encode_icon_file(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() > 512 * 1024 {
        return None;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        _ => "image/png",
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(format!("data:{mime};base64,{b64}"))
}

/// Downloads bytes over HTTPS using native Windows Schannel TLS (`WinHttp`).
pub fn download_https_bytes(url_str: &str) -> Result<Vec<u8>, String> {
    let parsed = Url::parse(url_str).map_err(|e| format!("URL unduhan tidak valid: {e}"))?;
    if parsed.scheme() != "https" {
        return Err("Unduhan ekstensi mewajibkan koneksi terenkripsi HTTPS.".to_string());
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| "Host URL tidak ditemukan.".to_string())?;
    let port = parsed.port_or_known_default().unwrap_or(443);
    let mut path_and_query = parsed.path().to_string();
    if let Some(q) = parsed.query() {
        path_and_query.push('?');
        path_and_query.push_str(q);
    }

    unsafe {
        let user_agent = HSTRING::from(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/158.0.0.0 Safari/537.36",
        );
        let h_session = WinHttpOpen(
            &user_agent,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return Err("Gagal menginisialisasi sesi jaringan WinHTTP.".to_string());
        }

        let host_w = HSTRING::from(host);
        let h_connect = WinHttpConnect(h_session, &host_w, port, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err(format!("Gagal terhubung ke host {host}."));
        }

        let verb = HSTRING::from("GET");
        let object_w = HSTRING::from(path_and_query);
        let h_request = WinHttpOpenRequest(
            h_connect,
            &verb,
            &object_w,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_request.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("Gagal membuat request HTTPS.".to_string());
        }

        let send_res = WinHttpSendRequest(h_request, None, None, 0, 0, 0);
        if let Err(err) = send_res {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err(format!("Gagal mengirim request unduhan ekstensi: {err}"));
        }

        if let Err(err) = WinHttpReceiveResponse(h_request, std::ptr::null_mut()) {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err(format!("Gagal menerima respons server ekstensi: {err}"));
        }

        let mut status_code: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let mut header_idx: u32 = 0;
        WinHttpQueryHeaders(
            h_request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status_code as *mut u32).cast()),
            &mut status_len,
            &mut header_idx,
        )
        .map_err(|e| format!("Gagal membaca kode status HTTP: {e}"))?;

        if !(200..300).contains(&status_code) {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err(format!(
                "Server mengembalikan HTTP {status_code} saat mengunduh paket ekstensi."
            ));
        }

        let mut output = Vec::new();
        loop {
            let mut avail: u32 = 0;
            WinHttpQueryDataAvailable(h_request, &mut avail)
                .map_err(|e| format!("Gagal memeriksa data unduhan: {e}"))?;
            if avail == 0 {
                break;
            }
            if output.len().saturating_add(avail as usize) > MAX_DOWNLOAD_BYTES {
                let _ = WinHttpCloseHandle(h_request);
                let _ = WinHttpCloseHandle(h_connect);
                let _ = WinHttpCloseHandle(h_session);
                return Err("Ukuran unduhan ekstensi melebihi batas maksimum 128 MB.".to_string());
            }

            let mut chunk = vec![0u8; avail as usize];
            let mut read_bytes: u32 = 0;
            WinHttpReadData(
                h_request,
                chunk.as_mut_ptr().cast(),
                avail,
                &mut read_bytes,
            )
            .map_err(|e| format!("Gagal membaca stream unduhan: {e}"))?;
            output.extend_from_slice(&chunk[..read_bytes as usize]);
        }

        let _ = WinHttpCloseHandle(h_request);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
        Ok(output)
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    const LUT: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(LUT[(b >> 4) as usize] as char);
        out.push(LUT[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cws_urls_and_raw_ids() {
        assert_eq!(
            parse_cws_extension_id("ddkjiahejlhfcafbddmgiahcphecmpfh").as_deref(),
            Some("ddkjiahejlhfcafbddmgiahcphecmpfh")
        );
        assert_eq!(
            parse_cws_extension_id(
                "https://chromewebstore.google.com/detail/ublock-origin-lite/ddkjiahejlhfcafbddmgiahcphecmpfh?hl=id"
            )
            .as_deref(),
            Some("ddkjiahejlhfcafbddmgiahcphecmpfh")
        );
        assert_eq!(
            parse_cws_extension_id(
                "https://chrome.google.com/webstore/detail/dark-reader/eimadpbcbfnmbkopoojfekhnkhdbieeh"
            )
            .as_deref(),
            Some("eimadpbcbfnmbkopoojfekhnkhdbieeh")
        );
        assert!(parse_cws_extension_id("https://example.com/not-an-ext").is_none());
    }

    #[test]
    fn strips_crx3_and_crx2_headers() {
        let fake_zip = b"PK\x03\x04minimalzippayload";

        // CRX3: "Cr24" + version(3) + header_len(6) + 6 header bytes + zip
        let mut crx3 = Vec::new();
        crx3.extend_from_slice(b"Cr24");
        crx3.extend_from_slice(&3u32.to_le_bytes());
        crx3.extend_from_slice(&6u32.to_le_bytes());
        crx3.extend_from_slice(b"123456");
        crx3.extend_from_slice(fake_zip);
        assert_eq!(strip_crx_header(&crx3).unwrap(), fake_zip);

        // CRX2: "Cr24" + version(2) + pubkey_len(4) + sig_len(5) + 9 bytes + zip
        let mut crx2 = Vec::new();
        crx2.extend_from_slice(b"Cr24");
        crx2.extend_from_slice(&2u32.to_le_bytes());
        crx2.extend_from_slice(&4u32.to_le_bytes());
        crx2.extend_from_slice(&5u32.to_le_bytes());
        crx2.extend_from_slice(b"abcd12345");
        crx2.extend_from_slice(fake_zip);
        assert_eq!(strip_crx_header(&crx2).unwrap(), fake_zip);
    }

    #[test]
    fn rejects_zip_slip_traversal() {
        assert!(sanitize_relative_zip_path("../evil.dll").is_err());
        assert!(sanitize_relative_zip_path("icons/../../evil.js").is_err());
        assert_eq!(
            sanitize_relative_zip_path("icons/icon48.png").unwrap(),
            PathBuf::from("icons").join("icon48.png")
        );
    }
}
