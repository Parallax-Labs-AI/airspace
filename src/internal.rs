use cef::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::RwLock;

type Photo = (&'static str, Arc<[u8]>);
type SourcePages = std::collections::VecDeque<(String, Arc<[u8]>)>;
static SOURCES: OnceLock<RwLock<SourcePages>> = OnceLock::new();
static PHOTO: OnceLock<RwLock<Option<Photo>>> = OnceLock::new();
#[derive(Clone)]
enum PdfSource {
    File(PathBuf),
    Bytes(Arc<[u8]>, String),
}
static PDFS: OnceLock<RwLock<std::collections::HashMap<String, PdfSource>>> = OnceLock::new();
static LOCAL_FILES: OnceLock<RwLock<std::collections::HashSet<String>>> = OnceLock::new();
const LIMIT: u64 = 20 * 1024 * 1024;

fn photo_path() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Airspace")
            .join("wallpaper.bin"),
    )
}

pub(crate) fn photo_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[255, 216, 255]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

fn read_photo(path: &Path) -> Option<Photo> {
    use std::io::Read;
    let file = fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    Some((photo_type(&bytes)?, bytes.into()))
}

fn photos() -> &'static RwLock<Option<Photo>> {
    PHOTO.get_or_init(|| RwLock::new(photo_path().and_then(|p| read_photo(&p))))
}

pub fn has_photo() -> bool {
    photos().read().is_ok_and(|photo| photo.is_some())
}

pub fn clear_photo() -> std::io::Result<()> {
    if let Some(path) = photo_path() {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    if let Ok(mut photo) = photos().write() {
        *photo = None;
    }
    Ok(())
}

pub fn save_photo(path: &Path) -> Option<()> {
    let photo = read_photo(path)?;
    let target = photo_path()?;
    fs::create_dir_all(target.parent()?).ok()?;
    let tmp = target.with_extension("tmp");
    fs::write(&tmp, &photo.1).ok()?;
    fs::rename(tmp, target).ok()?;
    *photos().write().ok()? = Some(photo);
    Some(())
}

#[derive(Clone)]
enum Contents {
    Bundled(&'static [u8]),
    Owned(Arc<[u8]>),
}
impl Contents {
    fn bytes(&self) -> &[u8] {
        match self {
            Self::Bundled(b) => b,
            Self::Owned(b) => b,
        }
    }
}
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const HOME: &str = "airspace://home/";
pub const SETTINGS: &str = "airspace://settings/";
pub const DOWNLOAD_SETTINGS: &str = "airspace://settings/downloads";
pub const ABOUT: &str = "airspace://settings/about";
pub const WELCOME: &str = "airspace://welcome/";
pub const HISTORY: &str = "airspace://history/";

pub fn authorize_local_file(path: &Path) -> Option<String> {
    if !path.is_absolute() || !path.is_file() {
        return None;
    }
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if extension == "pdf" {
        use std::io::Read;
        let mut file = fs::File::open(&path).ok()?;
        if file.metadata().ok()?.len() > 256 * 1024 * 1024 {
            return None;
        }
        let mut magic = [0u8; 5];
        file.read_exact(&mut magic).ok()?;
        if &magic != b"%PDF-" {
            return None;
        }
        let mut token = [0u8; 16];
        getrandom::fill(&mut token).ok()?;
        let token = token.iter().map(|b| format!("{b:02x}")).collect::<String>();
        PDFS.get_or_init(Default::default)
            .write()
            .ok()?
            .insert(token.clone(), PdfSource::File(path.to_path_buf()));
        return Some(format!("airspace://pdf/{token}/"));
    }
    if !matches!(extension.as_str(), "htm" | "html" | "xhtml" | "xht") {
        return None;
    }
    let url = url::Url::from_file_path(path).ok()?.to_string();
    LOCAL_FILES
        .get_or_init(Default::default)
        .write()
        .ok()?
        .insert(url.clone());
    Some(url)
}

pub fn authorize_pdf_bytes(bytes: Vec<u8>, origin: &str) -> Option<String> {
    if bytes.len() > 256 * 1024 * 1024 || !bytes.starts_with(b"%PDF-") {
        return None;
    }
    let mut token = [0u8; 16];
    getrandom::fill(&mut token).ok()?;
    let token = token.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let mut pdfs = PDFS.get_or_init(Default::default).write().ok()?;
    let retained: usize = pdfs
        .values()
        .map(|pdf| match pdf {
            PdfSource::Bytes(data, _) => data.len(),
            PdfSource::File(_) => 0,
        })
        .sum();
    if retained.saturating_add(bytes.len()) > 512 * 1024 * 1024 {
        return None;
    }
    pdfs.insert(
        token.clone(),
        PdfSource::Bytes(bytes.into(), origin.to_owned()),
    );
    Some(format!("airspace://pdf/{token}/"))
}

pub fn original_pdf_address(url: &str) -> Option<String> {
    let token = pdf_token(url)?;
    let pdfs = PDFS.get()?.read().ok()?;
    match pdfs.get(token)? {
        PdfSource::File(path) => url::Url::from_file_path(path).ok().map(|u| u.to_string()),
        PdfSource::Bytes(_, origin) => Some(origin.clone()),
    }
}

pub fn authorized_local(url: &str) -> bool {
    LOCAL_FILES
        .get()
        .is_some_and(|files| files.read().is_ok_and(|files| files.contains(url)))
        || pdf_token(url).is_some_and(|token| {
            PDFS.get()
                .is_some_and(|pdfs| pdfs.read().is_ok_and(|pdfs| pdfs.contains_key(token)))
        })
}
fn pdf_token(url: &str) -> Option<&str> {
    let token = url.strip_prefix("airspace://pdf/")?.strip_suffix('/')?;
    (token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit())).then_some(token)
}

pub fn page(url: &str) -> bool {
    matches!(url, HOME | WELCOME | HISTORY) || settings_page(url)
}

pub fn settings_page(url: &str) -> bool {
    matches!(
        url.strip_prefix(SETTINGS),
        Some(
            "" | "about"
                | "appearance"
                | "tabs"
                | "search"
                | "downloads"
                | "privacy"
                | "accessibility"
                | "ai"
                | "reset"
        )
    )
}

pub fn save_source(target: &str, text: &str) -> Option<String> {
    if target.len() > 8192 {
        return None;
    }
    let mut address = String::from("airspace://page-source/");
    use std::fmt::Write;
    for byte in target.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            address.push(char::from(byte));
        } else {
            write!(address, "%{byte:02X}").ok()?;
        }
    }
    let limit = text.floor_char_boundary(text.len().min(4 * 1024 * 1024));
    let mut bytes = text.as_bytes()[..limit].to_vec();
    if limit < text.len() {
        bytes.extend_from_slice(b"\n[Source truncated by Airspace]");
    }
    let mut pages = SOURCES.get_or_init(Default::default).write().ok()?;
    pages.retain(|(url, _)| *url != address);
    pages.push_front((address.clone(), bytes.into()));
    pages.truncate(16);
    Some(address)
}

