use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use cef::{
    CefString, MainArgs, Settings, api_hash, execute_process, initialize, run_message_loop,
    shutdown,
};

use crate::browser::AirspaceApp;

#[link(name = "shell32")]
unsafe extern "system" {
    fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
}

// CEF's Windows bootstrap calls this in the browser and each Chromium subprocess.
// The instance and sandbox context are owned by the bootstrap for this call.
#[unsafe(no_mangle)]
unsafe extern "C" fn RunWinMain(
    instance: cef::sys::HINSTANCE,
    _command_line: *const u8,
    _command_show: i32,
    sandbox_info: *mut u8,
) -> i32 {
    if sandbox_info.is_null() {
        return 1;
    }

    let _ = api_hash(cef::sys::CEF_API_VERSION_LAST, 0);
    let args = MainArgs { instance };
    let exit_code = Rc::new(Cell::new(0));
    let mut app = AirspaceApp::new(Rc::clone(&exit_code));
    let code = execute_process(Some(&args), Some(&mut app), sandbox_info);
    if code != -1 {
        return code;
    }

    let app_id: Vec<u16> = "Airspace.Browser".encode_utf16().chain(Some(0)).collect();
    unsafe {
        SetCurrentProcessExplicitAppUserModelID(app_id.as_ptr());
    }
    register_default_browser();
    if std::env::args_os().any(|arg| arg == "--register-browser-only") {
        return 0;
    }

    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else {
        return 1;
    };
    let data_root = PathBuf::from(local_app_data).join("Airspace");
    // The marker is written only after an explicit reset confirmation. Apply it
    // before CEF opens the profile; a failed deletion leaves the marker in place.
    if crate::reset::site_data_pending(&data_root) && no_other_airspace_processes() {
        if crate::reset::apply_pending_site_data(&data_root).is_err() {
            crate::reset::note_site_data_failure(&data_root);
        }
    }
    let cache_root = data_root.join("CEF");
    let settings = Settings {
        command_line_args_disabled: 0,
        root_cache_path: CefString::from(cache_root.to_string_lossy().as_ref()),
        ..Default::default()
    };
    if initialize(Some(&args), Some(&settings), Some(&mut app), sandbox_info) != 1 {
        return cef::get_exit_code();
    }

    run_message_loop();
    drop(app);
    shutdown();
    exit_code.get()
}

// Advertise this installation to Windows without changing the user's default.
// Windows owns the choice of default handler in Settings.
fn register_default_browser() {
    use std::ffi::c_void;
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegCreateKeyExW(
            root: *mut c_void,
            name: *const u16,
            reserved: u32,
            class: *mut u16,
            options: u32,
            access: u32,
            security: *mut c_void,
            result: *mut *mut c_void,
            disposition: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            key: *mut c_void,
            name: *const u16,
            reserved: u32,
            kind: u32,
            data: *const u8,
            size: u32,
        ) -> i32;
        fn RegCloseKey(key: *mut c_void) -> i32;
    }
    fn write(path: &str, name: &str, value: &str) {
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
        let (path, name, value) = (wide(path), wide(name), wide(value));
        unsafe {
            let mut key = std::ptr::null_mut();
            if RegCreateKeyExW(
                0x80000001u32 as i32 as isize as *mut c_void,
                path.as_ptr(),
                0,
                std::ptr::null_mut(),
                0,
                0x0002,
                std::ptr::null_mut(),
                &mut key,
                std::ptr::null_mut(),
            ) == 0
            {
                RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    1,
                    value.as_ptr().cast(),
                    (value.len() * 2) as u32,
                );
                RegCloseKey(key);
            }
        }
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe = exe.to_string_lossy();
    let command = format!("\"{exe}\" \"%1\"");
    let icon = format!("\"{exe}\",0");
    let caps = r"Software\Airspace\Capabilities";
    write(caps, "ApplicationName", "Airspace");
    write(caps, "ApplicationDescription", "Airspace web browser");
    write(r"Software\RegisteredApplications", "Airspace", caps);
    for scheme in ["http", "https"] {
        write(&format!(r"{caps}\URLAssociations"), scheme, "AirspaceHTML");
    }
    for extension in [".htm", ".html", ".xhtml", ".xht"] {
        write(
            &format!(r"{caps}\FileAssociations"),
            extension,
            "AirspaceHTML",
        );
    }
    write(&format!(r"{caps}\FileAssociations"), ".pdf", "AirspacePDF");
    let progid = r"Software\Classes\AirspaceHTML";
    write(progid, "", "Airspace HTML Document");
    write(progid, "AppUserModelID", "Airspace.Browser");
    write(&format!(r"{progid}\DefaultIcon"), "", &icon);
    write(&format!(r"{progid}\shell\open\command"), "", &command);
    let pdf = r"Software\Classes\AirspacePDF";
    write(pdf, "", "Airspace PDF Document");
    write(pdf, "AppUserModelID", "Airspace.Browser");
    write(&format!(r"{pdf}\DefaultIcon"), "", &icon);
    write(&format!(r"{pdf}\shell\open\command"), "", &command);
}

