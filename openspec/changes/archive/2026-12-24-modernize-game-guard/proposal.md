## Why

手写游戏进程名和组合键容易出错。用户需要能发现本机游戏、按键录制、精确放行与可选的程序退出方式。

## What Changes

用本地现代设置页替换文本表单，按游戏开关，用单列键帽管理名单。严格白名单与可清空的全局退出快捷键独立管理，兼容旧设置。

## Capabilities

### New Capabilities
无。

### Modified Capabilities
- `game-hotkey-guard` 增加发现、录制、严格白名单及可选退出。

## Impact

复用 NWG 托盘、Rust 规则及前台检测，设置窗口需要 Windows WebView2 运行时。
