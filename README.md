# WindTermRust

用 Rust 分阶段实现跨平台终端。第一阶段交付三个库和一个离线快照工具，可将标准输入中的 VT 字节流转换成最终屏幕的纯文本或静态 HTML。程序不启动子进程，不连接远端，也不访问串口。

[功能对照与分期](docs/features.md) 按上游公开 README 的 59 个功能条目逐行登记，另列快捷键、性能场景和远期规划。项目仅对照公开功能清单，独立编写实现，通用依赖通过 Cargo 引用。[上游 README](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#license) 说明 WindTerm 部分开源，已发布的源码除第三方目录外采用 Apache-2.0。该说明只描述上游。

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

## 工作区与数据流

| 成员 | 职责 | 测试 |
| --- | --- | --- |
| [windterm-terminal](crates/terminal/src/lib.rs) | 增量解码、光标和模式、主备屏、回滚、逻辑颜色、重绘范围 | [VT 与网格](crates/terminal/tests/vt.rs) |
| [windterm-session](crates/session/src/lib.rs) | 会话 ID、顺序、焦点、生命周期、尺寸和独立终端 | [会话行为](crates/session/tests/sessions.rs) |
| [windterm-config](crates/config/src/lib.rs) | TOML 读写与校验、命名主题、颜色解析、启动配置 | [配置及配色](crates/config/tests/config.rs) |
| [windterm](apps/windterm/src/main.rs) | 离线读取输入、分发到指定会话、导出最终视口 | [命令行集成](apps/windterm/tests/cli.rs) |

`Config::load` 或 `Config::from_toml` 校验完整配置，`create_sessions` 按顺序建立会话。调用 `SessionManager::feed` 传入字节，使用 `Session::terminal` 读取渲染状态。直接使用终端库时，`Terminal::default()` 即可接收 `feed(&[u8])`。终端层不依赖文件格式、UI 或传输层。

### 终端行为

- 使用 `vte` 分解流式 VT 指令，屏幕规则由本项目实现。支持跨块 UTF-8 与转义序列、回车、换行、退格、制表位、DEC 线框、光标移动与保存恢复、插入删除、擦除、区域滚动、延迟换行、备用屏和复位。OSC 只处理 0 和 2 的标题，最长 256 个字符。
- `Screen::rows` 按行提供 `Cell`。库坐标从 0 开始，VT 行列参数从 1 开始。单元格区分单列、双列首格与续格。组合符和常见 Emoji 序列按字素簇存储，单格最多 128 字节。宽度不足两列的窗口跳过双列字符。
- `Style` 保存默认色、索引色或 RGB 和字形属性。`Theme::resolve` 在渲染时处理色板、反色和隐藏。切换配色后重绘即可，无需重放输入。光标支持块状、下划线、竖线以及可见和闪烁状态。
- `take_dirty_rows` 返回并清除待重绘行的左闭右开区间。首次绘制、切屏和尺寸变化触发全屏刷新。外部主题变化由调用方触发全屏刷新。
- 只有主屏全宽全高的正常向上滚动进入有界回滚。缩小高度时优先保留光标可见，改变宽度会截断或补空，裁切处清理残缺的双列字形。当前不重排历史段落。
- 仅实现常用 VT 子集。鼠标跟踪、应用光标和括号粘贴只记录模式，尚无交互输入编码、完整终端型号仿真或 vttest 兼容性结论。

### 会话生命周期

创建和复制得到 `Idle`。调用 `start` 后进入 `Running` 并分配独立屏幕，只有此状态接收字节。`stop` 转入 `Stopped`，保留最后画面供读取。再次启动使用新网格和解析器。`close` 移除会话，关闭选中项时优先选择右侧邻居。管理器内的 ID 单调增长，改名不改变 ID。复制保留协议类型和尺寸，运行内容不会随之复制。

### TOML 配置

| 字段 | 默认值与约束 |
| --- | --- |
| `[terminal]` | `columns = 80`、`rows = 24`、`scrollback = 2000`。行列各为 1 至 1024，回滚为 0 至 100000 行。视口最多 262144 格，连同历史最多 4000000 格 |
| `theme` | 默认 `night`，可选 `day` 或自定义名称 |
| `[themes.名称]` | `base` 选 `night` 或 `day`。可覆盖 `foreground`、`background`、`cursor` 与 16 项 `palette`，颜色格式均为 `"#RRGGBB"` |
| `[[sessions]]` | 省略时使用一个名为 `local` 的 Shell 会话。显式声明时每项需有唯一的 `name` 和 `protocol`。名称区分大小写，限 1 至 80 个字符，无首尾空白及控制字符 |
| `protocol` | `shell`、`ssh`、`sftp`、`telnet`、`tcp`、`tmux`、`serial`。P1 仅作类型标记 |
| `startup` | 默认 `true`，按文件顺序启动并选中第一个启用项。全部关闭时，命令行需显式选择会话 |

文件上限 1 MiB，最多 256 个会话，启动视口合计最多 1048576 格。未知字段、重复名称、无效尺寸和配色会返回错误。错误信息不回显配置原文。`Config::select_theme` 切换当前主题，`Config::to_toml` 可导出配置，`save_new` 写入新文件并拒绝覆盖已有文件。运行中会话的屏幕、临时改名及布局不会自动写回文件。
