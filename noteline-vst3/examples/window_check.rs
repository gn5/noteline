//! Checks the plugin's window code without a host: opens the editor in a hidden window, types on
//! it with real key events, and saves what it drew.
//!   cargo run -p noteline-vst3 --example window_check   ->   target/frames/vst3_editor.png
fn main() {
    std::fs::create_dir_all("target/frames").unwrap();
    let path = std::fs::canonicalize("target/frames").unwrap().join("vst3_editor.png");
    match noteline_vst3::window_check(path.to_str().unwrap()) {
        Ok(s) => println!("ok: {s}\nwrote {}", path.display()),
        Err(e) => { eprintln!("failed: {e}"); std::process::exit(1); }
    }
}
