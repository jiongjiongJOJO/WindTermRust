# WindTerm 开放 issue 核查（615–921）

数据通过 GitHub Issues API 使用 `state=open`、`sort=created`、`direction=asc`、`per_page=100` 分页获取，再按 issue 编号升序输出，筛选编号 615 至 921，并排除带 `pull_request` 字段的条目。该范围实际有 **201 条开放 issue**，开放条目最高编号为 919，未把已关闭编号或 PR 虚构为 issue。

结论含义如下。**存在** 表示 WindTermRust 有对应缺失或可由代码确认的兼容缺口。**不存在** 表示当前实现和测试没有对应缺陷。**不适用** 表示问题依赖上游发行包、特定平台/设备或仓库未实现的外部系统，不能映射为 WindTermRust 的同一 bug。依据只引用仓库代码和测试，不复制 issue 正文中的凭据、令牌或其他敏感值。

| 原 issue | 中文标题 | 结论 | 依据 |
|---:|---|---|---|
| 615 | tmux 中历史缓冲显示不正确 | 存在 | tmux 仅通过 `crates/protocol/src/pty.rs` 启动独立 PTY，终端只保留本地 `TerminalOptions.scrollback`，没有读取或同步 tmux 自身历史缓冲的实现。 |
| 616 | Shell 中 Vim 光标移动后画面错误 | 不存在 | `crates/terminal/src/parser.rs` 处理光标移动和换行，`crates/terminal/tests/vt.rs` 覆盖光标、重绘范围与分块输入。 |
| 617 | 不支持自定义背景图片 | 存在 | `crates/config/src/theme.rs` 和 `apps/windterm/src/desktop/native.rs` 仅支持颜色、透明度和字体回退，没有背景图片配置或加载。 |
| 619 | 标题为 M，正文为空 | 不适用 | GitHub issue 没有可判断的需求或复现信息，WindTermRust 中没有对应行为可核查。 |
| 621 | less 回滚时出现 Esc-M 字符 | 不存在 | VT 解析由 `vte` 增量处理，`crates/terminal/src/parser.rs` 对 ESC/CSI 有完整状态机，未见把转义字节当普通文本写入的路径。 |
| 623 | Ctrl+D 断开所有重复 SSH 会话 | 不存在 | `apps/windterm/src/input.rs` 只把 Ctrl+D 编成当前输入，`crates/session/src/lib.rs` 每个会话独立发送和停止，不存在全局 Ctrl+D 关闭逻辑。 |
| 624 | Windows 串口日志默认路径使用保留设备名 | 不存在 | `crates/session/src/logging.rs` 使用 `session-<id>-...` 临时目录和编号日志，不使用串口设备名作为目录。 |
| 626 | 重命名视图后重启未保存 | 存在 | `crates/workbench/src/layout/persistence.rs` 能保存标题，但 `apps/windterm/src/desktop` 没有视图重命名交互入口，端到端功能缺失。 |
| 627 | 多个端口转发的监听端口互相覆盖 | 不存在 | `crates/protocol/src/ssh.rs` 将每个 `local`、`remote`、`dynamic` 元素逐项生成参数，测试覆盖多条转发。 |
| 628 | tail -f 时 Ctrl+L 无法清屏 | 存在 | `apps/windterm/src/desktop.rs` 将 Ctrl+L 绑定为锁屏快捷键，工作台不会把它发送给远端，因此与终端清屏控制键冲突。 |
| 630 | 导入 XShell 会话 | 存在 | 配置只支持自身 TOML，`crates/config/src/lib.rs` 没有 XShell 格式解析器或导入命令。 |
| 631 | 从会话菜单跳转到已打开会话 | 不存在 | `apps/windterm/src/desktop/interaction.rs` 的 `activate_session` 会复用已存在标签，`apps/windterm/src/desktop/menu.rs` 的会话菜单直接激活该标签。 |
| 632 | 改进多步骤 keyboard-interactive 认证 | 存在 | SSH 通过 `crates/protocol/src/pty.rs` 使用系统客户端并固定 `BatchMode=yes`，没有 keyboard-interactive 提示和多步交互层。 |
| 633 | 发送窗口支持发送单行 | 不存在 | `apps/windterm/src/desktop/menu.rs` 提供 Sender，`apps/windterm/src/desktop/editor.rs` 的 Enter 将编辑器内容作为一条输入发送。 |
| 634 | 复制会话后自动打开原文件夹 | 存在 | `SessionManager::duplicate` 只复制协议和尺寸，`SessionTree` 的父目录不会随复制操作建立或持久化。 |
| 637 | 显示或隐藏地址栏快捷键 | 不适用 | Rust 工作台没有上游 Qt 地址栏这一 UI 部件，也没有同名设置可复现。 |
| 638 | 长期运行后未知崩溃 | 不适用 | 这是上游桌面程序的无堆栈平台崩溃报告，当前仓库没有同一原生程序或可复现条件。 |
| 640 | 支持 trzsz | 存在 | `crates/workbench/src/transfer/modem.rs` 仅实现 XModem、YModem、ZModem，未实现 trzsz。 |
| 641 | 隐藏或自动隐藏下载面板 | 不存在 | `apps/windterm/src/desktop/explorer.rs` 处理 Esc 关闭文件面板，传输任务仍在后台轮询。 |
| 643 | 无法连接 OpenSSH 6.2 服务器 | 不适用 | Rust 使用本机 OpenSSH 进程协商算法，未自实现该旧版本服务器的 KEX 兼容层。 |
| 644 | 连接启用 MFA 的服务器时绕过 MFA | 存在 | 当前 SSH 通道使用批处理模式，没有 MFA 或 keyboard-interactive 提示流程。 |
| 646 | 关闭 SFTP 后仍无法连接华为交换机 | 不适用 | 问题依赖特定厂商 SSH 行为，Rust 只调用系统 OpenSSH，仓库没有该设备协议实现。 |
| 648 | 连续输出导致 CPU 占用过高 | 不存在 | `apps/windterm/src/live.rs` 和 `desktop.rs` 都限制每轮轮询次数，`crates/protocol/src/lib.rs` 使用有界读取队列，避免无限忙循环。 |
| 649 | macOS X11 失败 | 不适用 | SSH 的 X11 选项仅转交系统 OpenSSH，X 服务、DISPLAY 和 macOS 授权不由仓库管理。 |
| 650 | 无法上传大文件 | 不存在 | `crates/workbench/src/transfer.rs` 使用临时文件、字节数核对和异步 worker，没有 20 MiB 的硬编码上限，测试覆盖临时文件发布和大小核对。 |
| 651 | macOS 应用图标过大 | 不适用 | 仓库没有上游 macOS 应用包图标资源或打包配置。 |
| 654 | 关闭 WindTerm 提示音 | 不存在 | `crates/terminal/src/parser.rs` 不把 BEL 转发为绘制字符或本地音效，当前前端没有主动发声逻辑。 |
| 657 | 导入 2.2.0 会话 | 存在 | `crates/config/src/lib.rs` 只读取当前 TOML schema，没有旧版本会话迁移器。 |
| 659 | 编码显示错误 | 存在 | 终端使用 `vte` 的 UTF-8 字符解码且没有每会话编码选择，`TerminalOptions` 也没有编码字段。 |
| 666 | 覆盖 Vim 光标形状设置 | 存在 | 解析器可响应远端 DECSCUSR，但 `TerminalOptions` 没有用户级光标覆盖配置，无法强制统一竖线光标。 |
| 669 | 重复十次后所有会话断开 | 不存在 | `SessionManager` 没有按重复次数关闭全部会话的逻辑，容量和生命周期测试也按会话独立处理。 |
| 670 | macOS 2.4 退出时报错 | 不适用 | 这是上游 macOS 退出崩溃报告，当前实现没有同一 Qt 生命周期或发行包。 |
| 671 | 增加资源监控窗口 | 存在 | 仓库只监控会话和传输状态，没有远程 CPU、内存资源采集或监控窗口。 |
| 673 | 会话流程与认证数据同步建议 | 存在 | 配置模型没有认证数据、云同步或登录流程编辑器，SSH 连接只构造系统客户端参数。 |
| 674 | KEX 加密算法不匹配 | 不适用 | 算法协商由系统 OpenSSH 完成，Rust 没有独立 KEX 实现或该服务器的算法兼容代码。 |
| 676 | 快捷命令窗口 | 不存在 | `QuickAction::Sender`、`apps/windterm/src/desktop/menu.rs` 和 `apps/windterm/src/desktop/editor.rs` 已提供命令发送窗口及可配置 snippets。 |
| 677 | clear 命令偶尔不可用 | 不存在 | `crates/terminal/src/parser.rs` 实现 `CSI J/K` 擦除，VT 回归测试覆盖清屏与历史独立性。 |
| 679 | 文本字段中的 != 无法输入 | 不适用 | Rust 没有上游认证文本字段，配置也不接受或解析密码字符串，无法形成同一 UI 缺陷。 |
| 680 | macOS 显示多余字符 | 不适用 | 报告依赖上游 macOS 原生渲染，仓库没有对应平台界面复现。 |
| 681 | MacBook M1 退出崩溃 | 不适用 | 这是上游 macOS/架构相关崩溃，Rust 代码没有该 Qt 全局对象生命周期。 |
| 682 | MacBook M1 无法识别快捷键 | 不存在 | 原生适配器将 macOS Command 视作控制修饰键，并处理系统 Paste 事件，未见同一快捷键丢失路径。 |
| 683 | Vim 自动换行后行未对齐 | 不存在 | `crates/terminal/src/row.rs` 维护双列单元格和字素宽度，`crates/terminal/tests/vt.rs` 覆盖换行与宽字符。 |
| 684 | VPN 离线导致窗口崩溃 | 不适用 | 仓库没有 VPN 监听或上游窗口崩溃处理，连接错误只转换为会话停止事件。 |
| 686 | clear 后旧画面重新出现 | 不存在 | 屏幕擦除会清理行和回滚状态，`crates/terminal/tests/vt.rs` 有 clear/history 回归测试。 |
| 687 | 高速上传仍然很慢 | 不适用 | 上游的高速传输开关不在 Rust 实现范围，当前 SFTP worker 没有对应模式可比较。 |
| 688 | 会话搜索支持 IP | 存在 | `apps/windterm/src/desktop/menu.rs` 的 Sessions 菜单只以 `SessionProfile.name` 建索引，连接 host 没有加入搜索文本。 |
| 690 | 会话多级目录 | 存在 | `SessionTree` 库支持父子文件夹，但配置和桌面交互没有创建、移动、保存多级会话目录的完整流程。 |
| 691 | 无法在 Wayland 启动 | 不存在 | `apps/windterm/Cargo.toml` 的 native feature 同时启用 eframe 的 x11 和 wayland 后端。 |
| 692 | 自定义关键字高亮颜色 | 存在 | 工作台只有当前搜索命中高亮，主题配置没有持久化关键字规则或按词着色。 |
| 694 | 不支持 MFA 验证 | 存在 | 同 644，系统 SSH 通道固定批处理模式，没有 MFA 交互层。 |
| 695 | macOS 升级后会话丢失 | 不适用 | 报告针对上游升级包和 macOS 菜单，Rust 只有受控 TOML 配置与布局文件，没有同一升级器。 |
| 696 | 分辨率变化后会话面板行距异常 | 不适用 | 这是上游跨机器桌面 DPI 布局问题，Rust 当前终端适配器没有该 Qt 面板。 |
| 697 | 无法使用 GNU Screen 4.00.03 | 存在 | 终端仅承诺常用 VT 子集，`docs/features.md` 也记录完整终端型号兼容性尚未逐项核对，老 Screen 控制序列缺少专门回归。 |
| 698 | macOS 10.14 关闭程序崩溃 | 不适用 | 这是上游 macOS 发行程序崩溃，仓库没有该版本应用包。 |
| 699 | 会话侧栏自动隐藏 | 存在 | 桌面只有固定侧栏和手动 Focus 模式，`Desktop::sidebar` 没有鼠标移入移出自动隐藏状态。 |
| 700 | macOS 支持 Powerline | 存在 | 终端可保留 Powerline 字符，但配置没有字体族或 Powerline 字体选择，native 渲染器仅使用固定等宽字体和有限回退。 |
| 701 | Vim 滚动时窗口抖动 | 不存在 | 布局重绘使用稳定的 pane 几何和有界 dirty rows，没有随 Vim 滚动改变窗口尺寸的逻辑。 |
| 702 | 2.4.x 大文件上传失败 | 不存在 | SFTP 上传在 worker 中分段检查远端大小并以临时文件发布，没有 20 MiB 限制，测试覆盖临时文件发布和大小核对。 |
| 703 | 启动会话时询问串口 | 存在 | `ConnectionSpec` 要求固定 `device`，`Desktop` 没有串口选择对话框或启动时替换设备的流程。 |
| 704 | 识别 macOS 用户 zprofile | 不适用 | Shell 由 `portable-pty` 的默认程序启动，仓库不解析或替代 macOS shell profile。 |
| 705 | macOS Shell locale 为 C | 不适用 | Rust 只设置 PTY 的 TERM，locale 继承宿主 shell，未实现 macOS locale 管理。 |
| 708 | 私钥登录无响应 | 存在 | `SshOptions` 没有 identity file 字段，配置无法显式选择 SSH 身份文件，认证交互也未由 Rust 管理。 |
| 709 | Ctrl+S 使终端冻结 | 存在 | `apps/windterm/src/desktop.rs` 将 Ctrl+S 绑定为 Split，不能作为远端终端的原始 Ctrl+S，存在快捷键冲突。 |
| 710 | macOS 无法编辑会话 | 存在 | 当前工作台可创建和选择会话，但没有会话属性编辑器或 native 菜单编辑流程。 |
| 711 | 连接 OpenWrt 19.07 无响应 | 不适用 | 问题依赖特定 OpenWrt SSH 服务端，Rust 连接调用系统 OpenSSH，没有厂商兼容层。 |
| 712 | brew 安装 WindTerm 下载失败 | 不适用 | 仓库没有 Homebrew cask 或上游发行包清单。 |
| 714 | macOS 使用默认编辑器打开 | 存在 | 文件面板只实现浏览和传输，`apps/windterm/src/desktop/explorer.rs` 没有调用系统默认编辑器的操作。 |
| 715 | 原生支持 Teleport | 存在 | `Protocol` 枚举没有 Teleport 类型，协议层也没有 Teleport 客户端。 |
| 716 | 同步输入发送错误命令 | 不存在 | `Desktop::targets` 明确生成同步目标，`send` 对每个目标发送同一字节数组，且 pending 队列按会话保存。 |
| 718 | Windows 125% 缩放图标异常 | 不适用 | 这是上游原生图标与 DPI 的平台问题，Rust 工作台没有同一资源包。 |
| 719 | zsh 找不到 brew | 不适用 | 命令查找路径由宿主 zsh 环境决定，Rust 不修改 Homebrew 安装路径。 |
| 725 | 安装路径含空格导致启动错误 | 不存在 | `crates/protocol/src/pty.rs` 使用 `CommandBuilder` 的独立参数，测试验证含空格和分号的参数不会被 shell 拆分。 |
| 727 | 无法连接 AIX Unix | 不适用 | AIX 兼容性取决于系统 OpenSSH 和服务器算法，仓库没有 AIX 特定实现。 |
| 729 | SSH 非 22 端口无法连接 | 不存在 | `Endpoint::Ssh` 保存可选端口，`pty.rs` 使用 `-p`，`crates/protocol/src/pty.rs` 测试覆盖非默认端口参数。 |
| 731 | 导入 SecureCRT 导出文件 | 存在 | 没有 SecureCRT XML 或 dump 解析器，配置导入只接受本项目 TOML。 |
| 732 | 文件传输延迟 | 不存在 | SFTP/传输任务在独立 worker 执行，终端发送队列独立于文件任务，未发现阻塞终端输入的共享锁。 |
| 735 | 正确认证信息仍无法登录 | 不适用 | 这是具体服务器认证配置问题，Rust 使用系统 SSH 批处理连接，仓库没有该服务器的认证复现。 |
| 737 | 拔出串口设备后软件完全卡死 | 不存在 | 串口读取线程把断开错误送入有界队列，`Connection::Drop` 取消并 join，虚拟串口重开测试覆盖生命周期。 |
| 738 | 需要多次输入主密码 | 不适用 | Rust 没有上游主密码或自动登录弹窗，无法产生同一重复提示。 |
| 739 | 动态代理不可用 | 不存在 | `SshOptions.dynamic` 生成 `-D 127.0.0.1:<port>`，HTTP/SOCKS 代理也在 `crates/protocol/src/proxy.rs` 实现。 |
| 740 | screen 中无法采集日志 | 不存在 | `SessionLog::record` 从每个会话接收流提取可见文本，screen/tmux 输出仍经过同一终端解析和日志路径。 |
| 741 | 端口转发支持绑定 127.x 地址 | 存在 | `crates/protocol/src/ssh.rs` 将监听地址固定为 `127.0.0.1`，`PortForward` 只有端口字段，没有自定义绑定 IP。 |
| 742 | 全局 SSH keep-alive 配置 | 存在 | SSH 配置模型没有全局 ServerAlive 字段，只有 SFTP 客户端内部固定参数，不能按全局设置管理 SSH 会话。 |
| 743 | SSH 验证默认配置全局生效 | 存在 | 连接参数固定 `StrictHostKeyChecking=yes`，配置没有可继承的全局 SSH 验证策略。 |
| 747 | 记住 SSH 登录信息 | 存在 | 配置模型不保存认证字段，连接使用系统客户端批处理模式，未提供认证信息保存开关。 |
| 749 | 输入时选中文本被自动擦除 | 不存在 | `Desktop` 的选区是本地显示状态，普通 `dispatch` 只发送按键，不调用清除选区内容的操作。 |
| 750 | 使用 screen 导致 Vim 等界面异常 | 存在 | 终端只覆盖常用 VT 子集，旧 screen/Vim 组合没有专门兼容测试，属于当前 VT 兼容缺口。 |
| 751 | 支持从命令行启动 WindTerm | 不存在 | `apps/windterm/src/main.rs` 支持 `--config`、`--session`、`--connect`、`--gui` 等命令行入口。 |
| 752 | 串口控制序列解析错误 | 不存在 | 串口与其他通道共用 `Terminal` 解析器，输入和控制序列不走串口专用文本替换，VT 测试覆盖分块解析。 |
| 758 | 资源管理器支持拖拽下载 | 存在 | `apps/windterm/src/desktop/explorer.rs` 只有键盘 Copy、Cancel 和传输动作，没有鼠标拖放下载事件。 |
| 759 | 无法用密码登录华为路由器 | 不适用 | 问题依赖厂商认证交互，Rust 依赖系统 OpenSSH，未实现华为专用认证协议。 |
| 760 | macOS 无法设置字体 | 存在 | native 渲染器固定 `FontId::monospace(15.)`，配置没有字体族或字号字段。 |
| 761 | 无密码设备 SSH 卡住 | 不适用 | 系统 SSH 可通过自身密钥或代理完成无密码认证，Rust 不管理该服务器的认证方式。 |
| 762 | SFTP 支持从剪贴板上传 | 存在 | 资源管理器没有剪贴板文件对象解析，传输入口只接受文件路径和选中条目。 |
| 764 | 何时适配 Apple M1 | 不适用 | 这是上游二进制架构发布问题，仓库没有 M1 专用发行包或适配承诺。 |
| 765 | 连接服务器时按 Enter 导致卡住 | 存在 | `Connection::open` 在调用线程内执行 DNS、连接和进程启动，网络连接最长等待十秒，缺少异步连接状态。 |
| 768 | X/Y/Z Modem 下载路径不生效 | 不存在 | `Modem::receive` 通过 `LocalFileBrowser::resolve_new` 使用传入路径，并以临时文件原子发布。 |
| 769 | 支持 FTP 链接 | 存在 | `Protocol` 只有 SFTP、SSH、Telnet、TCP、串口等类型，没有 FTP 客户端。 |
| 773 | Auto Completion 路线 | 存在 | `apps/windterm/src/desktop/editor.rs` 仅按 Tab 从 snippets 和最近屏幕单词补全，未实现命令选项、参数、文件系统和上下文补全。 |
| 776 | 字体撕裂或模糊 | 不适用 | 报告是上游桌面缩放渲染问题，Rust native 字体路径和平台 DPI 仍由宿主决定，无法对应同一实现。 |
| 777 | 自动记录日志 | 不存在 | `[logging].automatic` 已由 `Config` 读取，`live.rs` 和 `desktop.rs` 在实时会话启动时开启日志。 |
| 778 | 自动登录时反复弹出主密码 | 不适用 | Rust 没有主密码和自动登录弹窗系统。 |
| 779 | 导入 MobaXterm 文件 | 存在 | 没有 MobaXterm 配置解析器或批量会话导入命令。 |
| 780 | Telnet 交互式自动登录 | 存在 | Telnet 只实现 NVT 协商和原始输入输出，没有 expect 规则、提示匹配或脚本引擎。 |
| 782 | 终端内 Ctrl+N 被新建会话占用 | 不存在 | `input::key` 将 Ctrl+N 编为控制字符，工作台快捷键表没有 Ctrl+N 全局绑定。 |
| 786 | 关闭 Auto completion suggests | 不存在 | Rust 补全只在本地编辑器按 Tab 显式触发，没有后台自动弹出的建议层。 |
| 787 | 记住 SSH 用户名 | 存在 | `SessionProfile` 只有 host/port 等连接字段，没有用户名字段或用户名记忆逻辑。 |
| 788 | 资源管理器支持鼠标侧键 | 存在 | crossterm 和 native 适配器只映射左、中、右键，`ExplorerAction` 没有侧键动作。 |
| 789 | 长期运行后经常无响应 | 不适用 | 这是上游 macOS 原生界面冻结报告，当前代码没有相同窗口和复现环境。 |
| 790 | 会话分组不支持多级目录 | 存在 | `SessionTree` 已有多级树 API，但工作台没有把创建、移动和目录状态写回配置的完整用户流程。 |
| 792 | 关闭 Auto completion suggests commands | 不存在 | 同 786，补全由 Tab 显式触发且没有自动建议弹层。 |
| 793 | 日期显示乱码 | 不存在 | `workbench::content::utc_time` 只生成 ASCII 的 UTC `HH:MM:SS`，没有本地编码转换。 |
| 794 | 打开会话时自动开启隧道 | 存在 | 端口转发只作为 SSH 连接参数，没有独立隧道生命周期或按会话打开隧道的工作台选项。 |
| 795 | 支持 trzsz | 存在 | 同 640，Modem 模块只包含 X/Y/ZModem。 |
| 796 | 长期记录串口日志导致崩溃 | 不存在 | 日志按 UTF-8 边界轮转并限制大小和保留段数，串口读写与日志写入均为有界路径。 |
| 797 | 清除全部屏幕输出 | 存在 | 虽然终端支持远端擦除序列，工作台没有清空当前屏幕和回滚的本地命令或快捷操作。 |
| 798 | 修改界面字体大小 | 存在 | 配置只有终端尺寸和主题，native 渲染器字号固定，工作台没有 UI 字号设置。 |
| 799 | 提供 Linux Flatpak | 不适用 | 这是发行和沙箱打包需求，仓库只包含 Cargo 工作区，没有 Flatpak 清单。 |
| 802 | OpenSSH 8.8 以上无法登录 | 不适用 | 算法兼容由系统 OpenSSH 版本负责，Rust 没有独立 SSH 算法栈。 |
| 803 | 增加 CPU 和内存监控 | 存在 | 没有远程资源采集协议、指标模型或监控面板。 |
| 804 | macOS 全屏地址栏异常 | 不适用 | Rust 工作台没有上游地址栏和 macOS 全屏桌面实现。 |
| 805 | 给 Vim 打开的文件着色 | 存在 | 终端只显示远端发送的 SGR，仓库没有按文件类型、IP、时间或关键字进行本地语法着色。 |
| 807 | 命令行批量创建 SSH 连接 | 存在 | CLI 可选择已有 TOML 会话，但没有从命令行参数批量创建或分组 SSH 配置的命令。 |
| 808 | 支持 btop 全屏显示 | 不存在 | 备用屏通过 `Terminal::alternate` 与主屏分离并关闭其回滚，尺寸变化和绘制由同一 VT 模型处理。 |
| 809 | macOS 清屏选项无效 | 不适用 | 当前仓库没有上游 macOS 右键清屏菜单，VT 清屏由通用解析器处理。 |
| 810 | 隐藏菜单栏后无法恢复 | 不适用 | Rust 终端工作台没有上游菜单栏部件。 |
| 811 | 关闭语法提示 | 不存在 | 仓库没有自动语法提示层，只有可选的 Tab 补全和 snippets。 |
| 812 | 切换用户后删除键和控制键异常 | 不存在 | PTY 启动时设置可配置 TERM，按键编码由当前终端模式决定，未有按用户名切换状态的逻辑。 |
| 813 | Linux Shell UTF-8 乱码 | 不存在 | `vte` 增量解析 UTF-8，`row.rs` 按字素和 Unicode 宽度存储，VT 测试覆盖中文和组合字符。 |
| 815 | 关闭命令提示 | 不存在 | 没有自动命令提示功能，只有用户按 Tab 才执行的编辑器补全。 |
| 816 | AIX 服务器无法删除输入字符 | 不适用 | AIX 的终端兼容取决于远端线路规约，仓库没有 AIX 专用键序列配置。 |
| 817 | 增加性能监控窗口 | 存在 | 同 803，工作台没有服务器性能指标窗口。 |
| 818 | macOS Option 键无法输入符号 | 不适用 | 这是 macOS 键盘布局和原生事件映射问题，仓库没有同一物理键盘环境可复现。 |
| 821 | 禁用主密码输入框 | 不适用 | Rust 没有主密码输入框。 |
| 824 | 2.4.x 上传大文件失败 | 不存在 | 同 702，Rust 传输使用临时文件和大小核对，没有该版本的固定大小失败路径。 |
| 825 | 连接成功后自动跳到指定文件夹 | 存在 | 会话连接配置没有 startup directory 字段，Shell 和 SSH 端点也没有成功后的 cd hook。 |
| 828 | 使用中突然无响应 | 不适用 | 这是上游 macOS 界面冻结报告，当前工作台没有同一平台问题证据。 |
| 829 | 端口转发窗口增加标签 | 不适用 | Rust 没有独立端口转发窗口，转发规则通过 TOML 的 `SshOptions` 配置。 |
| 831 | 命令行上传文件很慢 | 不适用 | 上游命令行传输行为不对应 Rust 的 SFTP worker 或 Modem CLI，缺少同一命令路径。 |
| 832 | Ctrl+R 被 WindTerm 占用 | 不存在 | 工作台快捷键没有 Ctrl+R，`input::key` 会把它发送为远端控制字符。 |
| 833 | 法语键盘 AltGr 加波浪号无效 | 不适用 | 这是特定操作系统键盘布局事件，仓库没有该布局的端到端输入测试。 |
| 834 | 文件传输时终端输入卡顿 | 不存在 | 文件传输在 `TransferTask` worker 线程中运行，终端输入队列和会话轮询不共享传输锁。 |
| 836 | sz 下载目录选择无效 | 不适用 | Rust 没有集成 sz 文件对话框，Modem 接收通过显式路径 API 选择目标。 |
| 838 | 特殊字符导致光标位置错误 | 不存在 | 屏幕单元格保存字素簇和双列续格，`unicode-width` 计算列宽，VT 测试覆盖组合和宽字符。 |
| 840 | Minicom 显示不完整 | 不存在 | 终端尺寸在 `SessionManager::resize` 中同步 PTY，自动换行和行宽由 VT 屏幕处理，没有固定 80 列限制。 |
| 841 | 关键字命令提示缺少 ll | 存在 | 补全词来自 snippets 和最近输出，没有内置命令数据库或 `ll` 规则集合。 |
| 842 | SFTP 支持 sudo 登录复制文件 | 存在 | `SftpClient` 只构造标准 OpenSSH SFTP/SCP 批处理命令，没有 sudo、su 或提权传输通道。 |
| 843 | 支持私钥登录吗 | 存在 | 连接配置没有 identity file 选项，不能在 WindTermRust 会话模型中显式指定身份文件。 |
| 844 | Ctrl+Backspace 无法删除单词 | 存在 | `apps/windterm/src/input.rs` 对 Backspace 统一发送 DEL，没有为 Ctrl+Backspace 生成独立序列或本地按词删除。 |
| 845 | 两个 SSH 会话之间直接传文件 | 存在 | `ExplorerPanel` 只维护一个远端 `SftpClient` 和本地侧，传输模型没有远端到远端任务。 |
| 847 | screen 新窗口只能显示约 50 行 | 不存在 | 回滚容量由 `TerminalOptions.scrollback` 配置且默认 2000，滚动视图没有 50 行硬限制。 |
| 848 | M1 上 arch 返回 i386 | 不适用 | 这是 Rosetta/架构选择导致的 macOS shell 环境问题，Rust 不强制 shell 架构。 |
| 849 | 提供 Android 版本 | 不适用 | 仓库目标是桌面和终端平台，没有 Android UI、输入后端或打包目标。 |
| 850 | 快捷栏支持多行 | 存在 | `WorkbenchSettings.quick_bar` 是最多 12 个单项动作，渲染器没有可调整高度的多行快捷栏。 |
| 853 | 退出 screen 后内容显示错误 | 不存在 | `Terminal::alternate` 保存主屏并在退出备用屏时恢复和标记全屏重绘，已有 VT 回归覆盖。 |
| 854 | 远程 Minicom 被限制为 80 字符 | 不存在 | PTY 尺寸随工作台或终端窗口调整，`SessionManager::resize` 同时更新远端通道和本地屏幕。 |
| 857 | 保存 SSH 用户名 | 存在 | 会话模型没有用户名字段，只保存 host、port 和协议，无法提供单独的用户名记忆设置。 |
| 858 | 找回忘记的主密码 | 不适用 | Rust 没有主密码存储和恢复机制。 |
| 859 | 资源管理器路径自动补全 | 存在 | `ExplorerPanel` 只有列表选择、进入目录和返回上级，没有可编辑路径输入框或补全器。 |
| 862 | 空闲一段时间后自动断开 | 不存在 | 连接生命周期只在 EOF、I/O 错误或显式停止时结束，没有按空闲时间自动断开的计时器。 |
| 863 | Vim 出现 ESC[?0c 等字符 | 不存在 | 终端对 DA/DSR 查询生成回复并由 `SessionManager::poll` 发回通道，不把这些控制序列显示为普通文本。 |
| 864 | 自动执行命令 | 存在 | 会话配置没有认证成功后的 command hook，CLI 也只负责启动连接，不执行预设交互脚本。 |
| 865 | 白色主题高亮太浅 | 不存在 | 配置提供 `day` 主题和自定义 foreground/background/palette，`Theme::resolve` 统一应用颜色，可调整高亮配色。 |
| 868 | Enter 可按会话发送 CRLF | 存在 | 普通终端 Enter 只在 Telnet 或远端 newline 模式下发送 CRLF，配置没有 per-session line ending 字段。 |
| 869 | 粘贴后自动补全建议未刷新 | 不存在 | `Editor::paste` 先清空 choices，再插入文本，避免回车使用旧建议。 |
| 870 | 自动执行命令保留前导空格 | 不适用 | Rust 当前没有自动执行命令字段或该保存流程，无法对应上游设置行为。 |
| 871 | 按名称和描述筛选会话 | 存在 | `SessionProfile` 没有 description 字段，`apps/windterm/src/desktop/menu.rs` 只用会话名生成筛选行。 |
| 872 | macOS 不识别路径中的 ~ | 存在 | 路径模型使用 `PathBuf`，没有统一的 home 展开函数，SFTP/本地路径不会把裸 `~` 转成用户目录。 |
| 874 | SFTP 不可用时终端无响应 | 不存在 | 文件面板创建和加载错误被 `Files::toggle` 捕获，SFTP worker 的失败只更新面板状态，不停止终端会话。 |
| 875 | 双击最大化标签 | 存在 | 鼠标处理只有点击、拖动和滚轮，`Desktop` 没有双击标签最大化状态。 |
| 876 | 会话打开时自动运行用户脚本 | 存在 | 没有脚本、宏或插件执行器，也没有 session-open hook。 |
| 878 | 部分 Linux 服务器 Vim 乱码 | 不存在 | PTY 设置 TERM，VT 解析和 UTF-8 字素处理由同一终端库完成，未见把 ESC 序列转成乱码文本的实现。 |
| 880 | ShowPane 快捷键改为 TogglePane | 不适用 | Rust 没有上游 `Window.ShowPane*` keymap 类别，文件、面板和分屏命令已经按当前状态切换。 |
| 882 | PowerShell 中 Ctrl+C 无效 | 不存在 | `input::key` 将 Ctrl+C 编成 ETX 并发送到当前 PTY，工作台没有拦截 Ctrl+C 的全局动作。 |
| 883 | 文件路径输入框回车应先进入目录 | 存在 | 资源管理器没有可编辑路径输入框，当前 Enter 只对列表选中的目录执行 Enter。 |
| 884 | 程序目录含空格无法识别 | 不存在 | 进程启动使用结构化参数，`pty.rs` 测试明确验证参数中的空格不会被拆解。 |
| 885 | SSH x11-req 请求失败 | 不适用 | `SshOptions.x11` 仅传递 `-X` 给系统 OpenSSH，X11 服务和授权不属于仓库。 |
| 887 | 拖动鼠标调整分屏 | 存在 | 分屏比例只能通过 `Alt+-`、`Alt+=` 和布局 API 调整，没有拖拽分隔线事件。 |
| 889 | 导入导出和多工作环境同步 | 存在 | `Config::to_toml` 与 `save_new` 支持单份配置序列化，但没有批量会话导入导出、每会话文件或同步服务。 |
| 890 | 专注模式中增加时间戳开关 | 不存在 | 时间戳已有 `QuickAction::Timestamps` 和 `[workbench].timestamps`，Focus 模式不禁用该操作。 |
| 891 | Telnet 滚动后看不到旧信息 | 不存在 | Telnet 数据经过同一 `Terminal` 回滚，`TerminalView::scroll` 支持历史定位，连接类型不会关闭回滚。 |
| 892 | 会话设置增加启动目录 | 存在 | `ConnectionSpec` 没有 cwd 或 startup_directory 字段，Shell/SSH 启动命令也没有工作目录设置。 |
| 893 | Neovim 渲染错位 | 存在 | 终端虽处理字素和宽度，但只覆盖常用 VT 子集，没有 Neovim/nvim-tree 回归用例，复杂控制序列仍是兼容缺口。 |
| 896 | 关闭提示音 | 不存在 | 终端解析器忽略 BEL 的本地音效行为，前端没有提示音开关所对应的主动发声代码。 |
| 897 | history 命令包含执行结果 | 不适用 | Shell 的 history 行为由远端 shell 决定，WindTermRust 不实现或改写 shell history。 |
| 898 | 脚本、宏和插件系统进度 | 存在 | 仓库没有插件接口、脚本运行时或宏持久化模型。 |
| 899 | rm 确认时输入 y 被自动换成 Enter | 不存在 | 终端按键逐事件发送，`input::key` 对 y 和 Enter 生成不同字节，没有自动确认逻辑。 |
| 901 | sz 下载文件名乱码 | 不适用 | 仓库没有集成 sz 自动接收流程，Modem 协议 API 只处理协议元数据和显式目标路径。 |
| 904 | 不同编码服务器一方乱码 | 存在 | 每个终端只使用 UTF-8 解码，没有会话级字符集选择或跳板机与目标之间的编码转换。 |
| 905 | 中文界面字体模糊 | 不适用 | 这是平台字体栅格化和 DPI 渲染问题，当前仓库没有可复现的固定字体资源。 |
| 906 | 复制会话要重新填写认证信息 | 存在 | `SessionManager::duplicate` 明确只复制协议和终端尺寸，连接和认证状态不会复制，且仓库没有认证信息共享模型。 |
| 907 | Vim 中 Esc 触发删除选中文本 | 不存在 | 桌面选区只用于本地复制，Esc 由 `input::key` 发送给远端，不调用文件或选区删除操作。 |
| 909 | 把 macOS 配置和主机记录迁移到 Windows | 不存在 | 配置使用跨平台 TOML，`Config::load`、`to_toml` 和 `save_new` 提供显式导入导出，路径字段之外没有平台专属二进制格式。 |
| 910 | Auto Completion 开关 | 不存在 | 当前补全只由本地编辑器的 Tab 触发，没有自动建议服务需要开关。 |
| 911 | 选中复制并用右键粘贴 | 不存在 | `WorkbenchSettings` 提供 `copy_on_select`、`right_paste`、`middle_paste`，桌面事件分别实现选区复制和右键粘贴。 |
| 913 | 退出 screen 后 Vim 滚动显示异常 | 不存在 | 备用屏恢复会保留主屏并触发全屏 dirty，`Terminal` 没有 screen 退出后复用旧备用屏行的路径。 |
| 914 | 保存连接后仍反复要求认证确认 | 存在 | Rust 没有持久化认证状态或跳过认证确认的会话选项，系统 SSH 以批处理方式重新建立连接。 |
| 915 | 修改主密码后仍提示错误 | 不适用 | Rust 没有主密码机制或修改主密码流程。 |
| 916 | 2.4.0 发布下载链接错误 | 不适用 | 这是上游 release/cask 元数据问题，仓库不维护 WindTerm 发行链接。 |
| 918 | 上传同名文件时提示覆盖或跳过 | 不存在 | `ExplorerPanel` 的 `ConflictPolicy` 支持 Fail、Skip、KeepBoth，`TransferTask` 在发布前执行冲突策略。 |
| 919 | Telnet 保活空包被输入为 [J | 不存在 | 连接只编码用户发送的字节，`Telnet::encode` 处理 Telnet 转义，代码没有自动注入 `[J` 或清屏序列的保活线程。 |
