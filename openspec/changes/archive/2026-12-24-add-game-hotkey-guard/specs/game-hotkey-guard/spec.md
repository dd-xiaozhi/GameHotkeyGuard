## ADDED Requirements

### Requirement: 前台范围和恢复
应用 SHALL 仅在配置中的游戏位于前台且未暂停时过滤键盘，不依赖键盘型号。

#### Scenario: 游戏启动和离开
- **WHEN** 前台进程名称从其他应用变为 VALORANT-Win64-Shipping.exe
- **THEN** 自动启用规则，切出、进程退出或识别失败立即放行

#### Scenario: 多游戏
- **WHEN** 用户配置多个 exe 名称
- **THEN** 按文件名忽略大小写精确匹配，不匹配启动器或子串

### Requirement: 快捷键策略
应用 SHALL 支持自定义黑名单、白名单和独立的 Win 键选项。

#### Scenario: 黑名单
- **WHEN** 目标游戏中按下被列出的 Alt+Tab
- **THEN** 屏蔽该组合及重复事件，放行普通移动和未列出的组合

#### Scenario: 白名单
- **WHEN** 启用白名单并允许 Ctrl+W
- **THEN** 放行 Ctrl+W、普通键和仅 Shift 修饰的键，阻止未列出的 Ctrl 或 Alt 组合

### Requirement: 解除与配置
应用 SHALL 通过中文设置和托盘控制启停、保存并安全恢复。

#### Scenario: 紧急暂停
- **WHEN** 用户按 Ctrl+Alt+F12 或在托盘选择暂停
- **THEN** 立即停止拦截，切回游戏也保持暂停，直至用户恢复或重启

#### Scenario: 保存和关闭
- **WHEN** 用户保存配置并关闭设置窗口
- **THEN** 有效配置生效并在重启后保留，错误输入不会替换原配置，托盘可完全退出程序
