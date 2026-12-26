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
            let root = exe.ancestors().find(|dir| dir.join(".build/backend/release/transcripx-engine.exe").exists())
                .ok_or("Build the local backend first")?;
            let mut command = Command::new(root.join(".build/backend/release/transcripx-engine.exe"));
            command.current_dir(root);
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
