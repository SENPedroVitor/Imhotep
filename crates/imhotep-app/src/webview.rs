use super::{hub::HubMsg, Message};
use iced::{window, Size, Task};
use raw_window_handle::RawWindowHandle;
use std::cell::RefCell;

#[derive(Clone, Debug)]
pub(super) struct Request {
    pub generation: u64,
    pub action: &'static str,
    pub url: String,
    pub area: Size,
}
impl Request {
    pub fn task(self) -> Task<Message> {
        let gen = self.generation;
        window::oldest().and_then(move |id| {
            let req = self.clone();
            window::size(id).then(move |size| {
                let req = req.clone();
                window::scale_factor(id).then(move |scale| {
                    let req = req.clone();
                    window::run(id, move |parent| {
                        let action = req.action;
                        let rect = [
                            ((size.width - 12. - req.area.width).max(0.) * scale).round() as i32,
                            ((size.height - 12. - req.area.height).max(0.) * scale).round() as i32,
                            (req.area.width * scale).round().max(1.) as i32,
                            (req.area.height * scale).round().max(1.) as i32,
                        ];
                        let result = STATE.with(|s| {
                            let mut state = s.borrow_mut();
                            if state.0 > gen {
                                return Ok(None);
                            }
                            if state.0 < gen || action == "close" {
                                state.1 = None;
                                state.0 = gen;
                            }
                            if action == "close" {
                                return Ok(None);
                            }
                            if state.1.is_none() {
                                if action != "go" {
                                    return Ok(None);
                                }
                                let handle = parent.window_handle().map_err(|e| e.to_string())?;
                                let trace = std::env::var_os("IMHOTEP_TRACE_STARTUP").is_some();
                                if trace {
                                    eprintln!("Imhotep: creating child browser");
                                }
                                state.1 = Some(Host::new(handle.as_raw(), rect)?);
                                if trace {
                                    eprintln!("Imhotep: child browser ready");
                                }
                            }
                            let host = state.1.as_mut().unwrap();
                            host.command(action, &req.url, rect)?;
                            Ok(if action == "check" {
                                host.address()
                            } else {
                                None
                            })
                        });
                        Message::Hub(HubMsg::NativeResult(gen, result))
                    })
                })
            })
        })
    }
}

thread_local! {static STATE: RefCell<(u64,Option<Host>)>=const{RefCell::new((0,None))};}

#[cfg(target_os = "linux")]
struct Host(
    std::process::Child,
    std::sync::Arc<std::sync::Mutex<Option<String>>>,
);
#[cfg(target_os = "linux")]
impl Host {
    fn new(raw: RawWindowHandle, _: [i32; 4]) -> Result<Self, String> {
        let xid = match raw {
            RawWindowHandle::Xlib(x) => x.window as u64,
            RawWindowHandle::Xcb(x) => x.window.get() as u64,
            _ => return Err("WebKitGTK requer X11 ou XWayland. Use o modo de captura.".into()),
        };
        let mut child = std::process::Command::new("/usr/bin/python3")
            .args([
                "-I",
                "-u",
                "-c",
                include_str!("webkit.py"),
                &xid.to_string(),
            ])
            .env("GDK_BACKEND", "x11")
            .env("GDK_SCALE", "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let address = std::sync::Arc::new(std::sync::Mutex::new(None));
        let latest = address.clone();
        let output = child.stdout.take().ok_or("Sem canal do WebKit")?;
        std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(output)
                .lines()
                .map_while(Result::ok)
            {
                if let Ok(url) = serde_json::from_str::<String>(&line) {
                    if let Ok(mut current) = latest.lock() {
                        *current = Some(url);
                    }
                }
            }
        });
        Ok(Self(child, address))
    }
    fn address(&self) -> Option<String> {
        self.1.lock().ok()?.clone()
    }
    fn command(&mut self, action: &str, url: &str, rect: [i32; 4]) -> Result<(), String> {
        use std::io::Write;
        let err = "WebKitGTK indisponível. Confira python3-gi e gir1.2-webkit2-4.1 ou use Captura.";
        if self.0.try_wait().map_err(|e| e.to_string())?.is_some() {
            return Err(err.into());
        }
        if action == "check" {
            return Ok(());
        }
        writeln!(
            self.0.stdin.as_mut().ok_or(err)?,
            "{}",
            serde_json::json!({"action":action,"url":url,"rect":rect})
        )
        .map_err(|_| err.to_string())
    }
}
#[cfg(target_os = "linux")]
impl Drop for Host {
    fn drop(&mut self) {
        self.0.stdin.take();
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(windows)]
struct Host(wry::WebView);
#[cfg(windows)]
fn bounds([x, y, w, h]: [i32; 4]) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::PhysicalPosition::new(x, y).into(),
        size: wry::dpi::PhysicalSize::new(w as u32, h as u32).into(),
    }
}
#[cfg(windows)]
impl Host {
    fn address(&self) -> Option<String> {
        self.0.url().ok()
    }
    fn new(raw: RawWindowHandle, rect: [i32; 4]) -> Result<Self, String> {
        // Called on the Iced event thread while the owning window handle is borrowed.
        let parent = unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) };
        // Keep runtime metadata out of portable packages and read-only installs.
        let profile = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("Imhotep")
            .join("WebView2");
        std::fs::create_dir_all(&profile).map_err(|e| format!("Perfil WebView2: {e}"))?;
        let mut context = wry::WebContext::new(Some(profile));
        wry::WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(bounds(rect))
            .with_incognito(true)
            .with_navigation_handler(|url| {
                url == "about:blank" || url.starts_with("https://") || url.starts_with("http://")
            })
            .with_download_started_handler(|_, _| false)
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .build_as_child(&parent)
            .map(Self)
            .map_err(|e| format!("WebView2 indisponível: {e}"))
    }
    fn command(&mut self, action: &str, url: &str, rect: [i32; 4]) -> Result<(), String> {
        if action == "check" {
            return Ok(());
        }
        self.0.set_bounds(bounds(rect)).map_err(|e| e.to_string())?;
        match action {
            "go" => self.0.load_url(url),
            "back" => self.0.evaluate_script("history.back()"),
            "next" => self.0.evaluate_script("history.forward()"),
            "reload" => self.0.reload(),
            _ => Ok(()),
        }
        .map_err(|e| e.to_string())
    }
}
#[cfg(not(any(windows, target_os = "linux")))]
struct Host;
#[cfg(not(any(windows, target_os = "linux")))]
impl Host {
    fn address(&self) -> Option<String> {
        None
    }
    fn new(_: RawWindowHandle, _: [i32; 4]) -> Result<Self, String> {
        Err("Use Captura".into())
    }
    fn command(&mut self, _: &str, _: &str, _: [i32; 4]) -> Result<(), String> {
        Ok(())
    }
}