fn source(url: &str) -> Option<Arc<[u8]>> {
    let pages = SOURCES.get()?.read().ok()?;
    pages
        .iter()
        .find(|(address, _)| address == url)
        .map(|(_, bytes)| Arc::clone(bytes))
}

pub fn has_source(url: &str) -> bool {
    url.starts_with("airspace://page-source/") && source(url).is_some()
}

pub fn register() {
    register_scheme_handler_factory(
        Some(&CefString::from("airspace")),
        None,
        Some(&mut Pages::new()),
    );
}

fn asset(url: &str) -> Option<(&'static str, &'static [u8])> {
    if page(url) {
        return Some(("text/html", include_bytes!("home.html")));
    }
    if authorized_local(url) && pdf_token(url).is_some() {
        return Some(("text/html", include_bytes!("pdf.html")));
    }
    if url == "airspace://pdf/pdf.mjs" {
        return Some(("text/javascript", include_bytes!("assets/pdfjs/pdf.mjs")));
    }
    if url == "airspace://pdf/pdf.worker.mjs" {
        return Some((
            "text/javascript",
            include_bytes!("assets/pdfjs/pdf.worker.mjs"),
        ));
    }
    let path = url.strip_prefix("airspace://")?;
    let (host, file) = path.split_once('/')?;
    if !matches!(host, "home" | "settings" | "welcome" | "history") {
        return None;
    }
    match file {
        "airspace.png" => Some(("image/png", include_bytes!("assets/airspace.png"))),
        "fa-solid-900.woff2" => Some(("font/woff2", include_bytes!("assets/fa-solid-900.woff2"))),
        "hills.jpg" => Some(("image/jpeg", include_bytes!("assets/6566987.jpg"))),
        "sunset.jpg" => Some(("image/jpeg", include_bytes!("assets/15985736.jpg"))),
        "meadow.jpg" => Some(("image/jpeg", include_bytes!("assets/27600632.jpg"))),
        "wheat.jpg" => Some(("image/jpeg", include_bytes!("assets/34151777.jpg"))),
        "pexels-20462573.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-20462573.jpg"))),
        "pexels-14875844.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-14875844.jpg"))),
        "pexels-11893882.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-11893882.jpg"))),
        "pexels-29512276.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-29512276.jpg"))),
        "pexels-15311343.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-15311343.jpg"))),
        "pexels-953674.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-953674.jpg"))),
        "pexels-4779645.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-4779645.jpg"))),
        "pexels-18846473.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-18846473.jpg"))),
        "pexels-2086265.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-2086265.jpg"))),
        "pexels-13656656.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-13656656.jpg"))),
        "pexels-16528838.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-16528838.jpg"))),
        "pexels-13722038.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-13722038.jpg"))),
        "pexels-13339611.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-13339611.jpg"))),
        "pexels-33937284.jpg" => Some(("image/jpeg", include_bytes!("assets/pexels-33937284.jpg"))),
        _ => None,
    }
}

