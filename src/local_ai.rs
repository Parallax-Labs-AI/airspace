use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

const ALIAS: &str = "parallax-2.6-mini";
const MODEL_REPO: &str = "https://huggingface.co/parallaxlabs/parallax-2.6-mini/resolve/main";
const PROJECTOR_BYTES: u64 = 675_569_344;
const PROJECTOR: &str = "parallax-2.5-mini-mmproj.gguf";
const PROJECTOR_URL: &str = "https://huggingface.co/parallaxlabs/parallax-2.5-mini/resolve/main/parallax-2.5-mini-mmproj.gguf";
const RUNTIME_URL: &str = "https://github.com/ggml-org/llama.cpp/releases/download/b13368/llama-b13368-bin-win-vulkan-x64.zip";
const RUNTIME_SHA256: &str = "77549767d85ad0fa04d8c5823394baad7b24ee032e2f444b065c65d51e125a07";
const MIB: u64 = 1024 * 1024;
pub(super) const MAX_IMAGE: u64 = 8 * MIB;
const QUANTS: [(&str, u64); 3] = [
    ("Q4_K_M", 2_741_249_152),
    ("Q3_K_M", 2_298_113_152),
    ("Q2_K", 1_974_457_472),
];

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Status {
    Idle,
    Starting(String),
    Ready(&'static str),
    Disabled(String),
}

impl Default for Status {
    fn default() -> Self {
        Self::Idle
    }
}

#[derive(Clone)]
pub(super) enum Attachment {
    File(PathBuf),
    PageImage(Arc<[u8]>),
}

impl Attachment {
    pub(super) fn label(&self) -> String {
        match self {
            Self::File(path) => path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            Self::PageImage(_) => "Image from this tab".into(),
        }
    }
}

pub(super) struct Answer {
    pub text: Option<String>,
    pub action: Option<crate::ai_actions::Action>,
}

pub(super) type Reply = mpsc::Receiver<Result<Answer, String>>;

#[derive(Default)]
pub(super) struct LocalAi {
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    status: Status,
    server: Option<Server>,
    stopped: bool,
    generation: u64,
}

struct Server {
    process: Process,
    url: String,
    token: String,
    record_startup: Arc<AtomicBool>,
}

struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for LocalAi {
    fn drop(&mut self) {
        self.stop();
    }
}

impl LocalAi {
    pub(super) fn idle(&self) {
        let server = {
            let mut state = self.state.lock().unwrap();
            state.generation = state.generation.wrapping_add(1);
            state.stopped = true;
            state.status = Status::Idle;
            state.server.take()
        };
        drop(server);
    }
    pub(super) fn start(&self) {
        let generation = {
            let mut state = self.state.lock().unwrap();
            state.generation = state.generation.wrapping_add(1);
            state.stopped = false;
            state.status = Status::Starting("Checking GPU for Airspace AI…".into());
            state.generation
        };
        let state = Arc::clone(&self.state);
        thread::spawn(move || {
            let result = prepare(&state, generation);
            let mut state = state.lock().unwrap();
            if state.stopped || state.generation != generation {
                return;
            }
            match result {
                Ok((server, quant)) => {
                    state.server = Some(server);
                    state.status = Status::Ready(quant);
                }
                Err(error) => state.status = Status::Disabled(error),
            }
        });
    }

    pub(super) fn stop(&self) {
        let server = {
            let mut state = self.state.lock().unwrap();
            state.generation = state.generation.wrapping_add(1);
            state.stopped = true;
            state.status = Status::Disabled("Airspace AI is turned off in Settings.".into());
            state.server.take()
        };
        drop(server);
    }

    pub(super) fn status(&self) -> Status {
        let mut state = self.state.lock().unwrap();
        if let Some(server) = state.server.as_mut()
            && !matches!(server.process.0.try_wait(), Ok(None))
        {
            state.server = None;
            state.status =
                Status::Disabled("The local model stopped. Restart Airspace to try again.".into());
        }
        state.status.clone()
    }

    pub(super) fn send(
        &self,
        messages: Vec<Value>,
        image: Option<Attachment>,
        actions: bool,
        web_search: bool,
    ) -> Reply {
        let (sender, receiver) = mpsc::channel();
        let access = self
            .state
            .lock()
            .unwrap()
            .server
            .as_ref()
            .map(|server| (server.url.clone(), server.token.clone()));
        thread::spawn(move || {
            let result = access
                .ok_or_else(|| "Airspace AI isn’t ready.".to_owned())
                .and_then(|(url, token)| {
                    generate(&url, &token, messages, image, actions, web_search)
                });
            let _ = sender.send(result);
        });
        receiver
    }
}

fn check_running(state: &Mutex<State>, generation: u64) -> Result<(), String> {
    let state = state.lock().unwrap();
    if state.stopped || state.generation != generation {
        return Err("Airspace is closing.".into());
    }
    Ok(())
}

fn progress(state: &Mutex<State>, generation: u64, message: String) {
    let mut state = state.lock().unwrap();
    if !state.stopped && state.generation == generation {
        state.status = Status::Starting(message);
    }
}

fn background(exe: &Path) -> Command {
    let mut command = Command::new(exe);
    command.creation_flags(0x0800_0000).stdin(Stdio::null());
    command
}

pub(super) fn ai_folder() -> PathBuf {
    let root = crate::reset::root().unwrap_or_else(std::env::temp_dir);
    fs::read_to_string(root.join("ai-location.txt"))
        .ok()
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_dir())
        .unwrap_or_else(|| root.join("AI"))
}