pub(super) fn open_default_apps() {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            window: *mut std::ffi::c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show: i32,
        ) -> isize;
    }
    let url: Vec<u16> = "ms-settings:defaultapps"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        );
    }
}

pub(super) fn choose_folder(owner: &cef::Window) -> Option<PathBuf> {
    use cef::ImplWindow;
    use std::ffi::c_void;
    #[repr(C)]
    struct BrowseInfo {
        owner: *mut c_void,
        root: *const c_void,
        display: *mut u16,
        title: *const u16,
        flags: u32,
        callback: *mut c_void,
        param: isize,
        image: i32,
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHBrowseForFolderW(info: *mut BrowseInfo) -> *mut c_void;
        fn SHGetPathFromIDListW(item: *const c_void, path: *mut u16) -> i32;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(value: *mut c_void);
    }
    let title: Vec<u16> = "Choose where to store Airspace AI files"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mut display = [0u16; 260];
    let mut info = BrowseInfo {
        owner: owner.window_handle().0.cast(),
        root: std::ptr::null(),
        display: display.as_mut_ptr(),
        title: title.as_ptr(),
        flags: 0x0001 | 0x0040,
        callback: std::ptr::null_mut(),
        param: 0,
        image: 0,
    };
    unsafe {
        let item = SHBrowseForFolderW(&mut info);
        if item.is_null() {
            return None;
        }
        let mut path = [0u16; 260];
        let ok = SHGetPathFromIDListW(item, path.as_mut_ptr()) != 0;
        CoTaskMemFree(item);
        if !ok {
            return None;
        }
        let len = path.iter().position(|c| *c == 0).unwrap_or(path.len());
        Some(PathBuf::from(String::from_utf16_lossy(&path[..len])))
    }
}

#[repr(C)]
struct ProcessEntry {
    size: u32,
    usage: u32,
    process_id: u32,
    default_heap_id: usize,
    module_id: u32,
    threads: u32,
    parent_process_id: u32,
    priority: i32,
    flags: u32,
    executable: [u16; 260],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> *mut std::ffi::c_void;
    fn Process32FirstW(snapshot: *mut std::ffi::c_void, entry: *mut ProcessEntry) -> i32;
    fn Process32NextW(snapshot: *mut std::ffi::c_void, entry: *mut ProcessEntry) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
}

