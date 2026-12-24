use crate::rules::{ALT, CTRL, Filter, Rules, SHIFT};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
    rc::Rc,
};
use windows_sys::{
    Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND},
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub fn single_instance() -> Result<(), String> {
    // 互斥体由系统在进程退出时释放。
    unsafe {
        let handle = CreateMutexW(null(), 0, w!("Local\\GameHotkeyGuard-2B911A04"));
        if handle.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            return Err("防误触工具已运行，请点击任务栏托盘中的键盘盾牌。".into());
        }
    }
    Ok(())
}

fn foreground() -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    }
    pid
}

fn elevated(process: windows_sys::Win32::Foundation::HANDLE) -> Option<bool> {
    let mut token = null_mut();
    let mut info = TOKEN_ELEVATION::default();
    let mut len = 0;
    unsafe {
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut info as *mut TOKEN_ELEVATION).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        CloseHandle(token);
        (ok != 0).then_some(info.TokenIsElevated != 0)
    }
}

fn target(pid: u32, rules: &Rules) -> Option<(String, bool)> {
    if pid == 0 {
        return None;
    }
    let mut path = [0; 1024];
    let mut len = path.len() as u32;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
        let name = (ok != 0)
            .then(|| String::from_utf16_lossy(&path[..len as usize]))
            .and_then(|path| path.rsplit('\\').next().map(str::to_owned))
            .filter(|name| rules.targets(name));
        let higher = name.is_some()
            && elevated(process) == Some(true)
            && elevated(GetCurrentProcess()) == Some(false);
        CloseHandle(process);
        name.map(|name| (name, higher))
    }
}

struct Session {
    game: String,
    higher: bool,
    pid: u32,
    hook: HHOOK,
    rules: Rc<Rules>,
    filter: Filter,
}

// Windows 把低级回调派发给安装它的 GUI 线程。
thread_local! {
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
    static ACTIVE: RefCell<Option<Session>> = const { RefCell::new(None) };
}

pub fn last_result() -> String {
    LAST.with_borrow(Clone::clone)
}

pub fn stop() {
    if let Some(session) = ACTIVE.take() {
        let warning = if session.higher {
            " · 游戏权限更高，可能影响拦截"
        } else {
            ""
        };
        LAST.set(format!(
            "上次匹配 {} · 拦截 {} 次{}",
            session.game, session.filter.intercepted, warning
        ));
        unsafe {
            UnhookWindowsHookEx(session.hook);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    Active,
    Paused,
    Failed,
}

pub fn refresh(rules: &Rc<Rules>) -> Status {
    let pid = foreground();
    let current = ACTIVE.with_borrow(|s| s.as_ref().map(|s| (s.pid, s.filter.paused)));
    if let Some((prev, paused)) = current {
        if !paused && prev == pid {
            return Status::Active;
        }
        stop();
        if paused {
            return Status::Paused;
        }
    }
    let Some((game, higher)) = target(pid, rules) else {
        return Status::Idle;
    };
    let hook =
        unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_event), GetModuleHandleW(null()), 0) };
    if hook.is_null() {
        LAST.set(format!(
            "{} · 未能启用拦截（{}）",
            game,
            std::io::Error::last_os_error()
        ));
        return Status::Failed;
    }
    ACTIVE.set(Some(Session {
        game,
        higher,
        pid,
        hook,
        rules: rules.clone(),
        filter: Filter::default(),
    }));
    Status::Active
}

#[derive(Default)]
struct Recorder {
    mods: u8,
    result: Option<(u8, u16)>,
}
impl Recorder {
    fn press(&mut self, key: u16, up: bool) {
        let bit = match key {
            VK_CONTROL | VK_LCONTROL | VK_RCONTROL => CTRL,
            VK_MENU | VK_LMENU | VK_RMENU => ALT,
            VK_SHIFT | VK_LSHIFT | VK_RSHIFT => SHIFT,
            _ => 0,
        };
        if up {
            self.mods &= !bit;
        } else if bit != 0 {
            self.mods |= bit;
        } else {
            self.result.get_or_insert((self.mods, key));
        }
    }
}

thread_local! {
    static RECORD:RefCell<Option<(HHOOK,HWND,Recorder)>>=const{RefCell::new(None)};
}

