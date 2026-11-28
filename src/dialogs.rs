use std::path::PathBuf;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog,
    IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows_core::{HSTRING, PCWSTR};

pub fn pick_unpacked_extension_folder(owner: Option<HWND>) -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut opts = dialog.GetOptions().ok()?;
        opts = opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        dialog.SetOptions(opts).ok()?;
        let title = HSTRING::from("Pilih Folder Unpacked Ekstensi Chromium (berisi manifest.json)");
        let _ = dialog.SetTitle(&title);

        dialog.Show(owner).ok()?;
        let item = dialog.GetResult().ok()?;
        let raw_pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path_str = raw_pwstr.to_string().ok();
        CoTaskMemFree(Some(raw_pwstr.0.cast()));
        path_str.map(PathBuf::from)
    }
}

pub fn pick_extension_archive_file(owner: Option<HWND>) -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut opts = dialog.GetOptions().ok()?;
        opts = opts | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        dialog.SetOptions(opts).ok()?;

        let title = HSTRING::from("Pilih Paket Ekstensi Chromium (.crx atau .zip)");
        let _ = dialog.SetTitle(&title);

        let filter_name = HSTRING::from("Paket Ekstensi Chromium (*.crx; *.zip)");
        let filter_spec = HSTRING::from("*.crx;*.zip");
        let specs = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(filter_name.as_ptr()),
            pszSpec: PCWSTR(filter_spec.as_ptr()),
        }];
        let _ = dialog.SetFileTypes(&specs);

        dialog.Show(owner).ok()?;
        let item = dialog.GetResult().ok()?;
        let raw_pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path_str = raw_pwstr.to_string().ok();
        CoTaskMemFree(Some(raw_pwstr.0.cast()));
        path_str.map(PathBuf::from)
    }
}
