use std::{ffi::c_void, io, os::windows::ffi::OsStrExt, path::Path};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn BeginUpdateResourceW(path: *const u16, delete_existing: i32) -> *mut c_void;
    fn UpdateResourceW(
        handle: *mut c_void,
        kind: usize,
        name: usize,
        lang: u16,
        data: *const u8,
        bytes: u32,
    ) -> i32;
    fn EndUpdateResourceW(handle: *mut c_void, discard: i32) -> i32;
}

pub fn install(path: &Path) -> io::Result<()> {
    const ICON: &[u8] = include_bytes!("../../src/assets/airspace.ico");
    const LANG: u16 = 1033;
    // IDI_APPLICATION is the icon group used by the CEF Windows bootstrap.
    let count = u16::from_le_bytes(ICON[4..6].try_into().unwrap());
    let path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let handle = unsafe { BeginUpdateResourceW(path.as_ptr(), 0) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    let mut group = ICON[..6].to_vec();
    for id in 1..=count {
        let start = 6 + 16 * (id as usize - 1);
        let header = &ICON[start..start + 16];
        let size = u32::from_le_bytes(header[8..12].try_into().unwrap());
        let offset = u32::from_le_bytes(header[12..16].try_into().unwrap()) as usize;
        let frame = &ICON[offset..offset + size as usize];
        if unsafe { UpdateResourceW(handle, 3, id as usize, LANG, frame.as_ptr(), size) } == 0 {
            let error = io::Error::last_os_error();
            unsafe { EndUpdateResourceW(handle, 1) };
            return Err(error);
        }
        group.extend_from_slice(&header[..12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    if unsafe { UpdateResourceW(handle, 14, 32512, LANG, group.as_ptr(), group.len() as u32) } == 0
    {
        let error = io::Error::last_os_error();
        unsafe { EndUpdateResourceW(handle, 1) };
        return Err(error);
    }
    let version = version_resource();
    if unsafe { UpdateResourceW(handle, 16, 1, LANG, version.as_ptr(), version.len() as u32) } == 0
    {
        let error = io::Error::last_os_error();
        unsafe { EndUpdateResourceW(handle, 1) };
        return Err(error);
    }
    if unsafe { EndUpdateResourceW(handle, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

// Replace the bootstrap's VERSIONINFO too, so Windows identifies the executable
// as Airspace in Explorer, Task Manager, and file properties.
fn version_resource() -> Vec<u8> {
    fn aligned(out: &mut Vec<u8>) {
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }
    fn utf16(text: &str) -> Vec<u8> {
        text.encode_utf16()
            .chain(Some(0))
            .flat_map(u16::to_le_bytes)
            .collect()
    }
    fn block(
        key: &str,
        value: &[u8],
        value_length: u16,
        kind: u16,
        children: &[Vec<u8>],
    ) -> Vec<u8> {
        let mut out = vec![0, 0];
        out.extend_from_slice(&value_length.to_le_bytes());
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&utf16(key));
        aligned(&mut out);
        out.extend_from_slice(value);
        aligned(&mut out);
        for child in children {
            out.extend_from_slice(child);
            aligned(&mut out);
        }
        let size = u16::try_from(out.len()).expect("version metadata fits a Windows resource");
        out[..2].copy_from_slice(&size.to_le_bytes());
        out
    }
    fn string(key: &str, value: &str) -> Vec<u8> {
        let data = utf16(value);
        block(key, &data, (data.len() / 2) as u16, 1, &[])
    }
    let version = env!("CARGO_PKG_VERSION");
    let parts = version
        .split('.')
        .map(|p| p.parse::<u32>().unwrap_or(0))
        .collect::<Vec<_>>();
    let ms = (parts.first().copied().unwrap_or(0) << 16) | parts.get(1).copied().unwrap_or(0);
    let ls = parts.get(2).copied().unwrap_or(0) << 16;
    let fixed = [
        0xfeef04bdu32,
        0x00010000,
        ms,
        ls,
        ms,
        ls,
        0x3f,
        0,
        0x00040004,
        1,
        0,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect::<Vec<_>>();
    let strings = [
        ("CompanyName", "Airspace"),
        ("FileDescription", "Airspace"),
        ("FileVersion", version),
        ("InternalName", "airspace"),
        ("OriginalFilename", "airspace.exe"),
        ("ProductName", "Airspace"),
        ("ProductVersion", version),
    ]
    .into_iter()
    .map(|(key, value)| string(key, value))
    .collect::<Vec<_>>();
    let table = block("040904b0", &[], 0, 1, &strings);
    let string_info = block("StringFileInfo", &[], 0, 1, &[table]);
    let translation = block("Translation", &[0x09, 0x04, 0xb0, 0x04], 4, 0, &[]);
    let var_info = block("VarFileInfo", &[], 0, 1, &[translation]);
    block("VS_VERSION_INFO", &fixed, 52, 0, &[string_info, var_info])
}
