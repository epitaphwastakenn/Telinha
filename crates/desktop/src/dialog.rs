//! The native Windows file dialogs (`IFileOpenDialog` / `IFileSaveDialog`), without a
//! crate for them. Each runs on a thread of its own (a single-threaded COM apartment),
//! owned by the main window so it stays on top of it.

use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            CoUninitialize,
        },
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT,
            FOS_PATHMUSTEXIST, FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog,
            IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
        },
    },
    core::{HSTRING, PCWSTR},
};

/// A kind of file the dialog lists: its name, and its patterns ("*.png;*.jpg").
pub type Filter<'a> = (&'a str, &'a str);

/// Pictures the app reads.
pub const PICTURES: Filter<'static> = ("Imagens", "*.png;*.jpg;*.jpeg;*.jfif;*.webp;*.gif;*.bmp;*.tif;*.tiff;*.ico");

/// The main window's handle (as a number, so it can cross threads).
pub fn parent(app: &AppHandle) -> isize {
    app.get_webview_window("main").and_then(|window| window.hwnd().ok()).map_or(0, |hwnd| hwnd.0 as isize)
}

/// `HRESULT_FROM_WIN32(ERROR_CANCELLED)`: the dialog was dismissed.
const CANCELLED: i32 = 0x800704C7u32 as i32;

struct Com;

impl Com {
    fn start() -> Result<Self, String> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok().map_err(|e| e.message())?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn path_of(item: &IShellItem) -> Result<PathBuf, String> {
    unsafe {
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|e| e.message())?;
        let path = PathBuf::from(String::from_utf16_lossy(name.as_wide()));
        CoTaskMemFree(Some(name.0 as *const _));
        Ok(path)
    }
}

/// Sets what both dialogs share: title, filters, and the folder it opens in.
fn prepare(dialog: &IFileDialog, title: &str, filters: &[Filter], folder: Option<&Path>) -> Result<(), String> {
    let wide = |text: &str| HSTRING::from(text);
    let names: Vec<HSTRING> = filters.iter().map(|(name, _)| wide(name)).collect();
    let patterns: Vec<HSTRING> = filters.iter().map(|(_, pattern)| wide(pattern)).collect();
    let specs: Vec<COMDLG_FILTERSPEC> = names
        .iter()
        .zip(&patterns)
        .map(|(name, pattern)| COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(pattern.as_ptr()) })
        .collect();
    unsafe {
        dialog.SetTitle(&wide(title)).map_err(|e| e.message())?;
        if !specs.is_empty() {
            dialog.SetFileTypes(&specs).map_err(|e| e.message())?;
        }
        if let Some(folder) = folder.filter(|folder| folder.is_dir()) {
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&wide(&folder.to_string_lossy()), None) {
                let _ = dialog.SetFolder(&item);
            }
        }
    }
    Ok(())
}

fn show(dialog: &IFileDialog, parent: isize) -> Result<bool, String> {
    let owner = (parent != 0).then(|| HWND(parent as *mut _));
    match unsafe { dialog.Show(owner) } {
        Ok(()) => Ok(true),
        Err(error) if error.code().0 == CANCELLED => Ok(false),
        Err(error) => Err(error.message()),
    }
}

/// Asks for one file (or several): the chosen paths, none when it is dismissed.
pub fn open(parent: isize, title: &str, filters: &[Filter], multiple: bool) -> Result<Vec<PathBuf>, String> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let _com = Com::start()?;
                let dialog: IFileOpenDialog =
                    unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }.map_err(|e| e.message())?;
                let base: IFileDialog = windows::core::Interface::cast(&dialog).map_err(|e| e.message())?;
                prepare(&base, title, filters, None)?;
                unsafe {
                    let mut options = base.GetOptions().map_err(|e| e.message())?;
                    options |= FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
                    if multiple {
                        options |= FOS_ALLOWMULTISELECT;
                    }
                    base.SetOptions(options).map_err(|e| e.message())?;
                }
                if !show(&base, parent)? {
                    return Ok(Vec::new());
                }
                let items = unsafe { dialog.GetResults() }.map_err(|e| e.message())?;
                let count = unsafe { items.GetCount() }.map_err(|e| e.message())?;
                (0..count)
                    .map(|index| path_of(&unsafe { items.GetItemAt(index) }.map_err(|e| e.message())?))
                    .collect()
            })
            .join()
            .unwrap_or_else(|_| Err("o seletor de arquivos falhou".into()))
    })
}

/// Asks where to save a file, starting in `folder` with `name`: the path, none when it is
/// dismissed.
pub fn save(
    parent: isize,
    title: &str,
    folder: Option<&Path>,
    name: &str,
    filters: &[Filter],
) -> Result<Option<PathBuf>, String> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let _com = Com::start()?;
                let dialog: IFileSaveDialog =
                    unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER) }.map_err(|e| e.message())?;
                let base: IFileDialog = windows::core::Interface::cast(&dialog).map_err(|e| e.message())?;
                prepare(&base, title, filters, folder)?;
                unsafe {
                    let options = base.GetOptions().map_err(|e| e.message())?;
                    base.SetOptions(options | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_OVERWRITEPROMPT)
                        .map_err(|e| e.message())?;
                    base.SetFileName(&HSTRING::from(name)).map_err(|e| e.message())?;
                    if let Some(extension) = Path::new(name).extension().and_then(|e| e.to_str()) {
                        let _ = base.SetDefaultExtension(&HSTRING::from(extension));
                    }
                }
                if !show(&base, parent)? {
                    return Ok(None);
                }
                let item = unsafe { base.GetResult() }.map_err(|e| e.message())?;
                path_of(&item).map(Some)
            })
            .join()
            .unwrap_or_else(|_| Err("o seletor de arquivos falhou".into()))
    })
}