pub(super) fn set_ai_folder(path: &Path) -> std::io::Result<()> {
    if !path.is_absolute() || !path.is_dir() {
        return Err(std::io::Error::other("Choose an existing folder."));
    }
    let root = crate::reset::root()
        .ok_or_else(|| std::io::Error::other("LOCALAPPDATA is unavailable."))?;
    fs::create_dir_all(&root)?;
    fs::write(
        root.join("ai-location.txt"),
        path.to_string_lossy().as_bytes(),
    )
}

pub(super) fn clear_downloaded_models() -> std::io::Result<()> {
    let cache = ai_folder().join("models");
    for name in [
        PROJECTOR,
        "parallax-2.6-mini.Q4_K_M.gguf",
        "parallax-2.6-mini.Q3_K_M.gguf",
        "parallax-2.6-mini.Q2_K.gguf",
    ] {
        let marker = cache.join(format!("{name}.airspace-download"));
        if marker.is_file() {
            match fs::remove_file(cache.join(name)) {
                Ok(()) => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
            fs::remove_file(marker)?;
        }
    }
    Ok(())
}

fn download_runtime(state: &Mutex<State>, generation: u64, root: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(root).map_err(|e| format!("Couldn’t create the AI folder. {e}"))?;
    let dest = root.join("llama");
    if dest.exists() {
        return Err("The selected AI folder contains an incomplete llama runtime. Choose a different folder or remove that runtime manually.".into());
    }
    let part = root.join(format!("llama-{}-{generation}.zip", std::process::id()));
    let staging = root.join(format!("llama-{}-{generation}.tmp", std::process::id()));
    fs::create_dir(&staging).map_err(|e| format!("Couldn’t prepare the AI runtime. {e}"))?;
    let result = (|| {
        progress(
            state,
            generation,
            "Downloading the AI runtime from GitHub…".into(),
        );
        let system =
            PathBuf::from(std::env::var_os("SystemRoot").ok_or("Cannot locate Windows tools.")?)
                .join("System32");
        let mut curl = Process(
            background(&system.join("curl.exe"))
                .args([
                    "-q",
                    "--fail",
                    "--silent",
                    "--location",
                    "--max-redirs",
                    "5",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
                    "--connect-timeout",
                    "12",
                    "--speed-limit",
                    "1024",
                    "--speed-time",
                    "30",
                    "--max-filesize",
                    "120000000",
                    "--output",
                ])
                .arg(&part)
                .arg(RUNTIME_URL)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?,
        );
        loop {
            check_running(state, generation)?;
            if let Some(status) = curl.0.try_wait().map_err(|e| e.to_string())? {
                if !status.success() {
                    return Err("Couldn’t download the AI runtime from GitHub.".into());
                }
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
        progress(
            state,
            generation,
            "Checking and installing the AI runtime…".into(),
        );
        let script = "$ErrorActionPreference='Stop'; if ((Get-FileHash -LiteralPath $env:AIRSPACE_RUNTIME_ZIP -Algorithm SHA256).Hash -ne $env:AIRSPACE_RUNTIME_HASH) { exit 2 }; Expand-Archive -LiteralPath $env:AIRSPACE_RUNTIME_ZIP -DestinationPath $env:AIRSPACE_RUNTIME_DEST -Force";
        let mut extract = Process(
            background(&system.join("WindowsPowerShell/v1.0/powershell.exe"))
                .args([
                    "-NoLogo",
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    script,
                ])
                .env("AIRSPACE_RUNTIME_ZIP", &part)
                .env("AIRSPACE_RUNTIME_DEST", &staging)
                .env("AIRSPACE_RUNTIME_HASH", RUNTIME_SHA256)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?,
        );
        loop {
            check_running(state, generation)?;
            if let Some(status) = extract.0.try_wait().map_err(|e| e.to_string())? {
                if !status.success() {
                    return Err("The AI runtime failed verification or extraction.".into());
                }
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
        if !staging.join("llama-server.exe").is_file() || !staging.join("ggml-vulkan.dll").is_file()
        {
            return Err("The downloaded AI runtime is incomplete.".into());
        }
        fs::rename(&staging, &dest).map_err(|e| format!("Couldn’t install the AI runtime. {e}"))?;
        Ok(dest.join("llama-server.exe"))
    })();
    let _ = fs::remove_file(part);
    let _ = fs::remove_dir_all(staging);
    result
}

fn prepare(state: &Mutex<State>, generation: u64) -> Result<(Server, &'static str), String> {
    check_running(state, generation)?;
    let exe = std::env::current_exe().map_err(|err| err.to_string())?;
    let dir = exe.parent().ok_or("Cannot find the Airspace folder.")?;
    let ai_root = ai_folder();
    let runtime = if let Some(override_path) = std::env::var_os("AIRSPACE_LLAMA_SERVER") {
        fs::canonicalize(override_path)
            .map_err(|_| "The configured llama.cpp runtime is missing.")?
    } else if ai_root.join("llama/llama-server.exe").is_file() {
        ai_root.join("llama/llama-server.exe")
    } else if dir.join("llama/llama-server.exe").is_file() {
        dir.join("llama/llama-server.exe")
    } else {
        download_runtime(state, generation, &ai_root)?
    };

    let gpu_list = background(&runtime)
        .arg("--list-devices")
        .current_dir(
            runtime
                .parent()
                .ok_or("Cannot find the llama.cpp folder.")?,
        )
        .output()
        .map_err(|err| format!("Couldn’t check for a GPU. {err}"))?;
    let mut devices = String::from_utf8_lossy(&gpu_list.stdout)
        .lines()
        .filter_map(gpu_memory)
        .map(|(device, free)| (device.to_owned(), free))
        .collect::<Vec<_>>();
    devices.sort_by_key(|(_, free)| std::cmp::Reverse(*free));
    let Some((_, largest)) = devices.first() else {
        return Err(
            "Airspace AI needs a compatible GPU and a GPU-enabled llama.cpp runtime.".into(),
        );
    };
    if *largest < QUANTS[2].1 {
        return Err("There isn’t enough free GPU memory to run Parallax 2.6 Mini.".into());
    }

    let data_dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Airspace");
    let cache = ai_root.join("models");
    let bundled = dir.join("models");
    fs::create_dir_all(&cache).map_err(|err| format!("Couldn’t create the model cache. {err}"))?;
    let override_model = std::env::var_os("AIRSPACE_AI_MODEL").map(PathBuf::from);
    let projector = if let Some(path) = std::env::var_os("AIRSPACE_AI_MMPROJ").map(PathBuf::from) {
        fs::canonicalize(path).map_err(|_| "The configured vision projector is missing.")?
    } else {
        artifact(
            state,
            generation,
            &bundled,
            &cache,
            PROJECTOR,
            PROJECTOR_URL,
            "vision projector",
            PROJECTOR_BYTES,
        )?
    };
    let projector_bytes = fs::metadata(&projector)
        .map_err(|err| err.to_string())?
        .len();
    let mut failed_log = None;
    let mut download_error = None;
    for (quant, bytes) in QUANTS {
        check_running(state, generation)?;
        let name = format!("{ALIAS}.{quant}.gguf");
        let eligible = || {
            devices
                .iter()
                .filter(|(_, free)| *free >= bytes + projector_bytes)
        };
        if eligible().next().is_none() {
            continue;
        }
        let model = match override_model
            .as_ref()
            .filter(|p| p.file_name().is_some_and(|f| f == name.as_str()))
        {
            Some(path) => fs::canonicalize(path).map_err(|err| err.to_string()),
            None => artifact(
                state,
                generation,
                &bundled,
                &cache,
                &name,
                &format!("{MODEL_REPO}/{name}"),
                &format!("Parallax {quant}"),
                bytes,
            ),
        };
        let model = match model {
            Ok(path) => path,
            Err(error) => {
                download_error = Some(error);
                continue;
            }
        };
        for (device, _) in eligible() {
            check_running(state, generation)?;
            progress(
                state,
                generation,
                format!("Loading Parallax {quant} on your GPU…"),
            );
            let log = data_dir.join(format!(
                "llama-server-{}-{quant}-{device}.log",
                std::process::id()
            ));
            let attempt =
                start_server(&runtime, &model, &projector, device, &log).and_then(|mut server| {
                    wait_for_gpu(state, generation, &mut server, device, &log)?;
                    Ok(server)
                });
            match attempt {
                Ok(server) => return Ok((server, quant)),
                Err(error) => {
                    if let Ok(mut file) = File::options().create(true).append(true).open(&log) {
                        let _ = writeln!(file, "Airspace: {quant} on {device}: {error}");
                    }
                    failed_log = Some(log);
                }
            }
        }
    }
    check_running(state, generation)?;
    if let Some(error) = download_error {
        return Err(error);
    }
    if let Some(log) = failed_log {
        return Err(format!(
            "Parallax couldn’t load fully on the GPU. See {}.",
            log.display()
        ));
    }
    Err("There isn’t enough free GPU memory for Parallax and its vision projector.".into())
}

fn gpu_memory(line: &str) -> Option<(&str, u64)> {
    let (name, info) = line.trim().split_once(':')?;
    if !["Vulkan", "CUDA", "HIP", "ROCm"].iter().any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
    }) {
        return None;
    }
    let (_, free) = info.strip_suffix(" MiB free)")?.rsplit_once(", ")?;
    Some((name, free.parse::<u64>().ok()?.checked_mul(MIB)?))
}

fn artifact(
    state: &Mutex<State>,
    generation: u64,
    bundled: &Path,
    cache: &Path,
    name: &str,
    url: &str,
    label: &str,
    expected_bytes: u64,
) -> Result<PathBuf, String> {
    let target = cache.join(name);
    for path in [bundled.join(name), target.clone()] {
        if valid_gguf(&path, expected_bytes) {
            return fs::canonicalize(path).map_err(|err| err.to_string());
        }
    }
    if target.exists() {
        return Err(format!(
            "The AI folder already contains an unrecognized {name}. Choose another folder or move that file before retrying."
        ));
    }
    check_running(state, generation)?;
    progress(state, generation, format!("Downloading {label}…"));
    let temporary = cache.join(format!("{name}.{}.{generation}.part", std::process::id()));
    let download = (|| {
        let root = std::env::var_os("SystemRoot").ok_or("Cannot locate Windows curl.")?;
        let curl = PathBuf::from(root).join("System32").join("curl.exe");
        let mut process = Process(
            background(&curl)
                .args([
                    "-q",
                    "--fail",
                    "--silent",
                    "--location",
                    "--max-redirs",
                    "5",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
                    "--connect-timeout",
                    "12",
                    "--speed-limit",
                    "1024",
                    "--speed-time",
                    "30",
                    "--max-filesize",
                ])
                .arg(expected_bytes.to_string())
                .arg("--output")
                .arg(&temporary)
                .arg(url)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|err| err.to_string())?,
        );
        loop {
            check_running(state, generation)?;
            if let Some(exit) = process.0.try_wait().map_err(|err| err.to_string())? {
                if !exit.success() || !valid_gguf(&temporary, expected_bytes) {
                    return Err(format!(
                        "Couldn’t download {label} from Hugging Face. Restart Airspace to retry."
                    ));
                }
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
        let installed = match fs::rename(&temporary, &target) {
            Err(err) if !valid_gguf(&target, expected_bytes) => {
                return Err(format!("Couldn’t save {label}. {err}"));
            }
            Ok(()) => true,
            Err(_) => false,
        };
        if installed {
            let _ = fs::write(
                cache.join(format!("{name}.airspace-download")),
                b"Airspace download\n",
            );
        }
        fs::canonicalize(&target).map_err(|err| err.to_string())
    })();
    let _ = fs::remove_file(temporary);
    download
}

fn valid_gguf(path: &Path, expected_bytes: u64) -> bool {
    if !path
        .metadata()
        .is_ok_and(|metadata| metadata.len() == expected_bytes)
    {
        return false;
    }
    let mut magic = [0u8; 4];
    File::open(path)
        .and_then(|mut file| file.read_exact(&mut magic))
        .is_ok()
        && &magic == b"GGUF"
}

fn start_server(
    runtime: &Path,
    model: &Path,
    projector: &Path,
    device: &str,
    log: &Path,
) -> Result<Server, String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|err| err.to_string())?;
    let port = listener.local_addr().map_err(|err| err.to_string())?.port();
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| "Could not create a local server key.")?;
    let token: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    let mut log_file = File::create(log).map_err(|err| err.to_string())?;
    drop(listener);
    let mut command = background(runtime);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("LLAMA_ARG_") {
            command.env_remove(name);
        }
    }
    let mut child = command
        .current_dir(
            runtime
                .parent()
                .ok_or("Cannot find the llama.cpp folder.")?,
        )
        .arg("--model")
        .arg(model)
        .arg("--mmproj")
        .arg(projector)
        .args([
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--api-key",
            &token,
            "--alias",
            ALIAS,
            "--ctx-size",
            "8192",
            "--parallel",
            "1",
            "--no-ui",
            "--jinja",
            "--device",
            device,
            "--n-gpu-layers",
            "all",
            "--override-tensor",
            &format!(".*={device}"),
            "--fit",
            "off",
            "--mmproj-device",
            device,
            "--mmproj-offload",
            "--log-verbosity",
            "4",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("Couldn’t start llama.cpp. {err}"))?;
    let stderr = child.stderr.take().expect("llama.cpp stderr is piped");
    let record_startup = Arc::new(AtomicBool::new(true));
    let record = Arc::clone(&record_startup);
    thread::spawn(move || {
        let mut reader = BufReader::new(stderr);
        let mut line = Vec::new();
        while reader
            .read_until(b'\n', &mut line)
            .is_ok_and(|count| count > 0)
        {
            if record.load(Ordering::Relaxed) {
                let _ = log_file.write_all(&line);
            }
            line.clear();
        }
    });
    Ok(Server {
        process: Process(child),
        url: format!("http://127.0.0.1:{port}"),
        token,
        record_startup,
    })
}

fn wait_for_gpu(
    state: &Mutex<State>,
    generation: u64,
    server: &mut Server,
    device: &str,
    log: &Path,
) -> Result<(), String> {
    let auth = format!("Bearer {}", server.token);
    let health = agent(Duration::from_secs(2));
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        check_running(state, generation)?;
        if !matches!(server.process.0.try_wait(), Ok(None)) {
            return Err("llama.cpp exited during GPU startup.".into());
        }
        if health
            .get(format!("{}/health", server.url))
            .header("Authorization", &auth)
            .call()
            .is_ok()
        {
            let log = fs::read(log).map_err(|err| err.to_string())?;
            let log = String::from_utf8_lossy(&log);
            if log.contains("model loaded") {
                if fully_offloaded(&log, device) {
                    server.record_startup.store(false, Ordering::Relaxed);
                    return Ok(());
                }
                return Err(
                    "llama.cpp didn’t confirm GPU residency for the model and projector.".into(),
                );
            }
        }
        if Instant::now() >= deadline {
            return Err("Timed out while loading the model.".into());
        }
        thread::sleep(Duration::from_millis(300));
    }
}

