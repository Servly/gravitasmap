//! The Windows folder chooser, for "Add a folder" on the Detailed Logbook's start card. It only asks the player for a path (a folder to READ Journals from);
//! it opens nothing and changes nothing. Run on the thread pool, the dialog sits over the app window.
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};

/// The chosen folder's path, or None when the player cancelled (or the dialog could not open).
pub fn folder(hwnd: isize) -> Option<String> {
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| -> windows::core::Result<String> {
            let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let o = dlg.GetOptions()?;
            dlg.SetOptions(o | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            dlg.Show(if hwnd != 0 { Some(HWND(hwnd as *mut core::ffi::c_void)) } else { None })?;
            let item = dlg.GetResult()?;
            let name = item.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = name.to_string();
            CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
            Ok(s?)
        })();
        if init.is_ok() { CoUninitialize(); }
        r.ok()
    }
}
