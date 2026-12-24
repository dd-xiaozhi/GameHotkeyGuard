use serde::Serialize;
use std::{collections::BTreeMap, path::Path};
use walkdir::WalkDir;
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};

#[derive(Serialize, Debug)]
pub struct Game {
    name: String,
    exe: String,
    source: String,
}

pub fn discover() -> Vec<Game> {
    let mut games = BTreeMap::new();
    let drives = unsafe { GetLogicalDrives() };
    for letter in b'C'..=b'Z' {
        if drives & (1 << (letter - b'A')) == 0 {
            continue;
        }
        let root = format!("{}:\\", letter as char);
        let wide: Vec<_> = root.encode_utf16().chain([0]).collect();
        // 只查本地固定磁盘上的常用库。
        if unsafe { GetDriveTypeW(wide.as_ptr()) } != 3 {
            continue;
        }
        for (folder, source) in [
            (r"tencent\WeGameApps\rail_apps", "WeGame"),
            (r"WeGameApps\rail_apps", "WeGame"),
            (r"Steam\steamapps\common", "Steam"),
            (r"SteamLibrary\steamapps\common", "Steam"),
            (r"Program Files (x86)\Steam\steamapps\common", "Steam"),
            ("Epic Games", "Epic"),
            (r"Program Files\Epic Games", "Epic"),
            ("Riot Games", "Riot"),
            ("XboxGames", "Xbox"),
            ("Games", "本地游戏"),
        ] {
            scan(&Path::new(&root).join(folder), source, &mut games);
        }
    }
    games.into_values().collect()
}

fn scan(root: &Path, source: &str, games: &mut BTreeMap<String, Game>) {
    let Ok(folders) = root.read_dir() else { return };
    for folder in folders
        .flatten()
        .filter(|f| f.file_type().is_ok_and(|t| t.is_dir()))
    {
        let raw = folder.file_name();
        let name = raw.to_string_lossy();
        let name = if source == "WeGame" {
            name.split('(').next().unwrap_or(&name)
        } else {
            &name
        };
        let candidates = WalkDir::new(folder.path())
            .max_depth(6)
            .into_iter()
            .filter_entry(|entry| {
                !matches!(
                    entry
                        .file_name()
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .as_str(),
                    "engine"
                        | "aclos"
                        | "redist"
                        | "content"
                        | "data"
                        | "assets"
                        | "node_modules"
                        | "installer"
                        | "support"
                        | "easyanticheat"
                        | "tools"
                        | "prerequisites"
                )
            });
        let best = candidates
            .flatten()
            .filter_map(|f| {
                if !f.file_type().is_file() {
                    return None;
                }
                let exe = f.file_name().to_str()?;
                let lower = exe.to_ascii_lowercase();
                let stem = lower.strip_suffix(".exe")?;
                if [
                    "launcher",
                    "unins",
                    "helper",
                    "crash",
                    "setup",
                    "report",
                    "service",
                    "anticheat",
                    "卸载",
                    "install",
                    "update",
                    "wallpaper",
                    "editor",
                ]
                .iter()
                .any(|x| stem.contains(x))
                {
                    return None;
                }
                let rank = if stem.ends_with("-shipping") {
                    4
                } else if matches!(
                    stem,
                    "cs2"
                        | "gta5"
                        | "eldenring"
                        | "tslgame"
                        | "overwatch"
                        | "dota2"
                        | "r5apex"
                        | "league of legends"
                ) {
                    3
                } else if stem.eq_ignore_ascii_case(name) {
                    2
                } else if f.depth() == 1 && f.metadata().ok()?.len() > 1_000_000 {
                    1
                } else {
                    return None;
                };
                Some((rank, exe.to_owned()))
            })
            .max();
        if let Some((_, exe)) = best {
            let title = match exe.to_ascii_lowercase().as_str() {
                "valorant-win64-shipping.exe" => "无畏契约",
                "cs2.exe" => "Counter-Strike 2",
                "b1-win64-shipping.exe" => "黑神话：悟空",
                _ => name,
            };
            games.insert(
                exe.to_lowercase(),
                Game {
                    name: title.into(),
                    exe,
                    source: source.into(),
                },
            );
        }
    }
}

#[test]
fn prefers_game_over_launcher() {
    let root = std::env::temp_dir().join(format!("ghg-scan-{}", std::process::id()));
    let dir = root.join("游戏(123)").join("live");
    std::fs::create_dir_all(&dir).unwrap();
    for name in [
        "launcher.exe",
        "Game-Win64-Shipping.exe",
        "CrashReportClient.exe",
    ] {
        std::fs::write(dir.join(name), []).unwrap();
    }
    let mut found = BTreeMap::new();
    scan(&root, "WeGame", &mut found);
    assert_eq!(found.len(), 1);
    assert_eq!(found["game-win64-shipping.exe"].name, "游戏");
    std::fs::remove_dir_all(root).unwrap();
}
