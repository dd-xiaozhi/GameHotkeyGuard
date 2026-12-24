## Context

程序已有内嵌 Windows 清单，由 winresource 编译。

## Goals / Non-Goals

双击 EXE 后由系统处理授权，不设置开机启动、不保存凭据、不绕过 UAC。

## Decisions

使用 requireAdministrator 并保持 uiAccess 为 false。保留 DPI 与通用控件声明，验证最终 EXE 和归档包。测试工具不应要求管理员权限。

## Risks / Trade-offs

取消授权则程序不会启动。已提升的启动环境或系统策略可能影响是否显示对话框。
