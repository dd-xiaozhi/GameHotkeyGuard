## Why

游戏可能以管理员权限运行，用户每次右键启动防误触工具容易遗漏。双击时由 Windows 请求确认可以保留系统的授权选择，省去手动选择启动方式。

## What Changes

为发布程序声明需要管理员权限，保留托盘、快捷键、配置与系统 UAC 策略。

## Capabilities

### New Capabilities
无。

### Modified Capabilities
- `game-hotkey-guard` 增加启动时的管理员授权。

## Impact

更新 Windows 清单、构建和发布说明，不改游戏及系统策略。
