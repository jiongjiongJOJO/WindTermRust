# WindTermRust

用 Rust 分阶段实现跨平台终端。默认从标准输入读取 VT 字节流，导出纯文本或静态 HTML 快照。交互模式支持单会话终端和多会话工作台，可浏览文件、传输文件、搜索回滚内容、记录输出并恢复布局。

[功能对照与分期](docs/features.md) 按上游公开 README 的 59 个功能条目逐行登记，另列快捷键、性能场景和远期规划。项目仅对照公开功能清单，独立编写实现，通用依赖通过 Cargo 引用。[上游 README](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#license) 说明 WindTerm 部分开源，已发布的源码除第三方目录外采用 Apache-2.0。该说明只描述上游。

[平台构建与发布说明](docs/release.md) 记录 Linux、macOS（含 Apple Silicon）和 Windows 的多架构构建矩阵、打包清单与发布步骤。

## 快速验证

需要 Rust 1.85 或以上版本和 Cargo。格式检查和静态检查分别需要 rustfmt、Clippy。以下示例适用于 Bash 或 Zsh。

```sh
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check

printf 'ready\r\n\033[32m你好\033[0m\033[2;7HOK' | cargo run --quiet --locked -p windterm
```

预期输出中，两个汉字共占四列，`OK` 从第七列开始。

```text
ready
你好  OK
```

用[示例配置](examples/windterm.toml)生成彩色预览。

```sh
printf '\033[1;36mWindTermRust\033[0m\r\n\033[38;2;255;175;95m终端预览\033[0m' \
  | cargo run --quiet --locked -p windterm -- --config examples/windterm.toml --html > target/preview.html
```

工具读到 EOF 后生成一次快照。普通输出保留前导空白与中间空行，省略每行末尾的空格及底部空行。HTML 输出保留整张网格、配色、字形属性和当前可见光标，不包含脚本或外部资源。两种输出都不含回滚历史。传入 `--session monitor` 可显式启用示例中的第二个内存会话。省略 `--config` 时使用内置默认值。

## 交互终端

在终端中运行第一条命令即可打开本地 Shell。第二条显式选择[六种通道示例](examples/live.toml)中的 TCP 会话，需要本机先有对应服务。按 `Ctrl+]` 断开，或正常退出子进程。

```sh
cargo run --locked -p windterm -- --connect
cargo run --locked -p windterm -- --config examples/live.toml --session stream --connect
```

交互模式需要标准输入和输出均为终端，与 `--html` 互斥。省略 `--session` 时只打开第一个启用项。显式选择可打开 `startup = false` 的会话。仅使用可信配置，Shell 会按配置启动本地程序。外层终端决定实时行列数，VT 屏幕按主题重绘，结束后恢复外层终端。

### 工作台

用 `--gui` 打开多会话工作台。它使用当前终端作为跨平台渲染适配器，左侧显示会话树，顶栏显示标签，终端区域继续使用同一套 VT 屏幕。启动配置中所有 `startup = true` 的会话会建立独立标签，通道失败时保留可读的离线会话状态。

```sh
cargo run --locked -p windterm -- --config examples/live.toml --gui
```

工作台快捷键包括 `Ctrl+Tab` 切换标签、`Ctrl+S` 将另一个标签放入分屏、`Ctrl+W` 关闭当前标签、`Ctrl+]` 退出。核心状态位于 [`windterm-workbench`](crates/workbench/src/lib.rs)，桌面渲染器只负责输入、重绘和会话轮询。此阶段没有加入窗口工具包，因此 `--gui` 是终端桌面适配器，原生窗口后端仍待平台验收。

### 快捷栏与回滚

用两个本地标签试用分屏、搜索和布局恢复。

```sh
cargo run --locked -p windterm -- --gui --config examples/workbench.toml
```

点击快捷栏或按对应功能键。按 `[workbench].quick_bar` 中的顺序绑定 F1 至 F12，最多 12 项，不可重复。空数组禁用快捷栏按钮。可用操作和默认顺序见下表。

| 默认按键 | 配置项 | 行为 |
| --- | --- | --- |
| F1 或 Ctrl+F | `search` | 搜索当前屏幕和回滚中的可见文字，逐行区分大小写，最多预览 4096 处匹配。上下键切换，Enter 展开所在区段并定位，Esc 取消 |
| F2 | `outline` | 按空行、标题和常见命令提示符划分区段。上下键选择，空格切换折叠，左右键收起或展开，Enter 跳转 |
| F3 | `fold` | 切换定位区段或视口中首个可折叠区段。标题后的行数显示为 `[+N]` |
| F4 | `timestamps` | 切换当前会话的 UTC 行时间，取该行首次写入时间。配置 `timestamps = true` 可默认开启 |
| F5 | `log` | 开始或停止记录当前会话。录制中显示 `[REC]` |
| F6 / F7 | `next-tab` / `next-pane` | 切换标签或分屏焦点，也可以点击标签或分屏 |
| F8 或 Ctrl+S / Alt+S | `split` / `split-horizontal` | 把未显示的标签放到右侧或下方。Alt+- 和 Alt+= 调整分隔位置，窗口过小时只显示焦点分屏 |
| Ctrl+E / Ctrl+W / Esc | `files` / `close-tab` / `follow` | 打开文件面板、关闭标签或返回实时输出 |

在分屏内滚轮滚动，或按 Shift+PageUp、Shift+PageDown 翻页。每个标签独立保留滚动位置。搜索和折叠仅改变显示。工作台收到终端的括号粘贴事件后显示预览，支持上下键、翻页键、Home 和 End。Enter 确认一次，Esc 取消。保留换行和制表符，过滤其余控制字符，最大 1 MiB。外层终端需支持括号粘贴。

### 日志与布局恢复

参见 [工作台示例](examples/workbench.toml)。相对路径以配置文件所在目录为基准。无配置文件时手动日志写入当前目录下的 `windterm-logs`。

- `[logging]` 中的 `automatic` 默认关闭，开启后用于 `--gui` 和 `--connect` 的实时通道。每次开始在 `directory` 中创建独立子目录，按编号写入 UTF-8 文本。只记录接收流中可见的输出字符、制表符和换行，包含对端显示的回显。隐藏文字、控制序列和本地按键事件不写入。每段最多 `max_bytes` 字节（4 至 1073741824，默认 4194304），每次录制保留最近 `keep_files` 段（1 至 64，默认 5）。
- `[workbench]` 中指定独立的 `layout_file` 后，工作台启动和布局变化时原子保存标签顺序、分屏方向、比例和焦点。下次按会话名重建，重新打开通道。配置顺序可改变，启动项集合改变或文件缺失时使用当前启动项。文件损坏时保留原文件并停用本次写回。移走布局文件即可恢复初始布局。屏幕、回滚和临时对话框不持久化。
- 离线快照始终不读写布局或会话日志。

#### 资源管理器

在 `--gui` 中按 `Ctrl+E` 打开当前标签的文件面板。本地根目录为启动工作台时的工作目录。配置了目标的 `sftp` 标签会通过系统 `sftp` 客户端另外读取远端初始目录 `.`，其他标签只显示本地列表。面板和交互终端各自维护当前目录。

| 按键 | 操作 |
| --- | --- |
| `Tab` | 切换本地和远端。窄屏只显示当前侧 |
| `↑`、`↓`、`Home`、`End` | 移动选择 |
| `Enter`、`Backspace` | 进入目录、返回上级，最多返回初始目录 |
| `r` | 刷新列表 |
| `c` | 将选中的普通文件复制到另一侧当前目录，保留同名目标 |
| `x` | 取消列表请求或尚未开始发布的传输 |
| `Esc`、`Ctrl+E` | 隐藏面板，后台任务继续运行 |

每个标签同时执行一个操作。下载按本地临时文件长度显示进度，长时间上传约每三秒另查一次远端临时文件大小。传输结束核对字节数，再以原文件名发布并刷新目标列表。上传依赖服务端支持硬链接，无法建立时会停止发布。取消或失败时清理临时文件，远端断连可能导致清理失败，面板会提示。列表按 OpenSSH 长格式解析，限 8 MiB，目录与符号链接不参与传输。

Unix 测试默认使用隔离的本地程序。另可设置 `WINDTERM_TEST_SFTP_SERVER` 为本机 `sftp-server` 可执行文件的绝对路径，运行 `cargo test --locked -p windterm-workbench openssh_local_round_trip` 验证 OpenSSH 在两个临时目录之间的文件往返。


工作台的本地文件浏览器把操作限制在选定根目录内，支持列出、进入目录、新建文件或目录、复制、改名和删除空目录。远端部分提供经过校验的 OpenSSH SFTP 批处理命令描述，认证和进程生命周期仍由调用方管理，工作台不会接收或保存凭据。

| `protocol` | `connection` 字段 | 实现和范围 |
| --- | --- | --- |
| `shell` | 可省略，或指定 `program` 可执行文件 | `portable-pty` 提供 PTY / ConPTY，支持输入、尺寸同步和退出状态 |
| `ssh` | `host`，可选 `port` | 系统 OpenSSH 的 `ssh` 交互终端，申请远端 PTY |
| `sftp` | `host`，可选 `port` | 系统 OpenSSH 的 `sftp` 命令行，支持交互式文件操作。工作台提供根目录受限的本地浏览器和无凭据 SFTP 批处理命令描述 |
| `telnet` | `host`，`port` 默认 23 | 增量解析 IAC 和子协商，响应 BINARY、ECHO、SGA、TTYPE 与 NAWS。区分 NVT 与二进制模式 |
| `tcp` | `host` 和 `port` | 原始双向字节流，地址解析后连接总超时 10 秒 |
| `serial` | `device`，`baud_rate` 默认 115200 | 按设备路径或端口名打开，8N1，无流控 |

`host` 接受裸 IP 地址、主机名或简单别名。SSH 和 SFTP 需要对应的系统客户端已能在严格主机校验及批处理模式下连接目标。省略端口时沿用系统客户端设置。目标和程序作为独立参数传递，错误提示不包含目标及底层进程输出。通道打开表示本地客户端已启动，远端建立失败会通过客户端退出状态报告。

### 验证范围

自动测试在本机完成，TCP 和 Telnet 使用随机回环端口，Unix 上用真实 PTY 验证交互、窗口同步、退出、连续大块回显和虚拟串口重开。OpenSSH 参数构造测试不需要服务端。Linux 已另用隔离的回环服务验证 SSH 输入与远端窗口变化，以及 SFTP 在临时目录中上传、改名、下载、逐字节比对和删除。Windows 和 macOS 已交叉编译检查，仍需平台实机验证。物理串口和桌面窗口尚未验收。

## 工作区与数据流

| 成员 | 职责 | 测试 |
| --- | --- | --- |
| [windterm-terminal](crates/terminal/src/lib.rs) | 增量解码、光标和模式、主备屏、回滚、逻辑颜色、重绘范围 | [VT 与网格](crates/terminal/tests/vt.rs) |
| [windterm-protocol](crates/protocol/src/lib.rs) | 通道打开、收发、尺寸同步、Telnet 协商和进程管理 | [通道测试](crates/protocol/tests/channels.rs) |
| [windterm-session](crates/session/src/lib.rs) | 会话 ID、顺序、焦点、生命周期、尺寸和独立终端 | [会话行为](crates/session/tests/sessions.rs)、[连接生命周期](crates/session/tests/live.rs) |
| [windterm-config](crates/config/src/lib.rs) | TOML 读写与校验、命名主题、颜色解析、启动配置 | [配置及配色](crates/config/tests/config.rs) |
| [windterm-workbench](crates/workbench/src/lib.rs) | 标签、分屏、会话树、快速连接、资源管理器和 SFTP 传输任务 | [工作台行为](crates/workbench/tests/workbench.rs)、[SFTP 测试](crates/workbench/src/sftp/tests.rs) |
| [windterm](apps/windterm/src/main.rs) | 快照导出、交互式输入、工作台适配器与增量绘制 | [离线命令行](apps/windterm/tests/cli.rs)、[嵌套 PTY](apps/windterm/tests/live.rs) |

`Config::load` 或 `Config::from_toml` 校验完整配置，`create_sessions` 按顺序建立会话。调用 `SessionManager::feed` 传入字节，使用 `Session::terminal` 读取渲染状态。直接使用终端库时，`Terminal::default()` 即可接收 `feed(&[u8])`。终端层不依赖文件格式、UI 或传输层。

### 终端行为

- 使用 `vte` 分解流式 VT 指令，屏幕规则由本项目实现。支持跨块 UTF-8 与转义序列、回车、换行、退格、制表位、DEC 线框、光标移动与保存恢复、插入删除、擦除、区域滚动、延迟换行、备用屏和复位。OSC 只处理 0 和 2 的标题，最长 256 个字符。
- `Screen::rows` 按行提供 `Cell`。库坐标从 0 开始，VT 行列参数从 1 开始。单元格区分单列、双列首格与续格。组合符和常见 Emoji 序列按字素簇存储，单格最多 128 字节。宽度不足两列的窗口跳过双列字符。
- `Style` 保存默认色、索引色或 RGB 和字形属性。`Theme::resolve` 在渲染时处理色板、反色和隐藏。切换配色后重绘即可，无需重放输入。光标支持块状、下划线、竖线以及可见和闪烁状态。
- `take_dirty_rows` 返回并清除待重绘行的左闭右开区间。首次绘制、切屏和尺寸变化触发全屏刷新。外部主题变化由调用方触发全屏刷新。
- 只有主屏全宽全高的正常向上滚动进入有界回滚。缩小高度时优先保留光标可见，改变宽度会截断或补空，裁切处清理残缺的双列字形。当前不重排历史段落。
- 交互命令行按当前模式编码方向键、功能键、鼠标点击与移动、括号粘贴。仅实现常用 VT 子集，尚无完整终端型号仿真或 vttest 兼容性结论。

### 会话生命周期

创建和复制得到 `Idle`。调用 `start` 后进入 `Running` 并分配独立屏幕，只有此状态接收字节。`stop` 转入 `Stopped`，保留最后画面供读取。再次启动使用新网格和解析器。`close` 移除会话，关闭选中项时优先选择右侧邻居。管理器内的 ID 单调增长，改名不改变 ID。复制保留协议类型和尺寸，运行内容不会随之复制。

实时会话可用 `Config::create_profiles` 建立空闲列表，再用 `SessionProfile::endpoint` 构造目标。调用 `SessionManager::connect` 打开匹配的通道，`send` 发送输入，`poll` 消费一次读取并分发到对应的 VT 屏幕，`resize` 同步尺寸。PTY 写入按顺序排队，队列满时返回 `Busy`，可继续轮询后重试。EOF 或通道错误会停止会话，`stop`、`close` 和释放管理器也会释放通道。再次连接会重新创建解析器。复制会话只保留类型和尺寸。

### TOML 配置

| 字段 | 默认值与约束 |
| --- | --- |
| `[terminal]` | `columns = 80`、`rows = 24`、`scrollback = 2000`。行列各为 1 至 1024，回滚为 0 至 100000 行。视口最多 262144 格，连同历史最多 4000000 格 |
| `theme` | 默认 `night`，可选 `day` 或自定义名称 |
| `[themes.名称]` | `base` 选 `night` 或 `day`。可覆盖 `foreground`、`background`、`cursor` 与 16 项 `palette`，颜色格式均为 `"#RRGGBB"` |
| `[[sessions]]` | 省略时使用一个名为 `local` 的 Shell 会话。显式声明时每项需有唯一的 `name` 和 `protocol`。名称区分大小写，限 1 至 80 个字符，无首尾空白及控制字符 |
| `protocol` | `shell`、`ssh`、`sftp`、`telnet`、`tcp`、`tmux`、`serial`。其中 `tmux` 目前仅作类型标记 |
| `connection` | 按上表填写。离线模式可以省略，提供时校验字段与协议是否匹配 |
| `startup` | 默认 `true`，离线模式按顺序启动内存会话，交互模式只连接选中项。全部关闭时需显式选择会话 |

文件上限 1 MiB，最多 256 个会话，启动视口合计最多 1048576 格。未知字段、重复名称、无效尺寸和配色会返回错误。错误信息不回显配置原文。`Config::select_theme` 切换当前主题，`Config::to_toml` 可导出配置，`save_new` 写入新文件并拒绝覆盖已有文件。运行中会话的屏幕、临时改名及布局不会自动写回文件。
