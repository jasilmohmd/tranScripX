#![cfg_attr(windows, windows_subsystem = "windows")]
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn main() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let exe = std::env::current_exe()?;
            let dir = exe.parent().ok_or("Cannot locate the application directory")?;
            let resources = dir.join("resources");
            let mut command = if resources.is_dir() {
                let mut cmd = Command::new(resources.join("transcripx-engine.exe"));
                cmd.current_dir(&resources).env("TRANSCRIPX_ROOT", &resources)
                    .env("TRANSCRIPX_PACKAGED", "1");
                if std::env::var_os("TRANSCRIPX_DATA").is_none() {
                    let folder = if resources.join("whisper-only").is_file() {
                        "whisper-sessions"
                    } else {
                        "sessions"
                    };
                    cmd.env("TRANSCRIPX_DATA", app.path().app_local_data_dir()?.join(folder));
                }
                cmd
            } else {
                // Only the explicit workspace layout can use the development engine.
                let root = dir.ancestors().nth(3).filter(|root|
                    root.join("desktop/target/release") == dir && root.join("rust/Cargo.toml").is_file()
                ).ok_or("Missing tranScripX resources folder")?;
                let mut cmd = Command::new(root.join(".build/backend/release/transcripx-engine.exe"));
                cmd.current_dir(root);
                cmd
            };
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                command.creation_flags(0x08000000);
            }
            let mut child = Server(command.args(["serve", "--port", "0", "--no-open"])
                .stdout(Stdio::piped()).spawn()?);
            let mut line = String::new();
            BufReader::new(child.0.stdout.take().unwrap()).read_line(&mut line)?;
            let url: tauri::Url = line.trim().strip_prefix("tranScripX running at ")
                .ok_or("Could not start the local server")?.parse()?;
            if url.host_str() != Some("127.0.0.1") || url.scheme() != "http" {
                return Err("Unexpected server address".into());
            }
            let origin = url.origin();
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("tranScripX").inner_size(1220., 820.).min_inner_size(890., 650.)
                .on_navigation(move |next| next.origin() == origin)
                .build()?;
            app.manage(std::sync::Mutex::new(Some(child)));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Failed to start tranScripX");
    app.run(|app, event| {
        if let tauri::RunEvent::Exit = event {
            app.state::<std::sync::Mutex<Option<Server>>>().lock().unwrap().take();
        }
    });
}
