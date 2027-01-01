# WindTerm 开放 issue 核查（922–1228）

数据来自 [GitHub REST Issues API](https://api.github.com/repos/kingToolbox/WindTerm/issues?state=open&sort=created&direction=asc&per_page=100)，按 `state=open`、创建时间升序、每页 100 条分页获取目标区间所在的第 5–8 页，再筛选原编号 922–1228，得到 231 条开放 issue。已关闭条目、Pull Request 和没有 issue 记录的编号不列入本批。

共 231 条，`存在` 106 条、`不存在` 41 条、`不适用` 84 条。判定口径：`存在` 表示 WindTermRust 有对应能力缺口，或现有终端/工作台实现与该问题同类。`不存在` 表示已有实现和测试覆盖对应行为，未见同一缺陷。`不适用` 表示问题针对上游 Qt/平台集成、外部程序或凭据管理，WindTermRust 没有同一模块。依据只引用仓库路径，不复制 issue 正文。

| 原 issue | 中文标题 | 结论 | 依据 |
|---:|---|---|---|
| [922](https://github.com/kingToolbox/WindTerm/issues/922) | 重新导入 Shell 会话时崩溃 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [923](https://github.com/kingToolbox/WindTerm/issues/923) | 集中管理用户凭据 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [924](https://github.com/kingToolbox/WindTerm/issues/924) | 粘贴选中文本但不重新复制 | 存在 | 工作台有粘贴对话框和右/中键粘贴配置，但没有“从选区直接粘贴且不更新剪贴板”的独立动作，见 `apps/windterm/src/desktop.rs`。 |
| [925](https://github.com/kingToolbox/WindTerm/issues/925) | 意外出现未知编码字符 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [926](https://github.com/kingToolbox/WindTerm/issues/926) | 更新简体中文翻译 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [927](https://github.com/kingToolbox/WindTerm/issues/927) | SSH 跳板机 SOCKS5 协议错误 | 存在 | SSH 仅把 Jump/ProxyCommand 交给 OpenSSH，SSH 端点没有 SOCKS5 路由字段，见 `crates/protocol/src/ssh.rs`。 |
| [928](https://github.com/kingToolbox/WindTerm/issues/928) | 一台电脑无法打开 WSL | 存在 | Shell 只接受显式程序和参数，没有 WSL 发行版发现/导入层，见 `crates/protocol/src/endpoint.rs`。 |
| [929](https://github.com/kingToolbox/WindTerm/issues/929) | Wayland 支持 | 不存在 | `apps/windterm/Cargo.toml` 的 native 特性启用了 eframe 的 Wayland 后端，问题中 Qt 插件缺失不对应 Rust 窗口入口。 |
| [931](https://github.com/kingToolbox/WindTerm/issues/931) | Lazydocker 显示问题 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [932](https://github.com/kingToolbox/WindTerm/issues/932) | 如何关闭代码自动提示 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [933](https://github.com/kingToolbox/WindTerm/issues/933) | 文件管理器无法显示远端路径 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [934](https://github.com/kingToolbox/WindTerm/issues/934) | 标签地址栏直接连接带端口的地址 | 不适用 | 工作台没有上游标签地址栏的临时 URI 连接入口，但 `crates/workbench/src/quick_connect.rs` 提供的解析器可作为独立快速连接库使用。 |
| [935](https://github.com/kingToolbox/WindTerm/issues/935) | 拔出串口设备后崩溃 | 存在 | 串口读线程把设备错误转换为会话事件，但没有针对设备拔出的 UI 恢复流程，见 `crates/protocol/src/lib.rs`。 |
| [936](https://github.com/kingToolbox/WindTerm/issues/936) | 复用上次会话目录 | 存在 | 会话启动没有持久的上次工作目录字段，见 `crates/session/src/lib.rs` 和 `crates/config/src/lib.rs`。 |
| [937](https://github.com/kingToolbox/WindTerm/issues/937) | 文件管理器目录与会话目录同步 | 存在 | 资源管理器为每个标签独立维护本地/远端目录，不监听终端 cd，见 `crates/workbench/src/explorer.rs`。 |
| [938](https://github.com/kingToolbox/WindTerm/issues/938) | 上传文件时输入命令卡顿 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [940](https://github.com/kingToolbox/WindTerm/issues/940) | 下载文件时无法输入命令 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [941](https://github.com/kingToolbox/WindTerm/issues/941) | zsh 不记录历史命令 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [942](https://github.com/kingToolbox/WindTerm/issues/942) | 新会话窗口过大 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [943](https://github.com/kingToolbox/WindTerm/issues/943) | SSH 登录反复要求认证 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [944](https://github.com/kingToolbox/WindTerm/issues/944) | SFTP 速度过慢 | 不适用 | 原 issue 没有可复现的文件大小、链路和对照吞吐。Rust 传输由外部 SFTP/SCP worker 执行，无法仅凭标题判定同一速率缺陷。 |
| [945](https://github.com/kingToolbox/WindTerm/issues/945) | 增加 Authenticator 二次认证 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [946](https://github.com/kingToolbox/WindTerm/issues/946) | Vim 分屏后错位 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [947](https://github.com/kingToolbox/WindTerm/issues/947) | M1 Linux 终端输入后黑屏 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [948](https://github.com/kingToolbox/WindTerm/issues/948) | 上传时找不到本地 target 目录 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [949](https://github.com/kingToolbox/WindTerm/issues/949) | 历史发送长度被截断 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [950](https://github.com/kingToolbox/WindTerm/issues/950) | 关闭认证的方法 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [953](https://github.com/kingToolbox/WindTerm/issues/953) | 快捷命令增加快捷键 | 存在 | 快捷栏只把 F1–F12 绑定到配置动作，未提供每条快捷命令的 Ctrl/功能键映射，见 `crates/config/src/workbench.rs`。 |
| [954](https://github.com/kingToolbox/WindTerm/issues/954) | 手机验证后自动登录失败 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [955](https://github.com/kingToolbox/WindTerm/issues/955) | 无法连接 Cisco 交换机 | 不适用 | 问题依赖 Cisco 厂商 SSH 交互，WindTermRust 通过系统 OpenSSH，不含厂商专用终端协议，无法从仓库静态确认该设备故障。 |
| [956](https://github.com/kingToolbox/WindTerm/issues/956) | 执行 cd 或 ls 后跳到其他页面 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [958](https://github.com/kingToolbox/WindTerm/issues/958) | 界面问题 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [959](https://github.com/kingToolbox/WindTerm/issues/959) | 关闭自动补全或快捷命令 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [960](https://github.com/kingToolbox/WindTerm/issues/960) | 增加 awk、grep、sed、cut 命令 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [961](https://github.com/kingToolbox/WindTerm/issues/961) | Ubuntu 安装方法 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [962](https://github.com/kingToolbox/WindTerm/issues/962) | 支持 gvim 等图形工具 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [963](https://github.com/kingToolbox/WindTerm/issues/963) | 进程监控 | 存在 | 仓库没有远端进程/资源采集模块，`docs/features.md` 也未列入此能力。 |
| [964](https://github.com/kingToolbox/WindTerm/issues/964) | 会话保存目录不支持多层文件夹 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [966](https://github.com/kingToolbox/WindTerm/issues/966) | 标签加锁并允许只读 | 存在 | 只有全工作台 `Lock` 状态，没有标签级只读锁，见 `apps/windterm/src/desktop.rs`。 |
| [967](https://github.com/kingToolbox/WindTerm/issues/967) | 上传占用带宽且速度慢 | 不适用 | 原 issue 只有主观速度和带宽描述，没有文件规模、链路或可重复对照数据。传输由外部 OpenSSH worker 执行，不能据此判定 Rust 版同一缺陷。 |
| [968](https://github.com/kingToolbox/WindTerm/issues/968) | 增加代理连接功能 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [969](https://github.com/kingToolbox/WindTerm/issues/969) | 由跳板机解析目标主机名 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [970](https://github.com/kingToolbox/WindTerm/issues/970) | 会话列表很大时变慢 | 存在 | 配置限制为最多 256 个会话，且面板逐项线性筛选，见 `crates/config/src/lib.rs`、`apps/windterm/src/desktop/menu.rs`。 |
| [972](https://github.com/kingToolbox/WindTerm/issues/972) | macOS 鼠标滚轮方向相反 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [973](https://github.com/kingToolbox/WindTerm/issues/973) | 连接 Huawei 交换机 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [974](https://github.com/kingToolbox/WindTerm/issues/974) | 某台服务器 SSH 无法连接 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [975](https://github.com/kingToolbox/WindTerm/issues/975) | 服务器资源仪表盘 | 存在 | 没有服务器 CPU、内存、磁盘采集或仪表盘视图。 |
| [976](https://github.com/kingToolbox/WindTerm/issues/976) | 商业版、字体大小和快捷键建议 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [977](https://github.com/kingToolbox/WindTerm/issues/977) | 多文件上传后文件异常 | 不适用 | 没有可复现的文件样本、传输结果或服务端响应。Rust 递归传输逐文件核对大小并使用临时文件发布，需真实服务端复现后才能判定。 |
| [978](https://github.com/kingToolbox/WindTerm/issues/978) | 通过 Gist 保存会话 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [980](https://github.com/kingToolbox/WindTerm/issues/980) | 支持 FTP 协议 | 存在 | 协议枚举包含 Shell/SSH/SFTP/Telnet/TCP/Serial，没有 FTP，见 `crates/protocol/src/endpoint.rs`。 |
| [981](https://github.com/kingToolbox/WindTerm/issues/981) | PTY 写入返回资源暂时不可用 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [982](https://github.com/kingToolbox/WindTerm/issues/982) | 旧版 OpenSSH 代理认证失败 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [983](https://github.com/kingToolbox/WindTerm/issues/983) | 连接一段时间后断开 | 存在 | 会话支持手动 `Reconnect`，没有 SSH 保活策略或断线自动重连配置，见 `apps/windterm/src/desktop.rs`。 |
| [984](https://github.com/kingToolbox/WindTerm/issues/984) | 默认编辑器路径含空格无效 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [986](https://github.com/kingToolbox/WindTerm/issues/986) | 空认证信息导致崩溃 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [987](https://github.com/kingToolbox/WindTerm/issues/987) | SSH 运行一会后乱码 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [988](https://github.com/kingToolbox/WindTerm/issues/988) | M1 macOS zsh 乱码 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [989](https://github.com/kingToolbox/WindTerm/issues/989) | 会话树放到左侧 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [990](https://github.com/kingToolbox/WindTerm/issues/990) | 重新显示时间戳和行号 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [991](https://github.com/kingToolbox/WindTerm/issues/991) | 合并重复历史命令 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [992](https://github.com/kingToolbox/WindTerm/issues/992) | 日志保存路径不生效 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [993](https://github.com/kingToolbox/WindTerm/issues/993) | Apple Silicon 版本计划 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [994](https://github.com/kingToolbox/WindTerm/issues/994) | TERM=linux 时 Vim 乱码 | 存在 | 终端类型只对 VT/xterm 做设备应答，`linux` 名称沿用通用解析器，未有 Linux 专属兼容实现，见 `crates/terminal/src/model.rs`。 |
| [995](https://github.com/kingToolbox/WindTerm/issues/995) | Ctrl+Tab 切换标签 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [997](https://github.com/kingToolbox/WindTerm/issues/997) | 支持 Apple Silicon | 存在 | 这是原生 Apple Silicon 发行包诉求。仓库有可移植源码但没有对应成品或发布流程，属于交付缺口。 |
| [998](https://github.com/kingToolbox/WindTerm/issues/998) | cat 二进制文件后终端乱码 | 存在 | 解析器对控制序列只实现有限 VT 子集，二进制输入的恢复行为没有专门隔离，见 `crates/terminal/src/parser.rs`。 |
| [1000](https://github.com/kingToolbox/WindTerm/issues/1000) | 隐藏到系统托盘 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1001](https://github.com/kingToolbox/WindTerm/issues/1001) | macOS 文件总是用 Xcode 打开 | 存在 | 资源管理器没有外部默认编辑器配置或打开文件动作，见 `apps/windterm/src/desktop/explorer.rs`。 |
| [1002](https://github.com/kingToolbox/WindTerm/issues/1002) | 合并标题栏和菜单栏 | 存在 | Rust native 窗口由 eframe 绘制，没有上游 Qt 标题栏/菜单栏合并设置。 |
| [1003](https://github.com/kingToolbox/WindTerm/issues/1003) | 下载大文件时关闭 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1005](https://github.com/kingToolbox/WindTerm/issues/1005) | 按会话设置 X11 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1006](https://github.com/kingToolbox/WindTerm/issues/1006) | 全部清除操作很慢 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1007](https://github.com/kingToolbox/WindTerm/issues/1007) | p10k 提示符出现未知字符 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1008](https://github.com/kingToolbox/WindTerm/issues/1008) | tmux 中缺少命令折叠和历史 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1009](https://github.com/kingToolbox/WindTerm/issues/1009) | 非 root 账号无法登录 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1011](https://github.com/kingToolbox/WindTerm/issues/1011) | 标签全屏 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1013](https://github.com/kingToolbox/WindTerm/issues/1013) | 按 IP 搜索会话 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1014](https://github.com/kingToolbox/WindTerm/issues/1014) | screen 命令兼容性问题 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1015](https://github.com/kingToolbox/WindTerm/issues/1015) | 开启自动补全导致 macOS 桌面切换 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1016](https://github.com/kingToolbox/WindTerm/issues/1016) | 串口连接偶发乱码 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1017](https://github.com/kingToolbox/WindTerm/issues/1017) | Ctrl+L 无法清屏 | 存在 | 工作台把 Ctrl+L 绑定为锁屏快捷键，无法原样发送给 Shell，见 `apps/windterm/src/desktop.rs`。 |
| [1018](https://github.com/kingToolbox/WindTerm/issues/1018) | 隐藏 ESC]1337 集成序列 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1019](https://github.com/kingToolbox/WindTerm/issues/1019) | 会话导入导出备份 | 存在 | 有 TOML 导入/导出 API，但没有面向用户的会话批量导入导出界面，见 `crates/config/src/lib.rs`。 |
| [1021](https://github.com/kingToolbox/WindTerm/issues/1021) | 4K 缩放下自动补全字体模糊 | 不适用 | 这是 4K/200% 缩放下的特定桌面字体栅格化报告，仓库没有对应显示器和字体环境，不能由静态代码确认。 |
| [1022](https://github.com/kingToolbox/WindTerm/issues/1022) | 会话排序 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1023](https://github.com/kingToolbox/WindTerm/issues/1023) | 文件覆盖时显示差异 | 存在 | 资源管理器有 Fail/Skip/Keep both 冲突策略，没有差异比较对话框，见 `crates/workbench/src/explorer.rs`。 |
| [1025](https://github.com/kingToolbox/WindTerm/issues/1025) | 串口传输进度条错误 | 存在 | Modem 传输在 `crates/workbench/src/transfer/modem.rs` 及 `crates/workbench/tests/modem.rs` 记录已传字节并验证协议进度，未见 lrzsz 进度条的同一实现。 |
| [1026](https://github.com/kingToolbox/WindTerm/issues/1026) | 文件管理器看不到全部本地分区 | 存在 | 本地浏览器根目录固定为启动工作目录，不枚举 Windows 多盘根，见 `apps/windterm/src/desktop/explorer.rs`。 |
| [1027](https://github.com/kingToolbox/WindTerm/issues/1027) | 快捷指令和日志无法稳定备份 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1028](https://github.com/kingToolbox/WindTerm/issues/1028) | 快捷键、选中复制和 macOS 菜单建议 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1029](https://github.com/kingToolbox/WindTerm/issues/1029) | 命令行输出未对齐 | 不适用 | 原 issue 没有输出样本或列宽参数。终端已用 `unicode-width` 处理宽字符，但不能据此确认其特定命令的对齐结果。 |
| [1032](https://github.com/kingToolbox/WindTerm/issues/1032) | 复制会话不复制认证信息 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1033](https://github.com/kingToolbox/WindTerm/issues/1033) | 远程转发无法监听非本地地址 | 存在 | SSH 转发规则强制监听 127.0.0.1，见 `crates/protocol/src/ssh.rs`。 |
| [1034](https://github.com/kingToolbox/WindTerm/issues/1034) | 关闭提示音 | 存在 | 终端没有可配置 bell 静音设置，见 `crates/terminal/src/parser.rs`。 |
| [1035](https://github.com/kingToolbox/WindTerm/issues/1035) | macOS 全屏输入命令弹出黑框 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1037](https://github.com/kingToolbox/WindTerm/issues/1037) | zsh 自动补全 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1038](https://github.com/kingToolbox/WindTerm/issues/1038) | 忘记主密码 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1039](https://github.com/kingToolbox/WindTerm/issues/1039) | 交换机终端类型 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1040](https://github.com/kingToolbox/WindTerm/issues/1040) | iTerm2 配置导致字符显示异常 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1041](https://github.com/kingToolbox/WindTerm/issues/1041) | 只连接 SFTP 而不连接 SSH | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1042](https://github.com/kingToolbox/WindTerm/issues/1042) | 打开终端显示无关内容 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1043](https://github.com/kingToolbox/WindTerm/issues/1043) | 申请屏幕录制权限 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1044](https://github.com/kingToolbox/WindTerm/issues/1044) | 上传文件时输入命令卡顿 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1045](https://github.com/kingToolbox/WindTerm/issues/1045) | 使用脚本自动登录 | 存在 | 没有脚本匹配提示并自动发送的 Telnet/SSH 登录器。 |
| [1046](https://github.com/kingToolbox/WindTerm/issues/1046) | 输入认证信息时报 Unknown error | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1047](https://github.com/kingToolbox/WindTerm/issues/1047) | 目录联动和自定义关键词颜色 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1048](https://github.com/kingToolbox/WindTerm/issues/1048) | tmux 分屏无法查看独立历史 | 存在 | tmux 只作为会话类型标记，Rust 端没有 tmux 窗格历史模型，见 `crates/config/src/lib.rs`。 |
| [1049](https://github.com/kingToolbox/WindTerm/issues/1049) | 串口日志混入工具日志 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1050](https://github.com/kingToolbox/WindTerm/issues/1050) | Windows CMD 查看文件乱码 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1051](https://github.com/kingToolbox/WindTerm/issues/1051) | Apple M1 芯片适配 | 不适用 | 该条询问上游 Apple M1 适配时间，属于发行计划问题，仓库代码不能推断发布日期。 |
| [1053](https://github.com/kingToolbox/WindTerm/issues/1053) | 快捷键隐藏或显示窗口 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1054](https://github.com/kingToolbox/WindTerm/issues/1054) | Toggle Window 快捷键 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1055](https://github.com/kingToolbox/WindTerm/issues/1055) | Vim 鼠标滚动行数异常 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1057](https://github.com/kingToolbox/WindTerm/issues/1057) | SSH 密钥交换算法缺失导致卡死 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1058](https://github.com/kingToolbox/WindTerm/issues/1058) | 长传文件进度错误或失败 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1060](https://github.com/kingToolbox/WindTerm/issues/1060) | screen 中光标和方向键异常 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1061](https://github.com/kingToolbox/WindTerm/issues/1061) | 无权限下载文件导致崩溃 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1062](https://github.com/kingToolbox/WindTerm/issues/1062) | docker stats 输出问题 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1063](https://github.com/kingToolbox/WindTerm/issues/1063) | 串口无法清屏 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1065](https://github.com/kingToolbox/WindTerm/issues/1065) | 连接后执行自动登录脚本 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1066](https://github.com/kingToolbox/WindTerm/issues/1066) | 标签切换 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1067](https://github.com/kingToolbox/WindTerm/issues/1067) | WSL Vim 无法用 Shift 输入大写 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1068](https://github.com/kingToolbox/WindTerm/issues/1068) | 锁屏密码不生效 | 存在 | 锁屏只保存内存中的布尔状态，不校验锁屏密码，见 `apps/windterm/src/desktop.rs`。 |
| [1069](https://github.com/kingToolbox/WindTerm/issues/1069) | 合并程序文件为单一可执行文件 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1070](https://github.com/kingToolbox/WindTerm/issues/1070) | ARM64/AArch64 支持 | 存在 | 当前工作区未提供 ARM64 发布目标或交叉编译产物。 |
| [1072](https://github.com/kingToolbox/WindTerm/issues/1072) | 特殊超时设置导致文件管理器失败 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1073](https://github.com/kingToolbox/WindTerm/issues/1073) | 中文磁盘信息错位 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1074](https://github.com/kingToolbox/WindTerm/issues/1074) | JumpServer 文件列表不更新 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1075](https://github.com/kingToolbox/WindTerm/issues/1075) | 统一管理服务器密码 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1076](https://github.com/kingToolbox/WindTerm/issues/1076) | tmux 无法复制选中的词 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1077](https://github.com/kingToolbox/WindTerm/issues/1077) | CPU 和内存使用率视图 | 存在 | 没有远端进程、CPU、内存或网卡监控视图。 |
| [1078](https://github.com/kingToolbox/WindTerm/issues/1078) | macOS 文件无法用指定应用打开 | 存在 | 资源管理器没有“用指定应用打开”或编辑后回传功能，见 `apps/windterm/src/desktop/explorer.rs`。 |
| [1080](https://github.com/kingToolbox/WindTerm/issues/1080) | 自定义确认补全按键 | 存在 | 补全确认键硬编码为 Enter，见 `apps/windterm/src/desktop/editor.rs`。 |
| [1081](https://github.com/kingToolbox/WindTerm/issues/1081) | SSH 登录小米路由器卡死 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1083](https://github.com/kingToolbox/WindTerm/issues/1083) | Cygwin 启动 tmux 不是终端 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1085](https://github.com/kingToolbox/WindTerm/issues/1085) | 多窗口快捷栏显示错误 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1086](https://github.com/kingToolbox/WindTerm/issues/1086) | 无法密码登录 Windows OpenSSH | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1087](https://github.com/kingToolbox/WindTerm/issues/1087) | 会话认证信息保存错误 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1088](https://github.com/kingToolbox/WindTerm/issues/1088) | 保存认证信息并自动登录 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1090](https://github.com/kingToolbox/WindTerm/issues/1090) | 记录窗口日志到文件 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1094](https://github.com/kingToolbox/WindTerm/issues/1094) | 多次 Ctrl+L 清屏后显示错误 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1095](https://github.com/kingToolbox/WindTerm/issues/1095) | 折叠、代理转发、标签和 Vim 等建议 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1096](https://github.com/kingToolbox/WindTerm/issues/1096) | 新增 Shell 会话未反映到面板 | 存在 | 会话列表来自静态 TOML 配置，不发现运行中新增的 WSL 发行版，见 `crates/config/src/lib.rs`。 |
| [1097](https://github.com/kingToolbox/WindTerm/issues/1097) | 粘贴文本被附加控制字符 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1098](https://github.com/kingToolbox/WindTerm/issues/1098) | 总是显示没有文件管理器 | 存在 | 文件面板只为配置为 SFTP 的标签建立远端客户端，普通 SSH 标签显示本地文件，见 `apps/windterm/src/desktop.rs`。 |
| [1099](https://github.com/kingToolbox/WindTerm/issues/1099) | 监控系统资源 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1101](https://github.com/kingToolbox/WindTerm/issues/1101) | 自动复制选区在部分场景失效 | 存在 | 终端适配器只维护内部剪贴板，系统剪贴板桥接仅在 native eframe 路径，见 `apps/windterm/src/desktop/interaction.rs`、`apps/windterm/src/desktop/native.rs`。 |
| [1105](https://github.com/kingToolbox/WindTerm/issues/1105) | 预发布版无法连接网络设备 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1107](https://github.com/kingToolbox/WindTerm/issues/1107) | 下载大文件时崩溃 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1108](https://github.com/kingToolbox/WindTerm/issues/1108) | 输入用户名即报错 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1109](https://github.com/kingToolbox/WindTerm/issues/1109) | 如何运行项目 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1110](https://github.com/kingToolbox/WindTerm/issues/1110) | 鼠标选区失效 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1111](https://github.com/kingToolbox/WindTerm/issues/1111) | 忘记主密码后的重置 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1112](https://github.com/kingToolbox/WindTerm/issues/1112) | 隧道、补全、分组等功能建议 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1114](https://github.com/kingToolbox/WindTerm/issues/1114) | Vim 显示意外字符 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1115](https://github.com/kingToolbox/WindTerm/issues/1115) | 同样认证信息在其他客户端可用 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1116](https://github.com/kingToolbox/WindTerm/issues/1116) | 会话标签排序 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1117](https://github.com/kingToolbox/WindTerm/issues/1117) | Telnet 脚本自动登录 | 存在 | Telnet 通道实现协商和收发，没有按提示词匹配脚本层，见 `crates/protocol/src/telnet.rs`。 |
| [1119](https://github.com/kingToolbox/WindTerm/issues/1119) | 预发布版无法新建文件夹 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1120](https://github.com/kingToolbox/WindTerm/issues/1120) | 鼠标操作增加 Duplicate SSH Channel | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1123](https://github.com/kingToolbox/WindTerm/issues/1123) | 文件管理器快速删除 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1124](https://github.com/kingToolbox/WindTerm/issues/1124) | 字体和图像锯齿 | 不适用 | 这是特定平台的字体栅格化/拖动延迟报告，仓库没有对应显示器和系统环境，不能据此确认同一缺陷。 |
| [1127](https://github.com/kingToolbox/WindTerm/issues/1127) | 增加自动更新 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1129](https://github.com/kingToolbox/WindTerm/issues/1129) | 显示树形目录 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1130](https://github.com/kingToolbox/WindTerm/issues/1130) | 在 WindTerm 中打开便携版 Git Bash | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1131](https://github.com/kingToolbox/WindTerm/issues/1131) | 无法传输阿里云内网服务器文件 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1132](https://github.com/kingToolbox/WindTerm/issues/1132) | 下载文件时运行缓慢 | 不适用 | 原 issue 没有文件规模、服务器、链路或对照数据。Rust 下载任务在后台执行，实际吞吐需要外部服务器测量。 |
| [1133](https://github.com/kingToolbox/WindTerm/issues/1133) | Sysmon 可用内存错误 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1134](https://github.com/kingToolbox/WindTerm/issues/1134) | Windows 配置无法在 Linux 使用 | 存在 | TOML 本身可移植，但程序路径、设备路径和布局路径没有跨平台转换层，见 `crates/config/src/lib.rs`。 |
| [1135](https://github.com/kingToolbox/WindTerm/issues/1135) | 升级后 Alt+B 和 Alt+F 失效 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1138](https://github.com/kingToolbox/WindTerm/issues/1138) | 启动两次时重复要求主密码 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1139](https://github.com/kingToolbox/WindTerm/issues/1139) | 端口转发无法处理大量连接 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1140](https://github.com/kingToolbox/WindTerm/issues/1140) | docker stats 应单屏显示 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1142](https://github.com/kingToolbox/WindTerm/issues/1142) | 设置视图只读 | 存在 | 有全局锁屏但没有只读视图模式，见 `apps/windterm/src/desktop.rs`。 |
| [1143](https://github.com/kingToolbox/WindTerm/issues/1143) | Vim 语法高亮 | 存在 | 终端只处理 SGR 样式，没有 Vim 语法或关键词高亮器。 |
| [1148](https://github.com/kingToolbox/WindTerm/issues/1148) | 无法点击切换 tmux 面板 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1149](https://github.com/kingToolbox/WindTerm/issues/1149) | 升级导入和日志目录两个问题 | 存在 | 布局恢复支持 TOML，但没有旧版 WindTerm 会话格式迁移，日志目录配置只在 Rust 配置模型中生效，见 `crates/workbench/src/layout/persistence.rs`、`crates/session/src/logging.rs`。 |
| [1150](https://github.com/kingToolbox/WindTerm/issues/1150) | 连接一段时间后断开 | 存在 | 会话断开后仅进入停止状态，提供手动 Reconnect，没有自动保持连接策略，见 `crates/session/src/lib.rs`。 |
| [1151](https://github.com/kingToolbox/WindTerm/issues/1151) | Windows X Server 致命错误 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1153](https://github.com/kingToolbox/WindTerm/issues/1153) | 全选复制只复制可视区域 | 存在 | 选择模型按可见行生成文本，没有独立的“复制完整输出/全选历史”动作，见 `apps/windterm/src/desktop/interaction.rs`。 |
| [1154](https://github.com/kingToolbox/WindTerm/issues/1154) | 反复弹出 manpath 警告 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1156](https://github.com/kingToolbox/WindTerm/issues/1156) | 清除终端信息和隐藏时间戳行号 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1157](https://github.com/kingToolbox/WindTerm/issues/1157) | 需要二次登录的服务器断开 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1158](https://github.com/kingToolbox/WindTerm/issues/1158) | Ctrl+左键直接打开链接 | 存在 | 工作台没有链接检测或 Ctrl+点击打开 URL 的 hotspot，见 `apps/windterm/src/desktop/render.rs`。 |
| [1159](https://github.com/kingToolbox/WindTerm/issues/1159) | 堡垒机 channel exec 失败 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1161](https://github.com/kingToolbox/WindTerm/issues/1161) | 批量执行增加同步按钮 | 存在 | 发送器按一次发送完成，没有等待上一条命令结束的批量队列，见 `apps/windterm/src/desktop/editor.rs`。 |
| [1162](https://github.com/kingToolbox/WindTerm/issues/1162) | ARM64 架构版本 | 存在 | 仓库没有 ARM64 安装包、交叉构建任务或发布产物，见根 `Cargo.toml` 和 `apps/windterm/Cargo.toml`。 |
| [1163](https://github.com/kingToolbox/WindTerm/issues/1163) | M1 全屏产生黑窗口 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1164](https://github.com/kingToolbox/WindTerm/issues/1164) | 右键清屏操作灰色 | 存在 | 工作台没有对应的清屏/清除右键动作，终端清除依赖远端控制序列，见 `crates/terminal/src/parser.rs`。 |
| [1165](https://github.com/kingToolbox/WindTerm/issues/1165) | 连接提示 Couldn't apply options | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1166](https://github.com/kingToolbox/WindTerm/issues/1166) | 保存会话认证信息并自动登录 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1167](https://github.com/kingToolbox/WindTerm/issues/1167) | 历史命令、折叠和联想不显示 | 存在 | 本地编辑器只从最近 512 行取补全词，没有持久 Shell 历史数据库，见 `apps/windterm/src/desktop/editor.rs`。 |
| [1168](https://github.com/kingToolbox/WindTerm/issues/1168) | 快捷指令显示不完整 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1169](https://github.com/kingToolbox/WindTerm/issues/1169) | 动态隧道代理失败 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1171](https://github.com/kingToolbox/WindTerm/issues/1171) | 右键增加 SCP 和 SFTP 传输 | 存在 | 资源管理器支持 SFTP/SCP 切换和复制，但只有键盘动作，没有右键命令入口，见 `crates/workbench/src/explorer.rs`。 |
| [1174](https://github.com/kingToolbox/WindTerm/issues/1174) | 多窗口添加会话后不同步 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1175](https://github.com/kingToolbox/WindTerm/issues/1175) | 查找高亮显示异常 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1176](https://github.com/kingToolbox/WindTerm/issues/1176) | 下载无权限文件导致崩溃 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1177](https://github.com/kingToolbox/WindTerm/issues/1177) | tn3270/tn3270e 仿真 | 存在 | 协议枚举和终端型号没有 tn3270/tn3270e，见 `crates/protocol/src/endpoint.rs`、`crates/terminal/src/model.rs`。 |
| [1178](https://github.com/kingToolbox/WindTerm/issues/1178) | Windows 无法连接 OpenWRT | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1180](https://github.com/kingToolbox/WindTerm/issues/1180) | 关闭 CurrentDir 提示 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1181](https://github.com/kingToolbox/WindTerm/issues/1181) | 随机闪退 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1187](https://github.com/kingToolbox/WindTerm/issues/1187) | 文件双栏拖拽和内置编辑器 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1190](https://github.com/kingToolbox/WindTerm/issues/1190) | Telnet 连接闪退 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1191](https://github.com/kingToolbox/WindTerm/issues/1191) | 快捷指令无法绑定热键 | 存在 | 快捷栏仅支持 F1–F12 顺序绑定，快捷指令没有独立热键字段，见 `crates/config/src/workbench.rs`。 |
| [1192](https://github.com/kingToolbox/WindTerm/issues/1192) | macOS 崩溃 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1193](https://github.com/kingToolbox/WindTerm/issues/1193) | git log 显示乱码 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1194](https://github.com/kingToolbox/WindTerm/issues/1194) | 非英语键盘问题 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1195](https://github.com/kingToolbox/WindTerm/issues/1195) | tailf 时无法清屏 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1196](https://github.com/kingToolbox/WindTerm/issues/1196) | M1 Shell 乱码 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1197](https://github.com/kingToolbox/WindTerm/issues/1197) | 重连后退格和认证输入异常 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1198](https://github.com/kingToolbox/WindTerm/issues/1198) | 法语键盘在 Vim 中字符错误 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1199](https://github.com/kingToolbox/WindTerm/issues/1199) | 界面缩放问题 | 不适用 | 原 issue 没有给出可复现的缩放比例和窗口后端。仓库有固定 native 字体但不能由此确认该平台视觉故障。 |
| [1200](https://github.com/kingToolbox/WindTerm/issues/1200) | 自定义快捷键绑定 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1201](https://github.com/kingToolbox/WindTerm/issues/1201) | 串口中文显示异常 | 存在 | 串口通道按字节流处理，没有字符集选择或 GBK 解码层，见 `crates/protocol/src/lib.rs`。 |
| [1207](https://github.com/kingToolbox/WindTerm/issues/1207) | macOS 版本文件系统问题 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1209](https://github.com/kingToolbox/WindTerm/issues/1209) | 控制字符导致乱码 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1211](https://github.com/kingToolbox/WindTerm/issues/1211) | 输入 configure 参数后卡死 | 存在 | 现有实现和 `docs/features.md` 的范围说明未覆盖该能力，属于对应缺失。 |
| [1212](https://github.com/kingToolbox/WindTerm/issues/1212) | 重命名发送器标签并支持十六进制复制 | 存在 | 发送器编辑器没有标签重命名或十六进制模式，见 `apps/windterm/src/desktop/editor.rs`。 |
| [1213](https://github.com/kingToolbox/WindTerm/issues/1213) | Debian 无法启动 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1214](https://github.com/kingToolbox/WindTerm/issues/1214) | Cisco 报非存在通道 EOF | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1215](https://github.com/kingToolbox/WindTerm/issues/1215) | SSH 无法保持连接 | 存在 | SSH 通过系统客户端启动，但配置没有 ServerAlive/自动重连选项，见 `crates/protocol/src/ssh.rs`。 |
| [1216](https://github.com/kingToolbox/WindTerm/issues/1216) | 同步输入偶发问题 | 不存在 | 相关实现和回归测试未显示该 issue 所述的同一缺陷。 |
| [1217](https://github.com/kingToolbox/WindTerm/issues/1217) | cat 二进制文件导致显示异常 | 存在 | 终端将任意输入交给 VT 解析器，未提供二进制输出隔离模式，见 `crates/terminal/src/parser.rs`。 |
| [1219](https://github.com/kingToolbox/WindTerm/issues/1219) | 中文终端错乱 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1220](https://github.com/kingToolbox/WindTerm/issues/1220) | Windows 指纹解锁 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1223](https://github.com/kingToolbox/WindTerm/issues/1223) | 永久关闭文件上传提示 | 存在 | 文件传输流程没有永久跳过上传确认的设置字段，见 `crates/config/src/workbench.rs`、`apps/windterm/src/desktop/explorer.rs`。 |
| [1224](https://github.com/kingToolbox/WindTerm/issues/1224) | 会话开头总有调试信息 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1226](https://github.com/kingToolbox/WindTerm/issues/1226) | 标签关闭按钮样式错误 | 不适用 | 上游 issue 针对 Qt/平台集成、外部工具或上游特有实现，WindTermRust 没有同一模块，无法映射为同一缺陷。 |
| [1228](https://github.com/kingToolbox/WindTerm/issues/1228) | 批量导入会话脚本 | 存在 | 配置只支持 TOML，未提供 CSV 批量导入脚本或 API，见 `crates/config/src/lib.rs`。 |
