## ADDED Requirements

### Requirement: 启动时请求管理员权限
发布的 Windows 程序 SHALL 声明 requireAdministrator，由 Windows 依据 UAC 策略处理授权，不修改系统设置。

#### Scenario: 双击启动
- **WHEN** 用户从普通权限的资源管理器启动且系统策略要求确认
- **THEN** Windows 显示管理员授权提示，批准后启动程序

#### Scenario: 拒绝授权
- **WHEN** 用户取消管理员授权
- **THEN** 本次启动终止，不启动普通权限副本，也不写入配置
