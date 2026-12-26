# Airspace

Airspace is a lightweight AI-first browser built in Rust. The Windows prototype uses cef-rs directly for Chromium rendering, native browser controls, and the Windows sandbox bootstrap.

## Run the prototype

From the repository root in a Visual Studio Developer PowerShell, use the Rust MSVC toolchain and Visual Studio Build Tools with Desktop development with C++. Make sure `cmake` and `ninja` are on PATH. The first build downloads CEF.

If `cargo test` or a build reports that CMake cannot find Ninja, open **Developer PowerShell for Visual Studio**. If Ninja is still unavailable, add the Ninja directory inside your Visual Studio installation to the current session. For example, with Visual Studio 2026 Build Tools:

```powershell
$env:Path = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja;$env:Path"
ninja --version
cargo test --locked
```

Adjust the installation path for your Visual Studio edition and version. The developer shell also sets the compiler and Windows SDK environment needed by CEF.

```powershell
cargo build --locked --lib
cargo run --locked --example bundle -- target/airspace-address
.\target\airspace-address\airspace.exe
```

## Browser controls

Press **Ctrl+T** for the floating picker. Click **+** to open a blank tab and use the picker to fill it. Press **Ctrl+L** to edit the current tab’s address in the same picker. Enter a domain, HTTP(S) URL or search. Arrow keys select a matching open tab, Enter confirms and Escape dismisses. An empty picker offers a blank tab.

Tabs appear in the left sidebar. Right-click a tab to pin it, middle-click to close it, or use **Ctrl+W**. **Ctrl+Tab** cycles tabs. Use **Alt+Left** and **Alt+Right** for history and **Ctrl+R** or **F5** to reload. User-initiated HTTP(S) popups open as tabs. Unsolicited popups are blocked.

Use the inline Spaces switcher below pinned sites to create, switch, customize, or delete spaces. Each space keeps its open tabs while Airspace is running and saves its theme, accent (including a custom color), wallpaper, homepage, pinned sites, and startup addresses separately. Closing the last tab leaves the space homepage open without a tab. Pinned sites stay as shortcuts when their tabs are closed; click a shortcut to open it, or right-click it to unpin. In space customization, “Open pinned sites on startup” is off by default.


On first launch, personalize the dark theme, tab layout, search engine and home page. Revisit setup at `airspace://welcome`. The **Customize** button on `airspace://home` changes the clock, date, wallpaper, and optional Google search bar. The built-in Pexels photographs are bundled with Airspace; searches entered in the Google bar are sent to Google. Choose a thumbnail or import a JPEG, PNG or WebP up to 20 MB. Airspace keeps a local copy of your most recent photo in `%LOCALAPPDATA%\Airspace\wallpaper.bin` until you replace it. Daily fields uses local calendar dates and bundled images, with no background photo requests.

Press Ctrl+H to search saved browsing history and clear it with one confirmation. Ctrl+Shift+T reopens recently closed tabs or the last closed window in the current window; saved recovery entries follow history privacy settings. Ctrl+Plus, Ctrl+Minus, and Ctrl+0 adjust or reset website zoom.

Settings include controls for history recording and suggestions, optional clearing of history and site data after a normal exit, AI permissions, interface contrast, text size, motion, focus outlines, zoom, and scrollbars. **Management and Reset** can run setup again or clear selected local data. Cookies, cache, and site data are cleared after all Airspace windows close and Airspace is reopened. Reset keeps downloaded files, bundled models, and unrelated user-provided files; active downloads stay in the list.

**Ctrl+,** opens `airspace://settings` in a tab. The toolbar has Downloads and a three-dot menu. Choose About Airspace from the menu to open `airspace://settings/about`. Windows 11 can render Mica or Mica Alt on the native frame. Website colors are controlled by the websites.

