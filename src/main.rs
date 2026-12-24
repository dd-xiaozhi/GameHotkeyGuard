#![windows_subsystem = "windows"]
mod games;
mod rules;
mod windows;

use native_windows_derive::NwgUi;
use native_windows_gui::{self as nwg, NativeUi};
use raw_window_handle::{Win32WindowHandle, WindowHandle};
use rules::{Rules, Settings};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    num::NonZeroIsize,
    path::PathBuf,
    rc::Rc,
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows::Status;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Input::KeyboardAndMouse::VK_ESCAPE,
        WindowsAndMessaging::{PostMessageW, WM_TIMER},
    },
};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtWindows};

fn window_size() -> (i32, i32) {
    let scale = nwg::scale_factor();
    (
        (nwg::Monitor::width() as f64 / scale) as i32 - 60,
        (nwg::Monitor::height() as f64 / scale) as i32 - 110,
    )
}

#[allow(deprecated)]
#[derive(Default, NwgUi)]
pub struct App {
    #[nwg_resource]
    resources: nwg::EmbedResource,
    #[nwg_resource(source_embed:Some(&data.resources),source_embed_id:1)]
    icon: nwg::Icon,
    #[nwg_control(size:(window_size().0.min(964),window_size().1.min(698)),center:true,title:"游戏防误触  ·  Game Hotkey Guard",flags:"MAIN_WINDOW",icon:Some(&data.icon))]
    #[nwg_events(OnWindowClose:[App::hide(SELF, EVT_DATA)], OnResize:[App::resize])]
    window: nwg::Window,

    #[nwg_control(parent:window,icon:Some(&data.icon),tip:Some("游戏防误触"))]
    #[nwg_events(MousePressLeftUp:[App::show], OnContextMenu:[App::menu])]
    tray: nwg::TrayNotification,
    #[nwg_control(parent:window,popup:true)]
    tray_menu: nwg::Menu,
    #[nwg_control(parent:tray_menu,text:"打开设置")]
    #[nwg_events(OnMenuItemSelected:[App::show])]
    open: nwg::MenuItem,
    #[nwg_control(parent:tray_menu,text:"暂停保护（再次点击恢复）")]
    #[nwg_events(OnMenuItemSelected:[App::toggle])]
    pause: nwg::MenuItem,
    #[nwg_control(parent:tray_menu,text:"退出程序")]
    #[nwg_events(OnMenuItemSelected:[App::exit])]
    quit: nwg::MenuItem,
    // 只检查前台变化，无需动画定时器的毫秒级刷新。
    #[nwg_control(parent:window,interval:100,stopped:false)]
    #[nwg_events(OnTimerTick:[App::tick])]
    timer: nwg::Timer,

    rules: RefCell<Option<Rc<Rules>>>,
    settings: RefCell<Settings>,
    status_value: Cell<Option<Status>>,
    path: PathBuf,
    view: RefCell<Option<WebView>>,
    queue: Rc<RefCell<VecDeque<String>>>,
    recording: Cell<Option<Instant>>,
    scan: RefCell<Option<JoinHandle<Vec<games::Game>>>>,
    busy: Cell<bool>,
}

impl App {
    fn hwnd(&self) -> HWND {
        self.window.handle.hwnd().unwrap().cast()
    }

    fn apply(&self, cfg: Settings, save: bool) -> Result<(), String> {
        let rules = if save {
            cfg.save(&self.path)?
        } else {
            cfg.compile()?
        };
        windows::stop();
        self.settings.replace(cfg);
        self.rules.replace(Some(Rc::new(rules)));
        self.refresh();
        Ok(())
    }

    fn send(&self, data: Value) {
        if let Some(view) = self.view.borrow().as_ref() {
            let _ = view.evaluate_script(&format!("window.receive?.({data})"));
        }
    }

    fn command(&self, cmd: &str) -> Result<(), String> {
        match cmd {
            "ready" => {
                self.send(json!({"settings":*self.settings.borrow(),"paused":self.status_value.get()==Some(Status::Paused),"last":windows::last_result()}));
                self.scan();
            }
            "scan" => self.scan(),
            "pick" => {
                let mut picker = nwg::FileDialog::default();
                nwg::FileDialog::builder()
                    .title("选择游戏主程序")
                    .filters("游戏程序(*.exe)")
                    .build(&mut picker)
                    .map_err(|e| e.to_string())?;
                if picker.run(Some(&self.window)) {
                    let path =
                        PathBuf::from(picker.get_selected_item().map_err(|e| e.to_string())?);
                    if !path.is_file()
                        || !path
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                    {
                        return Err("请选择可执行文件。".into());
                    }
                    let exe = path.file_name().unwrap().to_string_lossy();
                    if exe.contains([',', '，']) {
                        return Err("文件名不能包含逗号。".into());
                    }
                    self.send(json!({"picked":exe}));
                }
            }
            "record" => {
                windows::start_record(self.hwnd())?;
                self.recording.set(Some(Instant::now()));
                self.send(json!({"recording":true}));
            }
            "cancel" => self.cancel(),
            "toggle" => self.toggle(),
            "hide" => self.close_view(),
            "quit" => self.exit(),
            text if text.starts_with("save:") => {
                let cfg = serde_json::from_str(&text[5..]).map_err(|e| e.to_string())?;
                self.apply(cfg, true)?;
                self.send(json!({"saved":true}));
            }
            _ => return Err("无法识别的操作。".into()),
        }
        Ok(())
    }

    fn scan(&self) {
        if self.scan.borrow().is_none() {
            self.scan.replace(Some(std::thread::spawn(games::discover)));
        }
    }

