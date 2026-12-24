use super::*;

#[test]
fn only_exact_game_names() {
    let config = Settings {
        games: "Demo.EXE， 游戏.exe".into(),
        ..Default::default()
    };
    let rules = config.compile().unwrap();
    assert!(rules.targets("demo.exe") && rules.targets("游戏.exe"));
    assert!(!rules.targets("prefix-demo.exe") && !rules.targets("demo.exe.bak"));
    for name in ["demo", "*.exe", "a/b.exe"] {
        assert!(
            Settings {
                games: name.into(),
                ..Default::default()
            }
            .compile()
            .is_err()
        );
    }
}

#[test]
fn defaults_protect_desktop_shortcuts_but_keep_movement() {
    let rules = Settings::default().compile().unwrap();
    assert!(rules.targets("VALORANT-Win64-Shipping.exe"));
    assert!(!rules.targets("VALORANT.exe"));
    for (key, mods) in [
        (VK_LWIN, 0),
        (VK_RWIN, SHIFT),
        (VK_TAB, ALT | SHIFT),
        (VK_F4, ALT),
        (VK_SPACE, ALT),
        (VK_W, CTRL | ALT),
        (VK_A, CTRL | ALT),
    ] {
        assert!(rules.blocks(key, mods));
    }
    for (key, mods) in [
        (VK_W, CTRL),
        (VK_A, SHIFT),
        (VK_SPACE, 0),
        (VK_V, 0),
        (VK_TAB, 0),
        (VK_ESCAPE, CTRL | SHIFT),
        (VK_DELETE, CTRL | ALT),
    ] {
        assert!(!rules.blocks(key, mods));
    }
}

#[test]
fn whitelist_exact_and_windows_key_independent() {
    let rules = Settings {
        whitelist: true,
        block_win: false,
        allowed: " ctrl+w，Alt+Shift+f2 ".into(),
        ..Default::default()
    }
    .compile()
    .unwrap();
    for (key, mods) in [
        (VK_W, CTRL),
        (VK_F2, ALT | SHIFT),
        (VK_LSHIFT, CTRL),
        (VK_RMENU, CTRL),
        (VK_A, 0),
        (VK_ESCAPE, CTRL | SHIFT),
        (VK_DELETE, CTRL | ALT),
    ] {
        assert!(!rules.blocks(key, mods));
    }
    assert!(rules.blocks(VK_W, CTRL | SHIFT));
    assert!(rules.blocks(VK_A, SHIFT));
    assert!(rules.blocks(VK_LWIN, 0));
    assert!(rules.blocks(VK_F1, 0));
    assert!(rules.blocks(VK_TAB, ALT));
}

#[test]
fn invalid_shortcuts_and_reserved_chords_rejected() {
    for key in [
        "Alt+",
        "Ctrl+ctrl+W",
        "Alt+F25",
        "Alt+F0",
        "Shift+Shift+A",
        "W",
        "Ctrl+Shift+Esc",
        "Ctrl+Alt+Delete",
    ] {
        assert!(parse_list(key).is_err(), "{key}");
    }
}

#[test]
fn repeat_and_release_follow_original_press() {
    let rules = Settings::default().compile().unwrap();
    let mut f = Filter::default();
    assert!(f.block(&rules, VK_TAB, ALT, false));
    assert!(f.block(&rules, VK_TAB, 0, false));
    assert!(f.block(&rules, VK_TAB, 0, true));
    assert!(!f.block(&rules, VK_TAB, 0, false));
    assert!(!f.block(&rules, VK_A, 0, false));
    assert!(f.block(&rules, VK_A, CTRL | ALT, false));
    assert!(!f.block(&rules, VK_A, CTRL | ALT, true));
}

#[test]
fn only_configured_shortcut_pauses_both_modes() {
    for whitelist in [true, false] {
        let mut settings = Settings {
            whitelist,
            exit: "Alt+Tab".into(),
            ..Default::default()
        };
        let rules = settings.compile().unwrap();
        let mut f = Filter::default();
        assert!(!f.block(&rules, VK_TAB, 0, false));
        assert!(!f.block(&rules, VK_TAB, 0, true));
        assert!(!f.paused);
        assert!(f.block(&rules, VK_TAB, ALT, false));
        assert!(f.paused);
        assert!(!f.block(&rules, VK_TAB, ALT, false));
        assert!(!f.block(&rules, VK_LWIN, 0, false));
        assert!(f.paused);
        settings.exit.clear();
        let rules = settings.compile().unwrap();
        let mut fresh = Filter::default();
        assert!(fresh.block(&rules, VK_TAB, ALT, false));
        assert!(!fresh.paused);
    }
}

#[test]
fn no_implicit_f12_pause() {
    for whitelist in [true, false] {
        let mut settings = Settings {
            whitelist,
            ..Default::default()
        };
        let mut f = Filter::default();
        assert_eq!(
            f.block(&settings.compile().unwrap(), VK_F12, CTRL | ALT, false),
            whitelist
        );
        assert!(!f.paused);
        settings.exit = "Ctrl+Alt+F12".into();
        assert!(f.block(&settings.compile().unwrap(), VK_F12, CTRL | ALT, false));
        assert!(f.paused);
    }
}

#[test]
fn invalid_save_preserves_last_good_file() {
    let path = std::env::temp_dir().join(format!("ghg-test-{}.toml", std::process::id()));
    let mut cfg = Settings::default();
    cfg.save(&path).unwrap();
    cfg.whitelist = true;
    cfg.save(&path).unwrap();
    let invalid = Settings {
        games: "bad".into(),
        ..Default::default()
    };
    assert!(invalid.save(&path).is_err());
    assert_eq!(Settings::load(&path).unwrap(), cfg);
    fs::write(&path, "invalid").unwrap();
    assert!(Settings::load(&path).is_err());
    fs::remove_file(path).unwrap();
}
#[test]
fn old_settings_and_disabled_games() {
    let old: Settings = toml::from_str(
        "games='old.exe'\nblock_win=false\nwhitelist=false\nblocked='Alt+Tab'\nallowed=''",
    )
    .unwrap();
    assert!(old.compile().unwrap().exit.is_none());
    let none = Settings {
        games: String::new(),
        disabled: vec!["old.exe".into()],
        ..old
    };
    assert!(!none.compile().unwrap().targets("old.exe"));
}

#[test]
fn exit_requires_one_chord_with_ctrl_or_alt() {
    let mut settings = Settings {
        whitelist: true,
        exit: "Ctrl+Alt+Q".into(),
        ..Default::default()
    };
    assert_eq!(settings.compile().unwrap().exit, Some((CTRL | ALT, VK_Q)));
    settings.exit.clear();
    assert!(settings.compile().unwrap().blocks(VK_Q, CTRL | ALT));
    for s in ["Shift+W", "Ctrl+Shift+Esc", "Ctrl+W, Alt+Q"] {
        settings.exit = s.into();
        assert!(settings.compile().is_err());
    }
}

#[test]
fn recording_round_trips() {
    for (m, k) in [
        (SHIFT, VK_A),
        (CTRL | ALT, VK_TAB),
        (0, VK_F4),
        (CTRL, VK_NUMPAD0),
        (ALT, VK_OEM_3),
    ] {
        let text = chord(m, k).unwrap();
        assert!(parse_list(&text).unwrap().contains(&(m, k)));
    }
    assert!(chord(0, VK_W).is_err());
}