pub fn start_record(hwnd: HWND) -> Result<(), String> {
    stop_record();
    stop();
    if unsafe { GetForegroundWindow() } != hwnd {
        return Err("请先激活设置窗口。".into());
    }
    let hook = unsafe {
        SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(record_event),
            GetModuleHandleW(null()),
            0,
        )
    };
    if hook.is_null() {
        return Err("无法开始录制，请重试。".into());
    }
    RECORD.set(Some((hook, hwnd, Recorder::default())));
    Ok(())
}
pub fn stop_record() {
    if let Some((hook, _, _)) = RECORD.take() {
        unsafe {
            UnhookWindowsHookEx(hook);
        }
    }
}

pub fn record_result() -> Option<(u8, u16)> {
    RECORD.with_borrow(|state| {
        let (_, hwnd, record) = state.as_ref()?;
        if unsafe { GetForegroundWindow() } != *hwnd {
            Some((0, VK_ESCAPE))
        } else {
            record.result
        }
    })
}

unsafe extern "system" fn record_event(code: i32, msg: usize, data: isize) -> isize {
    if code == HC_ACTION as i32 {
        let event = unsafe { &*(data as *const KBDLLHOOKSTRUCT) };
        let hwnd = unsafe { GetForegroundWindow() };
        let handled = RECORD.with_borrow_mut(|state| {
            let Some((_, owner, r)) = state else {
                return false;
            };
            if hwnd != *owner {
                return false;
            }
            r.press(event.vkCode as u16, event.flags & LLKHF_UP != 0);
            true
        });
        if handled {
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, msg, data) }
}

fn held(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}

unsafe extern "system" fn key_event(code: i32, msg: usize, data: isize) -> isize {
    if code == HC_ACTION as i32 {
        // HC_ACTION 的 lParam 由系统提供，生命周期仅限此次回调。
        let event = unsafe { &*(data as *const KBDLLHOOKSTRUCT) };
        if filter_event(foreground(), event) {
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, msg, data) }
}

fn filter_event(pid: u32, event: &KBDLLHOOKSTRUCT) -> bool {
    ACTIVE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return false;
        };
        let Some(s) = state.as_mut() else {
            return false;
        };
        if s.pid != pid {
            return false;
        }
        let mods = (CTRL * held(VK_CONTROL) as u8)
            | (ALT * (event.flags & LLKHF_ALTDOWN != 0 || held(VK_MENU)) as u8)
            | (SHIFT * held(VK_SHIFT) as u8);
        s.filter.block(
            &s.rules,
            event.vkCode as u16,
            mods,
            event.flags & LLKHF_UP != 0,
        )
    })
}
#[test]
fn capture_tracks_modifiers_without_repeating() {
    let mut r = Recorder::default();
    r.press(VK_LSHIFT, false);
    r.press(VK_LSHIFT, true);
    r.press(VK_RCONTROL, false);
    r.press(VK_LMENU, false);
    r.press(VK_A, false);
    r.press(VK_B, false);
    assert_eq!(r.result, Some((CTRL | ALT, VK_A)));
}
#[test]
fn forwarded_win_and_alt_tab_are_filtered_in_target() {
    let rules = Rc::new(
        crate::rules::Settings {
            whitelist: true,
            ..Default::default()
        }
        .compile()
        .unwrap(),
    );
    ACTIVE.set(Some(Session {
        game: "fixture.exe".into(),
        higher: false,
        pid: 100,
        hook: null_mut(),
        rules,
        filter: Filter::default(),
    }));
    for (key, flags) in [
        (VK_LWIN, LLKHF_INJECTED),
        (VK_RWIN, 0),
        (VK_TAB, LLKHF_ALTDOWN),
    ] {
        let event = KBDLLHOOKSTRUCT {
            vkCode: key.into(),
            flags,
            ..Default::default()
        };
        assert!(!filter_event(101, &event));
        assert!(filter_event(100, &event), "key={key}");
        assert!(filter_event(100, &event), "repeat key={key}");
    }
    let session = ACTIVE.take().unwrap();
    assert_eq!(session.filter.intercepted, 3);
}
#[test]
fn current_process_matches_only_enabled_game() {
    let name = std::env::current_exe()
        .unwrap()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let rules = crate::rules::Settings {
        games: name.clone(),
        ..Default::default()
    }
    .compile()
    .unwrap();
    assert_eq!(target(std::process::id(), &rules), Some((name, false)));
    assert!(
        target(
            std::process::id(),
            &crate::rules::Settings::default().compile().unwrap()
        )
        .is_none()
    );
    assert!(target(0, &rules).is_none());
}