// Never clear a shared CEF profile while another Airspace process may be using it.
fn no_other_airspace_processes() -> bool {
    let Some(name) = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
    else {
        return false;
    };
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(0x00000002, 0);
        if snapshot.is_null() || snapshot as isize == -1 {
            return false;
        }
        let mut entry: ProcessEntry = std::mem::zeroed();
        entry.size = std::mem::size_of::<ProcessEntry>() as u32;
        let mut found = Process32FirstW(snapshot, &mut entry);
        if found == 0 {
            CloseHandle(snapshot);
            return false;
        }
        let own = GetCurrentProcessId();
        let mut other = false;
        while found != 0 {
            let end = entry
                .executable
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.executable.len());
            let executable = String::from_utf16_lossy(&entry.executable[..end]);
            if entry.process_id != own && executable.eq_ignore_ascii_case(&name) {
                other = true;
                break;
            }
            found = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
        !other
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn OpenClipboard(owner: *mut std::ffi::c_void) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, data: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> *mut std::ffi::c_void;
    fn GlobalFree(memory: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    fn GlobalLock(memory: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    fn GlobalUnlock(memory: *mut std::ffi::c_void) -> i32;
}

pub(super) fn copy_text(owner: &cef::Window, text: &str) {
    use cef::ImplWindow;
    let data: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    // CF_UNICODETEXT requires movable global memory owned by the clipboard on success.
    unsafe {
        if OpenClipboard(owner.window_handle().0.cast()) == 0 {
            return;
        }
        let memory = GlobalAlloc(2, data.len() * 2);
        if !memory.is_null() {
            let dest = GlobalLock(memory).cast::<u16>();
            if !dest.is_null() {
                std::ptr::copy_nonoverlapping(data.as_ptr(), dest, data.len());
                GlobalUnlock(memory);
            }
            if dest.is_null() || EmptyClipboard() == 0 || SetClipboardData(13, memory).is_null() {
                GlobalFree(memory);
            }
        }
        CloseClipboard();
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetWindowLongPtrW(window: *mut std::ffi::c_void, index: i32) -> isize;
    fn SetWindowLongPtrW(window: *mut std::ffi::c_void, index: i32, value: isize) -> isize;
    fn SetParent(
        child: *mut std::ffi::c_void,
        parent: *mut std::ffi::c_void,
    ) -> *mut std::ffi::c_void;
    fn GetParent(window: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    fn GetDpiForWindow(window: *mut std::ffi::c_void) -> u32;
    fn SetWindowPos(
        window: *mut std::ffi::c_void,
        after: *mut std::ffi::c_void,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    fn ShowWindow(window: *mut std::ffi::c_void, command: i32) -> i32;
}

pub(super) fn embed_inspector(child: &cef::Window, parent: &cef::Window) -> bool {
    use cef::ImplWindow;
    let child = child.window_handle().0.cast::<std::ffi::c_void>();
    let parent = parent.window_handle().0.cast::<std::ffi::c_void>();
    if child.is_null() || parent.is_null() {
        return false;
    }
    const STYLE: i32 = -16;
    const TOP_LEVEL: isize = 0x8000_0000 | 0x00c0_0000 | 0x0004_0000 | 0x0008_0000 | 0x0003_0000;
    const CHILD_STYLE: isize = 0x4000_0000 | 0x0400_0000 | 0x0200_0000;
    // CEF requires a Chrome-style widget for DevTools. The HWND is attached to
    // Airspace's native window so it follows the browser and has no movable frame.
    unsafe {
        let style = GetWindowLongPtrW(child, STYLE);
        SetWindowLongPtrW(child, STYLE, (style & !TOP_LEVEL) | CHILD_STYLE);
        SetParent(child, parent);
        GetParent(child) == parent
    }
}

pub(super) fn position_inspector(
    child: &cef::Window,
    parent: &cef::Window,
    bounds: Option<&cef::Rect>,
) {
    use cef::ImplWindow;
    let handle = child.window_handle().0.cast::<std::ffi::c_void>();
    if handle.is_null() {
        return;
    }
    unsafe {
        let Some(bounds) = bounds else {
            ShowWindow(handle, 0);
            return;
        };
        let dpi = GetDpiForWindow(parent.window_handle().0.cast()).max(96) as f64 / 96.0;
        let px = |dip: i32| (f64::from(dip) * dpi).round() as i32;
        SetWindowPos(
            handle,
            std::ptr::null_mut(),
            px(bounds.x),
            px(bounds.y),
            px(bounds.width),
            px(bounds.height),
            0x0004 | 0x0010 | 0x0020 | 0x0040,
        );
    }
}
