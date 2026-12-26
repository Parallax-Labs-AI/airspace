use std::path::PathBuf;

#[path = "bundle/windows_icon.rs"]
mod windows_icon;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let target = cef::build_util::metadata::get_cargo_metadata()?.target_directory();
    let output = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| target.join("bundle"));
    let bundle = cef::build_util::win::bundle(&output, &target.join("debug"), "airspace")?;
    windows_icon::install(&bundle)?;
    std::fs::write(
        output.join("fontawesome-LICENSE.txt"),
        include_bytes!("../src/assets/fontawesome-LICENSE.txt"),
    )?;
    std::fs::write(
        output.join("pdfjs-LICENSE.txt"),
        include_bytes!("../src/assets/pdfjs/LICENSE"),
    )?;
    println!("Run {}", bundle.display());
    Ok(())
}
