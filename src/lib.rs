#[cfg(not(target_os = "windows"))]
compile_error!("The Airspace prototype currently targets Windows.");

#[cfg(target_os = "windows")]
mod appearance;

#[cfg(target_os = "windows")]
mod backdrop;

#[cfg(target_os = "windows")]
mod browser;

#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "windows")]
mod internal;

#[cfg(target_os = "windows")]
mod history;

#[cfg(target_os = "windows")]
mod local_ai;

#[cfg(target_os = "windows")]
mod downloads;

#[cfg(target_os = "windows")]
mod ai_actions;
#[cfg(target_os = "windows")]
mod starter_pins;

#[cfg(target_os = "windows")]
mod workspaces;

#[cfg(target_os = "windows")]
mod reset;

#[cfg(target_os = "windows")]
mod recent;
