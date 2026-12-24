use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

#[cfg(test)]
mod tests;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub games: String,
    #[serde(default)]
    pub disabled: Vec<String>,
    #[serde(default)]
    pub exit: String,
    pub block_win: bool,
    pub whitelist: bool,
    pub blocked: String,
    pub allowed: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            games: "VALORANT-Win64-Shipping.exe".into(),
            disabled: vec![],
            exit: String::new(),
            block_win: true,
            whitelist: false,
            blocked: "Alt+Tab, Alt+Esc, Alt+F4, Alt+Space, Ctrl+Esc, Ctrl+Alt+A, Ctrl+Alt+W".into(),
            allowed: "Ctrl+W, Ctrl+A, Ctrl+S, Ctrl+D, Ctrl+Space, Shift+W, Shift+A, Shift+S, Shift+D, Shift+Space".into(),
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self, String> {
        match fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<Rules, String> {
        let rules = self.compile()?;
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        let temp = path.with_extension("tmp");
        fs::write(&temp, text)
            .and_then(|_| fs::rename(&temp, path))
            .map_err(|e| e.to_string())?;
        Ok(rules)
    }

    pub fn compile(&self) -> Result<Rules, String> {
        let games: Vec<_> = items(&self.games).map(str::to_lowercase).collect();
        if games.iter().chain(&self.disabled).any(|g| {
            !g.to_ascii_lowercase().ends_with(".exe")
                || g.len() <= 4
                || g.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|', '\0'])
        }) {
            return Err("游戏文件名无效，请重新选择 .exe 程序。".into());
        }
        let blocked = parse_list(&self.blocked)?;
        let allowed = parse_list(&self.allowed)?;
        let exit = if self.exit.is_empty() {
            None
        } else {
            let set = parse_list(&self.exit)?;
            let Some(&(m, k)) = set.iter().next() else {
                return Err("退出保护快捷键不能为空组合".into());
            };
            if items(&self.exit).count() != 1 || m & (CTRL | ALT) == 0 {
                return Err("退出保护快捷键需包含 Ctrl 或 Alt 加一个主键。".into());
            }
            Some((m, k))
        };
        Ok(Rules {
            exit,
            games,
            block_win: self.block_win,
            whitelist: self.whitelist,
            shortcuts: if self.whitelist { allowed } else { blocked },
        })
    }
}

