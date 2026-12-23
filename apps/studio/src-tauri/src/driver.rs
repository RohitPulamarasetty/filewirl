//! A way for tests to work the real window: the real pages, commands, engine
//! and saved files, on platforms without a WebDriver for the system web view.
//!
//! Compiled only with the `ui-driver` feature, which `build.rs` refuses for
//! anything but a `-uitest.` version. It listens on this computer only, at the
//! port in `FILEWIRL_UI_DRIVER`, and does three things:
//!
//! * `POST /eval` runs a script in the page and answers with its result;
//! * `POST /pick` sets the answer of the next system chooser: a JSON list of
//!   paths, where an empty list is Cancel;
//! * `POST /drop` drops a JSON list of paths on the window.
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{Mutex, mpsc},
    time::Duration,
};
use tauri::Manager;
use tauri_plugin_dialog::FilePath;

static PICKS: Mutex<Option<Vec<PathBuf>>> = Mutex::new(None);

/// Stands in for the system chooser. Asking without a queued answer cancels.
pub struct Picker;
impl Picker {
    pub fn add_filter(self, _: impl Into<String>, _: &[&str]) -> Self {
        self
    }
    fn next() -> Option<Vec<FilePath>> {
        let picked = PICKS.lock().unwrap().take()?;
        (!picked.is_empty()).then(|| picked.into_iter().map(FilePath::Path).collect())
    }
    pub fn blocking_pick_files(self) -> Option<Vec<FilePath>> {
        Self::next()
    }
    pub fn blocking_pick_file(self) -> Option<FilePath> {
        Self::next()?.into_iter().next()
    }
    pub fn blocking_pick_folder(self) -> Option<FilePath> {
        self.blocking_pick_file()
    }
}

pub fn start(app: tauri::AppHandle) {
    let Some(port) = std::env::var("FILEWIRL_UI_DRIVER")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
    else {
        return;
    };
    // The window may sit behind others or on a locked screen while tests run;
    // WebKit would then stop drawing and slow every timer.
    #[cfg(target_os = "macos")]
    if let Some(window) = app.get_webview_window("studio") {
        let _ = window.with_webview(|view| unsafe {
            let view = view.inner().cast::<objc2::runtime::AnyObject>();
            let _: () = objc2::msg_send![&*view, _setWindowOcclusionDetectionEnabled: false];
        });
        // WebKit looks again only when the window appears.
        let _ = window.hide();
        let _ = window.show();
    }
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("ui-driver port");
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let app = app.clone();
            std::thread::spawn(move || {
                let _ = serve(&app, stream);
            });
        }
    });
}

fn serve(app: &tauri::AppHandle, mut stream: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let path = line.split(' ').nth(1).unwrap_or("").to_owned();
    let mut length = 0;
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let (code, answer) = match answer(app, &path, &body) {
        Ok(answer) => (200, answer),
        Err(why) => (500, serde_json::Value::String(why).to_string()),
    };
    write!(
        stream,
        "HTTP/1.1 {code} x\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
        answer.len()
    )
}

fn answer(app: &tauri::AppHandle, path: &str, body: &[u8]) -> Result<String, String> {
    let window = app
        .get_webview_window("studio")
        .ok_or("There is no Studio window.")?;
    let paths = || serde_json::from_slice::<Vec<PathBuf>>(body).map_err(|e| e.to_string());
    match path {
        "/eval" => {
            let script = String::from_utf8(body.to_vec()).map_err(|e| e.to_string())?;
            let (send, receive) = mpsc::channel();
            window
                .eval_with_callback(script, move |answer| {
                    let _ = send.send(answer);
                })
                .map_err(|e| e.to_string())?;
            receive
                .recv_timeout(Duration::from_secs(20))
                .map_err(|_| "The page did not answer.".to_owned())
        }
        "/pick" => {
            // The latest answer only: one meant for a chooser that never opened must not reach the next.
            *PICKS.lock().unwrap() = Some(paths()?);
            Ok("true".into())
        }
        "/drop" => {
            let event = tauri::DragDropEvent::Drop {
                paths: paths()?,
                position: tauri::PhysicalPosition::new(400.0, 300.0),
            };
            crate::workspace::dropped(&window.as_ref().window(), &event);
            Ok("true".into())
        }
        _ => Err("Unknown request.".into()),
    }
}