The bundled Pexels photos are by [Charl Durand](https://www.pexels.com/photo/vast-green-wheat-field-landscape-6566987/), [Andreas Ebner](https://www.pexels.com/photo/sunset-over-a-field-and-trees-in-the-countryside-15985736/), [Alex Moliski](https://www.pexels.com/photo/a-field-of-wildflowers-in-the-mountains-27600632/) [Idean Azad](https://www.pexels.com/photo/golden-sunset-through-wheat-field-34151777/), [Alessandro Bonfiglio](https://www.pexels.com/photo/landscape-of-the-mountains-and-a-lake-20462573/), [Jonathan Clark](https://www.pexels.com/photo/rocks-on-sea-coast-at-sunset-14875844/), [Jonathan Cooper](https://www.pexels.com/photo/mountains-landscape-with-lake-11893882/), and [Francesco Ungaro](https://www.pexels.com/photo/breathtaking-mountain-landscape-with-lake-view-29512276/).

**Ctrl+J** opens the downloads dropdown. The toolbar button appears during transfers and for 20 seconds after the last one ends. Choose a folder and save behavior in **Settings → Downloads**. Clearing finished entries leaves files on disk. **F12** or **Ctrl+Shift+I** opens the docked CEF Inspector. Right-click **Inspect** to select an element. Adjust the width using the slider above the Inspector. **Ctrl+U** opens a snapshot of page source in an Airspace tab.

The interface bundles Font Awesome Free. The [Font Awesome license](src/assets/fontawesome-LICENSE.txt) is included in the source tree.

The bundle places CEF's Windows bootstrap alongside `airspace.dll` and the Chromium runtime files. Keep the directory together when running it.

## Local AI

Airspace AI is off by default. Opt in during setup or in Settings → Airspace AI; while it is disabled or not ready, **Ctrl+Shift+J** is disabled. When ready, press **Ctrl+Shift+J** to toggle the inline composer at the bottom of the page. Replies appear directly above it. You can also type `@ai` and a prompt in the Ctrl+T picker. Ask for a summary or key takeaways from a tab. Right-click selected text to explain, rewrite, or translate it. Use **Attach image** to add a JPEG, PNG, or WebP up to 8 MB. **Send image to Airspace AI** on a web image opens the composer and starts a local description. Ask follow-up questions or use **Read image text** to transcribe visible text.

Browser actions let Parallax open sites, switch tabs, scroll, and click visible links and buttons across multiple steps. It can also send search queries to Google in the background to gather information, or open a Google search in a tab when requested. The pointer icon in the composer turns actions on or off. Actions share open tab titles and a short excerpt from the current page with the local model. Press **Esc** to stop actions and take control. Sign-ins, payments, personal information, and submissions are handed back to you.

The AI runtime and model remain unloaded until the assistant is opened. Prompts, tab excerpts, and images go to the local llama.cpp process over loopback. Chat lives in memory.

When Airspace AI is enabled and first opened, Airspace loads [Parallax 2.6 Mini](https://huggingface.co/parallaxlabs/parallax-2.6-mini/tree/main) and its [shared vision projector](https://huggingface.co/parallaxlabs/parallax-2.5-mini/resolve/main/parallax-2.5-mini-mmproj.gguf) on demand. It tries Q4_K_M, Q3_K_M, and Q2_K in that order, downloads missing weights as needed, and enables AI when the model and projector load with full GPU layer offload. Systems without enough available GPU memory can still browse and see the reason above the AI composer. With permission, Airspace downloads the GPU runtime from GitHub and the required models from Hugging Face to `%LOCALAPPDATA%\Airspace\AI` by default. Choose a different folder in setup or Settings → Airspace AI. Changing the folder does not move or delete existing files. The runtime download is checked against the published release SHA-256 before extraction.

For a fresh Windows x64 development bundle, extract the [Vulkan llama.cpp b13368 runtime](https://github.com/ggml-org/llama.cpp/releases/download/b13368/llama-b13368-bin-win-vulkan-x64.zip) into a `llama` folder beside `airspace.exe`. To use existing weights offline, place the original GGUF files in the neighboring `models` folder. You can use `AIRSPACE_LLAMA_SERVER`, `AIRSPACE_AI_MODEL`, and `AIRSPACE_AI_MMPROJ` to point to local files. Model overrides use the published Q4_K_M, Q3_K_M, or Q2_K filename. Startup diagnostics are recorded in `%LOCALAPPDATA%\Airspace\llama-server-<process ID>-<quant>-<GPU>.log`.

## Windows protocol links

Register the Windows handler for an installed build with `scripts/register-protocol.ps1 -AirspaceExecutable <path to airspace.exe>`. Links such as `airspace://`, `airspace://settings`, `airspace://downloads`, `airspace://ai`, and `airspace://new-tab` open the matching browser action.

### Windows installer

Run `python scripts/build-installer.py` after building `target/airspace` to produce `target/Airspace-0.158.2-Setup.exe`. The packaging script requires the Windows .NET Framework compiler and the bundled CEF runtime. It excludes the AI runtime and models. The per-user installer installs to `%LOCALAPPDATA%\Programs\Airspace`, adds a Start menu shortcut, registers Airspace as an available browser, and appears in Windows Installed Apps. AI downloads are optional. Uninstall keeps browser profile data, AI downloads, and unrelated files. Windows may remove the uninstaller itself after a restart. The installer is not code-signed.

## Opening links and documents

Airspace registers as an available handler for HTTP, HTTPS, HTML, XHTML, and PDF; choose your preferred defaults in Windows Settings. Local PDFs and web URLs ending in `.pdf` open in the built-in PDF.js reader, with page navigation and zoom. The reader currently limits PDFs to 256 MiB; password-protected documents are not supported.

## Memory and page controls

Background memory cleanup periodically asks inactive tabs and hidden Airspace controls to collect unused JavaScript memory without discarding or reloading pages. It skips active and loading tabs and can be disabled in Home and startup settings. The themed color picker, checkbox, and slider treatment is applied to ordinary web controls where the page allows injected styles; sites with restrictive policies or isolated controls may retain their own presentation.
