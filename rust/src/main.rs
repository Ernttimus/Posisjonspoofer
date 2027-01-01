//! Simuler GPS-posisjonen på din egen iPhone via USB (Apples utviklerverktøy, ingen jailbreak).
#![windows_subsystem = "windows"]

mod android;
mod app;
mod drive;
mod net;
mod phone;
mod server;
mod signal;
mod walk;

use std::{path::Path, time::Duration};

use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::{Theme, WindowBuilder},
};
use tokio::{runtime::Runtime, sync::oneshot, task::JoinHandle, time::timeout};
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

use app::App;
use phone::{Command, Kind};

fn main() {
    let runtime = Runtime::new().expect("kunne ikke starte");
    let (app, commands) = App::new();
    let worker_app = app.clone();
    in_background(&runtime, move || phone::worker(worker_app, commands));

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, log] = arguments.as_slice()
        && let Some(kind) = test_target(flag)
    {
        runtime.block_on(self_test(&app, kind, Path::new(log)));
        return;
    }
    let adb = runtime.spawn(android::start_server());
    let watch_app = app.clone();
    in_background(&runtime, move || phone::watch(watch_app));
    if let Err(error) = show_window(runtime, app, adb) {
        alert(&format!("Programmet kunne ikke åpne vinduet. Mangler Microsoft Edge WebView2?\nCould not open the window. Is Microsoft Edge WebView2 missing?\n\n{error}"));
    }
}

/// Kjør i egen tråd. iPhone-biblioteket kan ikke flyttes mellom tråder underveis.
fn in_background<F: Future<Output = ()>>(runtime: &Runtime, work: impl FnOnce() -> F + Send + 'static) {
    let handle = runtime.handle().clone();
    std::thread::spawn(move || handle.block_on(work()));
}

fn test_target(flag: &str) -> Option<Kind> {
    match flag {
        "--selftest" => Some(Kind::Iphone),
        "--selftest-android" => Some(Kind::Android),
        _ => None,
    }
}

/// Koble til telefonen uten å endre posisjonen, og skriv resultatet til en fil.
async fn self_test(app: &App, kind: Kind, log: &Path) {
    if kind == Kind::Android {
        android::start_server().await;
    }
    let (reply, result) = oneshot::channel();
    app.send(Command::Test(kind, reply)).await;
    let text = match result.await {
        Ok(Ok(())) => "OK\n".to_owned(),
        Ok(Err(problem)) => format!("{problem}\n"),
        Err(_) => "Avbrutt\n".to_owned(),
    };
    let _ = std::fs::write(log, text);
}

fn show_window(runtime: Runtime, app: App, adb: JoinHandle<bool>) -> Result<(), Box<dyn std::error::Error>> {
    let url = runtime.block_on(server::Server::new(app.clone()).start())?;
    let events = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("Posisjonspoofer")
        .with_inner_size(LogicalSize::new(1180.0, 800.0))
        .with_theme(Some(Theme::Dark))
        .with_min_inner_size(LogicalSize::new(420.0, 480.0))
        .build(&events)?;
    let mut context = WebContext::new(Some(net::data_dir().join("vindu")));
    let home = url.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(&url)
        .with_background_color((0x17, 0x19, 0x1c, 255))
        .with_navigation_handler(move |target| target.starts_with(&home))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .build(&window)?;

    let mut adb = Some(adb);
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let _keep = (&webview, &context);
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = event {
            window.set_visible(false);
            // Gi telefonen ekte GPS tilbake før vi slutter
            runtime.block_on(async {
                let (done, finished) = oneshot::channel();
                let quit = async {
                    app.send(Command::Quit(done)).await;
                    let _ = finished.await;
                };
                let _ = timeout(Duration::from_secs(8), quit).await;
                if let Some(adb) = adb.take()
                    && let Ok(Ok(true)) = timeout(Duration::from_secs(1), adb).await
                {
                    android::stop_server().await;
                }
            });
            *flow = ControlFlow::Exit;
        }
    })
}

fn alert(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("Posisjonspoofer"));
    // SAFETY: begge tekstene er nullterminerte og lever til kallet er ferdig
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR) };
}
