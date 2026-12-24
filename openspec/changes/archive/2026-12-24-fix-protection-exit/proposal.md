## Why

用户需要快捷键解除当前保护并保留托盘程序。现有实现误关程序，且游戏开关无法证明拦截已经生效。用户在国服实测发现 Win 或 Alt+Tab 仍可切屏。

## What Changes

改为仅在游戏保护中匹配自定义暂停组合，清除固定暂停键。修正转发输入放行、Alt 状态判断与保护状态反馈。

## Capabilities

### New Capabilities
无。

### Modified Capabilities
- `game-hotkey-guard` 保护退出、实际拦截反馈与游戏输入判定。

## Impact

保留原配置字段，停止全局占用退出键。不修改游戏，不提升权限。
