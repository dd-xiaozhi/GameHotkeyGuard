## ADDED Requirements

### Requirement: 自动发现和开关
应用 SHALL 在本地查找常见游戏库中的游戏候选，并提供刷新、逐项开关和手动选取可执行文件的入口。

#### Scenario: 开关持久化
- **WHEN** 用户关闭最后一个游戏并保存
- **THEN** 不拦截任何游戏，重启后仍可单独开启，新增候选不自行启用

### Requirement: 可视化录制
应用 SHALL 在现代中文界面用单列标签展示快捷键，支持按键录制和悬浮删除。

#### Scenario: 录制和删除
- **WHEN** 用户点击添加并按下组合键
- **THEN** 生成唯一标签，悬浮或聚焦可删除，取消或失焦不添加

### Requirement: 可选退出键
应用 SHALL 仅在用户明确配置后，才启用用于退出本程序的全局快捷键。

#### Scenario: 配置与清除
- **WHEN** 成功设置退出组合并保存
- **THEN** 在游戏及托盘均可退出，清除并保存后不再响应，注册冲突不覆盖旧配置

## MODIFIED Requirements

### Requirement: 快捷键策略
应用 SHALL 支持黑名单与仅使用白名单两种互斥策略，黑名单保留独立 Win 键选项。

#### Scenario: 黑名单
- **WHEN** 目标游戏中按下被列出的 Alt+Tab
- **THEN** 屏蔽该组合及重复事件，放行普通移动和未列出的组合

#### Scenario: 仅使用白名单
- **WHEN** 启用严格白名单并只允许 Ctrl+W
- **THEN** 除系统安全组合、紧急暂停和已配置退出外，仅放行 Ctrl+W 和普通按键，阻止 Win、未列出的 Ctrl、Alt、Shift 组合和功能键