    fn cancel(&self) {
        windows::stop_record();
        self.recording.set(None);
    }

    fn tick(&self) {
        if self.busy.replace(true) {
            return;
        }
        let cmd = self.queue.borrow_mut().pop_front();
        if let Some(cmd) = cmd
            && let Err(e) = self.command(&cmd)
        {
            self.cancel();
            self.send(json!({"error":e}));
        }
        if self.scan.borrow().as_ref().is_some_and(|s| s.is_finished()) {
            let games = self.scan.take().unwrap().join().unwrap_or_default();
            self.send(json!({"games":games}));
        }
        if let Some(start) = self.recording.get() {
            let result = windows::record_result();
            if result.is_some() || start.elapsed() >= Duration::from_secs(10) {
                self.cancel();
                match result {
                    None | Some((0, VK_ESCAPE)) => self.send(json!({"cancel":true})),
                    Some((mods, key)) => match rules::chord(mods, key) {
                        Ok(combo) => self.send(json!({"combo":combo})),
                        Err(e) => self.send(json!({"error":e})),
                    },
                }
            }
        } else {
            self.refresh();
        }
        self.busy.set(false);
    }

    fn refresh(&self) {
        if self.status_value.get() != Some(Status::Paused)
            && let Some(rules) = self.rules.borrow().as_ref()
        {
            self.display(windows::refresh(rules));
        }
    }

    fn display(&self, status: Status) {
        if self.status_value.replace(Some(status)) == Some(status) {
            return;
        }
        let text = match status {
            Status::Active => "已匹配游戏 · 正在监听快捷键",
            Status::Idle => "等待游戏进入前台",
            Status::Paused => "已暂停 · 所有按键已放行",
            Status::Failed => "启用失败 · 未拦截按键",
        };
        let paused = status == Status::Paused;
        self.pause.set_checked(paused);
        self.tray.set_tip(&format!("游戏防误触 | {text}"));
        self.send(json!({"paused":paused,"status":text,"last":windows::last_result()}));
    }

    fn toggle(&self) {
        if self.status_value.get() == Some(Status::Paused) {
            self.status_value.set(None);
            self.refresh();
        } else {
            windows::stop();
            self.display(Status::Paused);
        }
    }

    fn bounds(&self) -> wry::Rect {
        let (w, h) = self.window.size();
        wry::Rect {
            position: wry::dpi::LogicalPosition::new(0, 0).into(),
            size: wry::dpi::LogicalSize::new(w, h).into(),
        }
    }
    fn resize(&self) {
        if let Ok(view) = self.view.try_borrow()
            && let Some(v) = view.as_ref()
        {
            let _ = v.set_bounds(self.bounds());
        }
    }
    fn open_view(&self) -> Result<(), Box<dyn std::error::Error>> {
        let hwnd = Win32WindowHandle::new(NonZeroIsize::new(self.hwnd() as isize).unwrap());
        // NWG 主窗口的生命周期覆盖该子视图。
        let host = unsafe { WindowHandle::borrow_raw(hwnd.into()) };
        let queue = self.queue.clone();
        #[allow(deprecated)]
        let (timer_window, timer_id) = self.timer.handle.timer().unwrap();
        let local = Cell::new(true);
        let view = WebViewBuilder::new()
            .with_html(include_str!("settings.html"))
            .with_background_color((241, 245, 245, 255))
            .with_bounds(self.bounds())
            .with_hotkeys_zoom(false)
            .with_devtools(false)
            .with_default_context_menus(false)
            .with_browser_accelerator_keys(false)
            .with_navigation_handler(move |url| {
                local.replace(false) && (url == "about:blank" || url.starts_with("data:text/html"))
            })
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_ipc_handler(move |req| {
                queue.borrow_mut().push_back(req.into_body());
                // 退出 WebView 回调后再处理对话框和录制，避免等待下次轮询。
                unsafe {
                    PostMessageW(timer_window.cast(), WM_TIMER, timer_id as usize, 0);
                }
            })
            .build_as_child(&host)?;
        self.view.replace(Some(view));
        Ok(())
    }
    fn show(&self) {
        if self.view.borrow().is_none()
            && let Err(e) = self.open_view()
        {
            nwg::error_message("设置窗口打开失败", &e.to_string());
            return;
        }
        self.window.set_visible(true);
        if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(self.hwnd()) != 0 } {
            self.window.restore();
        }
        self.window.set_focus();
        self.resize();
    }
    fn close_view(&self) {
        self.cancel();
        self.window.set_visible(false);
        self.view.take();
        self.queue.borrow_mut().clear();
    }
    fn hide(&self, event: &nwg::EventData) {
        if let nwg::EventData::OnWindowClose(data) = event {
            data.close(false);
        }
        self.close_view();
    }
    fn menu(&self) {
        let (x, y) = nwg::GlobalCursor::position();
        self.tray_menu.popup(x, y);
    }

    fn exit(&self) {
        windows::stop();
        nwg::stop_thread_dispatch();
    }
}

fn run(path: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    nwg::init()?;
    let cfg = Settings::load(&path)?;
    let app = App::build_ui(App {
        path,
        ..Default::default()
    })?;
    app.apply(cfg, false)?;
    app.open_view()?;
    app.show();
    nwg::dispatch_thread_events();
    app.close_view();
    windows::stop();
    Ok(())
}

fn main() {
    if let Err(e) = start() {
        nwg::error_message("游戏防误触", &e.to_string());
    }
}

fn start() -> Result<(), Box<dyn std::error::Error>> {
    windows::single_instance()?;
    run(std::env::current_exe()?.with_file_name("settings.toml"))
}