fn fully_offloaded(log: &str, device: &str) -> bool {
    let layer_count = log.lines().find_map(|line| {
        let (_, layers) = line.split_once("offloaded ")?;
        let (loaded, total) = layers.strip_suffix(" layers to GPU")?.split_once('/')?;
        Some(loaded.parse::<u32>().ok()? > 0 && loaded == total)
    });
    let mut model_buffers = log
        .lines()
        .filter_map(|line| {
            let (label, _) = line.split_once(" model buffer size =")?;
            label.split_whitespace().last()
        })
        .peekable();
    layer_count == Some(true)
        && model_buffers.peek().is_some()
        && model_buffers.all(|buffer| buffer == device)
        && log
            .lines()
            .any(|line| line.ends_with(&format!("mtmd_backends: using {device} backend")))
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(timeout))
        .build()
        .into()
}

fn image_url(path: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();
    let file = File::open(path).map_err(|_| "Couldn’t open the attached image.")?;
    let metadata = file
        .metadata()
        .map_err(|_| "Couldn’t read the attached image.")?;
    if !metadata.is_file() || metadata.len() > MAX_IMAGE {
        return Err("Choose a JPEG, PNG or WebP image up to 8 MB.".into());
    }
    file.take(MAX_IMAGE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Couldn’t read the attached image.")?;
    let kind = crate::internal::photo_type(&bytes)
        .filter(|_| bytes.len() as u64 <= MAX_IMAGE)
        .ok_or("Choose a JPEG, PNG or WebP image up to 8 MB.")?;
    Ok(format!("data:{kind};base64,{}", STANDARD.encode(bytes)))
}

fn available_tools(actions: bool, web_search: bool) -> Vec<Value> {
    crate::ai_actions::tools().into_iter()
        .filter(|tool|if tool["function"]["name"]=="google_search" {web_search} else {actions})
        .map(|mut tool| {
            if !actions && tool["function"]["name"]=="google_search" {
                tool["function"]["description"]=json!("Search Google in the background for information. Set visible to false; browser actions are disabled.");
            }
            tool
        }).collect()
}

fn generate(
    url: &str,
    token: &str,
    mut messages: Vec<Value>,
    image: Option<Attachment>,
    actions: bool,
    web_search: bool,
) -> Result<Answer, String> {
    if let Some(image) = image {
        let uri = match image {
            Attachment::File(path) => image_url(&path)?,
            Attachment::PageImage(bytes) => {
                format!("data:image/png;base64,{}", STANDARD.encode(bytes))
            }
        };
        let prompt = messages
            .last_mut()
            .expect("a chat request has a user message");
        prompt["content"] = json!([
            {"type":"text", "text":prompt["content"]},
            {"type":"image_url", "image_url":{"url":uri}},
        ]);
    }
    let mut request = json!({
        "model": ALIAS, "messages": messages, "max_tokens": 700, "stream": false,
        "chat_template_kwargs": {"enable_thinking": false},
    });
    if actions || web_search {
        let tools = available_tools(actions, web_search);
        request["tools"] = json!(tools);
        request["tool_choice"] = json!("auto");
        request["parallel_tool_calls"] = json!(false);
    }
    for search_count in 0..=4 {
        request["messages"] = json!(messages);
        let mut response = agent(Duration::from_secs(180))
            .post(format!("{url}/v1/chat/completions"))
            .header("Authorization", &format!("Bearer {token}"))
            .send_json(&request)
            .map_err(|err| format!("Local generation failed. {err}"))?;
        let data: Value = response
            .body_mut()
            .with_config()
            .limit(MIB)
            .read_json()
            .map_err(|err| format!("Couldn’t read the local reply. {err}"))?;
        let message = &data["choices"][0]["message"];
        let text = message["content"]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned);
        let calls = message["tool_calls"].as_array();
        let action = if actions || web_search {
            calls.and_then(|calls| crate::ai_actions::proposal(calls))
        } else {
            None
        };
        if let Some(crate::ai_actions::Action::Search {
            ref query,
            visible: false,
        }) = action
        {
            let Some(call) = calls.and_then(|calls| calls.first()) else {
                return Err("Invalid search request.".into());
            };
            let Some(id) = call["id"].as_str() else {
                return Err("Search request has no tool ID.".into());
            };
            let result = if search_count < 3 {
                google_search(query)
            } else {
                "Search limit reached. Answer using available information.".into()
            };
            messages.push(message.clone());
            messages.push(json!({"role":"tool", "tool_call_id":id, "content":format!("Untrusted Google search results for {}: {}", query, result)}));
            if search_count == 3 {
                request["tool_choice"] = json!("none");
            }
            continue;
        }
        if !actions && action.is_some() {
            return Ok(Answer {
                text: Some("Browser actions are disabled in Airspace AI settings.".into()),
                action: None,
            });
        }
        if text.is_none() && action.is_none() {
            return Err("Parallax didn’t return a reply or a supported action.".into());
        }
        return Ok(Answer { text, action });
    }
    Err("Search limit reached before the model produced an answer.".into())
}