fn items(text: &str) -> impl Iterator<Item = &str> {
    text.split([',', '，'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub const CTRL: u8 = 1;
pub const ALT: u8 = 2;
pub const SHIFT: u8 = 4;

const NAMES: &[(u16, &str)] = &[
    (VK_SPACE, "Space"),
    (VK_TAB, "Tab"),
    (VK_ESCAPE, "Esc"),
    (VK_RETURN, "Enter"),
    (VK_DELETE, "Delete"),
    (VK_BACK, "Backspace"),
    (VK_INSERT, "Insert"),
    (VK_HOME, "Home"),
    (VK_END, "End"),
    (VK_SNAPSHOT, "PrintScreen"),
    (VK_UP, "Up"),
    (VK_DOWN, "Down"),
    (VK_LEFT, "Left"),
    (VK_RIGHT, "Right"),
    (VK_PRIOR, "PageUp"),
    (VK_NEXT, "PageDown"),
    (VK_OEM_3, "Backtick"),
    (VK_OEM_COMMA, "Comma"),
    (VK_OEM_PERIOD, "Period"),
    (VK_OEM_2, "Slash"),
    (VK_OEM_MINUS, "Minus"),
    (VK_OEM_PLUS, "Plus"),
    (VK_OEM_1, "Semicolon"),
    (VK_OEM_7, "Quote"),
    (VK_OEM_4, "BracketLeft"),
    (VK_OEM_6, "BracketRight"),
    (VK_OEM_5, "Backslash"),
    (VK_CAPITAL, "CapsLock"),
    (VK_SCROLL, "ScrollLock"),
    (VK_PAUSE, "Pause"),
    (VK_ADD, "NumAdd"),
    (VK_DIVIDE, "NumDivide"),
    (VK_SUBTRACT, "NumSubtract"),
    (VK_MULTIPLY, "NumMultiply"),
    (VK_DECIMAL, "NumDecimal"),
];
const MODS: [(u8, &str); 3] = [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift")];

fn key_name(key: u16) -> Option<String> {
    match key {
        VK_A..=VK_Z | VK_0..=VK_9 => Some((key as u8 as char).to_string()),
        VK_F1..=VK_F24 => Some(format!("F{}", key - VK_F1 + 1)),
        VK_NUMPAD0..=VK_NUMPAD9 => Some(format!("Num{}", key - VK_NUMPAD0)),
        _ => NAMES
            .iter()
            .find(|(k, _)| key == *k)
            .map(|(_, s)| s.to_string()),
    }
}

pub fn chord(mods: u8, key: u16) -> Result<String, String> {
    let mut parts: Vec<_> = MODS
        .iter()
        .filter(|(bit, _)| mods & bit != 0)
        .map(|(_, s)| *s)
        .collect();
    let name = key_name(key).ok_or("暂不支持此按键，Win 键请使用独立开关。")?;
    parts.push(&name);
    let text = parts.join("+");
    parse_list(&text)?;
    Ok(text)
}

fn parse_list(text: &str) -> Result<HashSet<(u8, u16)>, String> {
    items(text)
        .map(|s| {
            let invalid = || format!("「{s}」需要修饰键加主键，或单独的 F1–F24、PrintScreen。");
            let mut parts = s.split('+').map(str::trim);
            let name = parts.next_back().unwrap();
            let key = (1..=254)
                .find(|&k| key_name(k).is_some_and(|n| n.eq_ignore_ascii_case(name)))
                .ok_or_else(invalid)?;
            let mut mods = 0;
            for part in parts {
                let &(bit, _) = MODS
                    .iter()
                    .find(|(_, label)| label.eq_ignore_ascii_case(part))
                    .ok_or_else(invalid)?;
                if mods & bit != 0 {
                    return Err(invalid());
                }
                mods |= bit;
            }
            if mods == 0 && !matches!(key, VK_F1..=VK_F24 | VK_SNAPSHOT) {
                return Err(invalid());
            }
            if (mods == CTRL | ALT && key == VK_DELETE)
                || (mods == CTRL | SHIFT && key == VK_ESCAPE)
            {
                return Err(format!("「{s}」是保留快捷键。"));
            }
            Ok((mods, key))
        })
        .collect()
}

pub struct Rules {
    pub exit: Option<(u8, u16)>,
    games: Vec<String>,
    block_win: bool,
    whitelist: bool,
    shortcuts: HashSet<(u8, u16)>,
}

impl Rules {
    pub fn targets(&self, name: &str) -> bool {
        self.games.contains(&name.to_lowercase())
    }

    fn blocks(&self, key: u16, mods: u8) -> bool {
        match key {
            VK_LWIN | VK_RWIN => return self.whitelist || self.block_win,
            VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU | VK_RMENU | VK_SHIFT
            | VK_LSHIFT | VK_RSHIFT => return false,
            VK_ESCAPE if mods == CTRL | SHIFT => return false,
            VK_DELETE if mods == CTRL | ALT => return false,
            _ if mods == 0 && !matches!(key, VK_F1..=VK_F24 | VK_SNAPSHOT) => return false,
            _ => {}
        }
        if self.whitelist {
            !self.shortcuts.contains(&(mods, key))
        } else {
            self.shortcuts
                .iter()
                .any(|&(m, k)| key == k && mods & m == m)
        }
    }
}

#[derive(Default)]
pub struct Filter {
    pub paused: bool,
    pub intercepted: u64,
    pressed: HashMap<u16, bool>,
}

impl Filter {
    pub fn block(&mut self, rules: &Rules, key: u16, mods: u8, up: bool) -> bool {
        if self.paused {
            return false;
        }
        if up {
            return self.pressed.remove(&key).unwrap_or(false);
        }
        if rules.exit == Some((mods, key)) {
            self.paused = true;
            return true;
        }
        // 先按住移动键再按修饰键时，不能吞掉移动键的松开事件。
        let blocked = rules.blocks(key, mods);
        let first = self.pressed.entry(key).or_insert_with(|| {
            if blocked {
                self.intercepted += 1;
            }
            blocked
        });
        *first || blocked
    }
}
