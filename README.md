# WindTermRust

WindTermRust 是基于 Rust、eframe 和 egui 的跨平台桌面终端。直接运行即打开工作台和本地 Shell。文件面板在左，独立标签组和终端在中间，会话树与大纲在右，底部是发送器、传输、独立 Shell、已打开会话、快捷命令和状态栏。

[功能对照与分期](docs/features.md) 按上游公开 README 的 59 个功能条目逐行登记，另列快捷键、性能场景和远期规划。项目仅对照公开功能清单，独立编写实现，通用依赖通过 Cargo 引用。[上游 README](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#license) 说明 WindTerm 部分开源，已发布的源码除第三方目录外采用 Apache-2.0。该说明只描述上游。

[平台构建与发布说明](docs/release.md) 记录 Linux、macOS（含 Apple Silicon）和 Windows 的多架构构建矩阵、打包清单与发布步骤。

## 快速验证

需要 Rust 1.85 或以上版本和 Cargo。格式检查和静态检查分别需要 rustfmt、Clippy。以下示例适用于 Bash 或 Zsh。

```sh
cargo run --locked -p windterm
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check

printf 'ready\r\n\033[32m你好\033[0m\033[2;7HOK' | cargo run --quiet --locked -p windterm -- --snapshot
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

## 桌面工作台

```sh
cargo run --locked -p windterm
cargo run --locked -p windterm -- --config examples/workbench.toml
cargo run --locked -p windterm -- --config examples/live.toml --session stream
```

无参数、`--window` 和 `--gui` 进入同一个窗口。原单会话控制台和字符工作台已移除。`--session NAME` 仅打开指定配置，跳过布局恢复。系统默认 Shell 使用 PTY 或 ConPTY。选择配置会按对应协议实际连接，连接失败时在标签下方显示状态，可用刷新按钮重连。仅做离线转换时请指定 `--snapshot` 或 `--html`，两者都从标准输入读取 VT 数据，不打开通道。

![中文深色工作台，使用合成回放](docs/screenshots/gui-dark.png)

[浅色工作台](docs/screenshots/gui-light.png) · [上二下一分屏](docs/screenshots/gui-three.png) · [命令面板](docs/screenshots/gui-commands.png)

在 Linux 或 macOS 上可用 `cargo run --locked -p windterm -- --config examples/gui-demo.toml` 查看合成回放。示例只打印演示内容，不会执行画面里的测试命令。

### 常用操作

| 操作 | 入口 |
| --- | --- |
| 新建本地 Shell 或会话配置 | `Ctrl+Shift+T` 或 `Ctrl+Shift+N`，macOS 使用 Command 代替 Ctrl |
| 切换及关闭 | `Ctrl+Tab`、`Ctrl+Shift+W`。关闭最后一个标签显示欢迎页 |
| 分屏与合并 | `Ctrl+Shift+D` 向右、`Ctrl+Shift+E` 向下。也可拖动标签到目标窗格四边或标签栏，拖动分隔条调整比例。用窗口菜单合并 |
| 命令面板、偏好设置 | `Ctrl+Shift+P`、`Ctrl+,`。F1 至 F12 按 `workbench.quick_bar` 顺序绑定动作 |
| 搜索和回滚 | `Ctrl+Shift+F` 查找当前会话、`Ctrl+Shift+G` 跨标签查找。滚轮、Shift 加翻页键、大纲和查找预览可定位历史行 |
| 复制与粘贴 | 拖选后复制，无选区时 Ctrl+C 发送中断。使用系统粘贴快捷键，多行、制表符或多目标先预览 |
| 编辑与发送 | `Shift+Enter` 切换本地行编辑。发送器可选行尾。已打开会话中选择同步目标，状态栏可停止同步 |
| 保存布局 | `Ctrl+Shift+S` 或退出窗口。视图菜单可恢复关闭的面板，专注模式保留停靠尺寸 |

### 配置、日志与布局

默认配置在 Linux 的 `$XDG_CONFIG_HOME/WindTermRust/settings.toml`（未设置时使用 `~/.config`）、macOS 的 `~/Library/Application Support/WindTermRust/settings.toml` 或 Windows 的 `%APPDATA%\WindTermRust\settings.toml`。可用 `--config FILE` 指定另一份配置。应用或保存会校验并重写 TOML，注释和原有格式不会保留。文件被外部修改时保存失败，避免覆盖。旧配置无需新字段即可读取。

- `[workbench]` 中 `light_ui` 控制界面主题，`ui_size` 与 `font_size` 分别控制控件和终端字号。`line_numbers`、`timestamps`、`copy_on_select`、`right_paste`、`middle_paste`、`hide_pointer` 控制显示与输入。`language` 可用 `en` 或 `zh`。部分状态与提示仍使用英文。
- `[[workbench.commands]]` 支持 `group`、`icon`、`label`、`text`。点击后预览目标与文本，确认才发送。该列表与功能键动作分开保存。
- `[[sessions]]` 可选 `id`、`group`、`theme`。配置与运行实例分离，双击同一配置可以新建独立连接。编辑保存后，原有连接继续使用打开时的设置。
- 默认在配置文件旁保存 `*.layout.v2.toml`。已配置 `workbench.layout_file` 时，在该路径后追加 `.v2.toml`，仅在新文件不存在时尝试迁移旧布局，原文件保留。布局只保存标签引用、标题、颜色、分组、焦点和停靠信息。缺失配置跳过并提示，未设自动启动的配置恢复为断开状态。设置 `choose_sessions = true` 从欢迎页开始。
- `[logging]` 的 `automatic` 默认关闭，启用后向 `directory` 保存分段记录。可在会话菜单中手动切换。

### 文件与传输

左侧从进程启动目录开始。双击进入目录，使用返回、上级、刷新或路径栏导航。右键可复制路径、改名或确认删除，Ctrl 点击标记多项。连接支持的 SSH 或 SFTP 会话后，点远程按钮开始枚举。传输前选择 SFTP 或 SCP 及重名处理方式，底部传输页显示各实例的进度，可取消或重试。每个实例同时处理一项文件任务。外部服务互操作和平台差异见[验收记录](HANDOFF.md)。

批处理保留 `--modem x|y|z send|receive FILE`，仅适用 TCP 或串口。XModem 接收可附加 `--size BYTES`。

### 协议

| `protocol` | `connection` 字段 | 实现和范围 |
| --- | --- | --- |
| `shell` | 可省略，或指定 `program` 可执行文件 | `portable-pty` 提供 PTY / ConPTY，支持输入、尺寸同步和退出状态 |
| `ssh` | `host`，可选 `port` | 系统 OpenSSH 的 `ssh` 交互终端，申请远端 PTY |
| `sftp` | `host`，可选 `port` | 系统 OpenSSH 的 `sftp` 命令行，支持交互式文件操作。工作台提供根目录受限的本地浏览器和无凭据 SFTP 批处理命令描述 |
| `telnet` | `host`，`port` 默认 23 | 增量解析 IAC 和子协商，响应 BINARY、ECHO、SGA、TTYPE 与 NAWS。区分 NVT 与二进制模式 |
| `tcp` | `host` 和 `port` | 原始双向字节流，地址解析后连接总超时 10 秒 |
| `serial` | `device`，`baud_rate` 默认 115200 | 按设备路径或端口名打开，8N1，无流控 |

`host` 接受裸 IP 地址、主机名或简单别名。SSH 和 SFTP 需要对应的系统客户端已能在严格主机校验及批处理模式下连接目标。省略端口时沿用系统客户端设置。目标和程序作为独立参数传递，错误提示不包含目标及底层进程输出。通道打开表示本地客户端已启动，远端建立失败会通过客户端退出状态报告。

## 工作区与数据流

| 成员 | 职责 | 测试 |
| --- | --- | --- |
| [windterm-terminal](crates/terminal/src/lib.rs) | 增量解码、光标和模式、主备屏、回滚、逻辑颜色、重绘范围 | [VT 与网格](crates/terminal/tests/vt.rs) |
| [windterm-protocol](crates/protocol/src/lib.rs) | 通道打开、收发、尺寸同步、Telnet 协商和进程管理 | [通道测试](crates/protocol/tests/channels.rs) |
| [windterm-session](crates/session/src/lib.rs) | 会话 ID、顺序、焦点、生命周期、尺寸和独立终端 | [会话行为](crates/session/tests/sessions.rs)、[连接生命周期](crates/session/tests/live.rs) |
| [windterm-config](crates/config/src/lib.rs) | TOML 读写与校验、命名主题、颜色解析、启动配置 | [配置及配色](crates/config/tests/config.rs) |
| [windterm-workbench](crates/workbench/src/lib.rs) | 标签、分屏、会话树、快速连接、资源管理器和 SFTP 传输任务 | [工作台行为](crates/workbench/tests/workbench.rs)、[SFTP 测试](crates/workbench/src/sftp/tests.rs) |
| [windterm](apps/windterm/src/main.rs) | 快照导出、交互式输入、工作台适配器与增量绘制 | [离线命令行](apps/windterm/tests/cli.rs)、[桌面交互](apps/windterm/src/gui/tests.rs) |

`Config::load` 或 `Config::from_toml` 校验完整配置，`create_sessions` 按顺序建立会话。调用 `SessionManager::feed` 传入字节，使用 `Session::terminal` 读取渲染状态。直接使用终端库时，`Terminal::default()` 即可接收 `feed(&[u8])`。终端层不依赖文件格式、UI 或传输层。

### 终端行为

- 使用 `vte` 分解流式 VT 指令，屏幕规则由本项目实现。支持跨块 UTF-8 与转义序列、回车、换行、退格、制表位、DEC 线框、光标移动与保存恢复、插入删除、擦除、区域滚动、延迟换行、备用屏和复位。OSC 只处理 0 和 2 的标题，最长 256 个字符。
- `Screen::rows` 按行提供 `Cell`。库坐标从 0 开始，VT 行列参数从 1 开始。单元格区分单列、双列首格与续格。组合符和常见 Emoji 序列按字素簇存储，单格最多 128 字节。宽度不足两列的窗口跳过双列字符。
- `Style` 保存默认色、索引色或 RGB 和字形属性。`Theme::resolve` 在渲染时处理色板、反色和隐藏。切换配色后重绘即可，无需重放输入。光标支持块状、下划线、竖线以及可见和闪烁状态。
- `take_dirty_rows` 返回并清除待重绘行的左闭右开区间。首次绘制、切屏和尺寸变化触发全屏刷新。外部主题变化由调用方触发全屏刷新。
- 只有主屏全宽全高的正常向上滚动进入有界回滚。缩小高度时优先保留光标可见，改变宽度会截断或补空，裁切处清理残缺的双列字形。当前不重排历史段落。
- 桌面终端按当前模式编码方向键、功能键、鼠标点击与移动、括号粘贴。仅实现常用 VT 子集，尚无完整终端型号仿真或 vttest 兼容性结论。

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
| `protocol` | `shell`、`ssh`、`sftp`、`telnet`、`tcp`、`tmux`、`serial`。另支持 `custom` 自定义进程 |
| `connection` | 按上表填写。离线模式可以省略，提供时校验字段与协议是否匹配 |
| `startup` | 默认 `true`，离线模式按顺序启动内存会话，未恢复布局时桌面按配置启动。全部关闭时显示欢迎页 |

文件上限 1 MiB，最多 256 个会话，启动视口合计最多 1048576 格。未知字段、重复名称、无效尺寸和配色会返回错误。错误信息不回显配置原文。`Config::select_theme` 切换当前主题，`Config::to_toml` 可导出配置，`save_new` 写入新文件并拒绝覆盖已有文件。运行中会话的屏幕、临时改名及布局不会自动写回文件。