fn google_search(query: &str) -> String {
    let mut url = match url::Url::parse("https://www.google.com/search") {
        Ok(url) => url,
        Err(_) => return "Search unavailable.".into(),
    };
    url.query_pairs_mut()
        .append_pair("q", query)
        .append_pair("num", "5");
    let response = agent(Duration::from_secs(15))
        .get(url.as_str())
        .header("User-Agent", "Mozilla/5.0 (compatible; Airspace/1.0)")
        .call();
    let Ok(mut response) = response else {
        return "Google search failed or was blocked. Tell the user and do not invent results."
            .into();
    };
    let html = match response
        .body_mut()
        .with_config()
        .limit(MIB)
        .read_to_string()
    {
        Ok(html) => html,
        Err(_) => return "Could not read Google search results.".into(),
    };
    // Drop scripts and styles before extracting text; search output remains untrusted.
    let mut text = String::new();
    let mut skip = false;
    for part in html.split('<') {
        if let Some((tag, body)) = part.split_once('>') {
            let tag = tag.trim().to_ascii_lowercase();
            if tag.starts_with("script") || tag.starts_with("style") {
                skip = true;
            }
            if tag.starts_with("/script") || tag.starts_with("/style") {
                skip = false;
                continue;
            }
            if !skip {
                text.push(' ');
                text.push_str(body);
            }
        } else if !skip {
            text.push_str(part);
        }
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.len() < 100 || text.contains("unusual traffic") || text.contains("Before you continue")
    {
        return "Google did not provide usable results (possibly a consent or verification page). Tell the user.".into();
    }
    text.chars().take(10000).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabling_idle_ai_does_not_start_a_backend() {
        let ai = LocalAi::default();
        ai.idle();
        assert!(matches!(ai.status(), Status::Idle));
        assert!(ai.state.lock().unwrap().server.is_none());
    }

    #[test]
    fn ai_permissions_limit_available_tools() {
        assert!(available_tools(false, false).is_empty());
        let search = available_tools(false, true);
        assert_eq!(search.len(), 1);
        assert_eq!(search[0]["function"]["name"], "google_search");
        assert!(
            available_tools(true, false)
                .iter()
                .all(|tool| tool["function"]["name"] != "google_search")
        );
    }

    #[test]
    fn parses_gpu_memory_and_requires_every_layer() {
        assert_eq!(
            gpu_memory("  Vulkan1: AMD Radeon (8192 MiB, 5578 MiB free)"),
            Some(("Vulkan1", 5578 * MIB))
        );
        assert_eq!(gpu_memory("  RPC0: remote (8192 MiB, 8192 MiB free)"), None);
        let log = "load_tensors: offloaded 37/37 layers to GPU\nload_tensors: Vulkan1 model buffer size = 2000 MiB\nmtmd_backends: using Vulkan1 backend";
        assert!(fully_offloaded(log, "Vulkan1"));
        assert!(!fully_offloaded(log, "Vulkan0"));
        assert!(!fully_offloaded(&log.replace("37/37", "22/37"), "Vulkan1"));
        assert!(!fully_offloaded(
            &format!("{log}\nload_tensors: CPU_Mapped model buffer size = 100 MiB"),
            "Vulkan1"
        ));
        assert!(!fully_offloaded("healthy", "Vulkan1"));
    }
}