wrap_scheme_handler_factory! {
    struct Pages {}
    impl SchemeHandlerFactory {
        fn create(&self,_browser:Option<&mut Browser>,frame:Option<&mut Frame>,_scheme:Option<&CefString>,request:Option<&mut Request>)->Option<ResourceHandler>{
            let url=CefString::from(&request?.url()).to_string();
            let (mime,bytes)=if let Some(token)=url.strip_prefix("airspace://pdf/").and_then(|s|s.strip_suffix("/document")) {
                let viewer=format!("airspace://pdf/{token}/");
                if !authorized_local(&viewer) || CefString::from(&frame?.url()).to_string()!=viewer {return None;}
                let source=PDFS.get()?.read().ok()?.get(token)?.clone();
                let bytes:Arc<[u8]>=match source {PdfSource::File(path)=>fs::read(path).ok()?.into(),PdfSource::Bytes(bytes,_)=>bytes};
                if bytes.len()>256*1024*1024 || !bytes.starts_with(b"%PDF-"){return None;}
                ("application/pdf",Contents::Owned(bytes))
            } else if let Some(data)=source(&url) {
                ("text/plain",Contents::Owned(data))
            } else if url.split('?').next().is_some_and(|u|matches!(u,"airspace://home/photo"|"airspace://welcome/photo"|"airspace://settings/photo")){
                if !page(&CefString::from(&frame?.url()).to_string()){return None}
                let (mime,data)=photos().read().ok()?.clone()?;
                (mime,Contents::Owned(data))
            }else{
                let (mime,data)=asset(&url)?;
                (mime,Contents::Bundled(data))
            };
            Some(Asset::new(mime,bytes,Arc::new(AtomicUsize::new(0))))
        }
    }
}

wrap_resource_handler! {
    struct Asset {mime:&'static str, bytes:Contents, offset:Arc<AtomicUsize>}
    impl ResourceHandler {
        fn open(&self,_request:Option<&mut Request>,handle:Option<&mut i32>,_callback:Option<&mut Callback>)->i32{
            if let Some(handle)=handle{*handle=1;}
            1
        }
        fn response_headers(&self,response:Option<&mut Response>,length:Option<&mut i64>,_redirect:Option<&mut CefString>){
            if let Some(response)=response{
                response.set_status(200);
                response.set_mime_type(Some(&CefString::from(self.mime)));
                if self.mime=="text/plain" {response.set_charset(Some(&CefString::from("utf-8")));}
            }
            if let Some(length)=length{*length=self.bytes.bytes().len() as i64;}
        }
        fn read(&self,out:*mut u8,capacity:i32,read:Option<&mut i32>,_callback:Option<&mut ResourceReadCallback>)->i32{
            let Some(read)=read else{return 0};
            *read=0;
            if out.is_null() || capacity<=0{return 0;}
            let start=self.offset.fetch_add(capacity as usize,Ordering::Relaxed);
            let Some(remaining)=self.bytes.bytes().get(start..) else{return 0};
            let n=remaining.len().min(capacity as usize);
            // CEF provides a writable buffer of capacity bytes for this synchronous read.
            unsafe {std::ptr::copy_nonoverlapping(remaining.as_ptr(),out,n)};
            *read=n as i32;
            i32::from(n>0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_pdf_is_authorized_only_after_explicit_open() {
        let path =
            std::env::temp_dir().join(format!("airspace-pdf-test-{}.pdf", std::process::id()));
        fs::write(&path, b"%PDF-1.4\nexample").unwrap();
        let viewer = authorize_local_file(&path).unwrap();
        assert!(authorized_local(&viewer));
        assert!(!authorized_local(
            "airspace://pdf/00000000000000000000000000000000/"
        ));
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn remote_pdf_data_requires_a_pdf_header() {
        assert!(
            authorize_pdf_bytes(b"<html>not a pdf".to_vec(), "https://example.test/test.pdf")
                .is_none()
        );
        assert!(
            authorize_pdf_bytes(
                b"%PDF-1.7\nexample".to_vec(),
                "https://example.test/test.pdf"
            )
            .is_some()
        );
    }
    #[test]
    fn wallpapers_are_raster_images() {
        assert_eq!(
            photo_type(include_bytes!("assets/6566987.jpg")),
            Some("image/jpeg")
        );
        assert_eq!(photo_type(b"<svg></svg>"), None);
        assert_eq!(photo_type(b"RIFF"), None);
    }
    #[test]
    fn replacement_photographs_are_builtin_assets() {
        for id in [
            "15311343", "953674", "4779645", "18846473", "2086265", "13656656", "16528838",
            "13722038", "13339611", "33937284",
        ] {
            let url = format!("airspace://home/pexels-{id}.jpg");
            let (mime, data) = asset(&url).expect("wallpaper is bundled");
            assert_eq!(mime, "image/jpeg");
            assert_eq!(photo_type(data), Some("image/jpeg"));
        }
        assert!(asset("airspace://home/wall-01.svg").is_none());
    }

    #[test]
    fn internal_routes_are_exact() {
        for url in [HOME, WELCOME, SETTINGS, ABOUT, HISTORY] {
            assert_eq!(asset(url).unwrap().0, "text/html");
        }
        for url in [
            "airspace://settings.evil/",
            "airspace://home/../secret",
            "https://settings/",
        ] {
            assert!(asset(url).is_none());
        }
    }
}
