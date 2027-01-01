# WindTerm 功能对照与分期

基线为 [kingToolbox/WindTerm 公开 README，固定版本 a8336c1](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#features)。按该版本 Markdown 源文件的行号核对。取功能范围和公开描述，用独立的 Rust 设计实现。上游的示例、界面资源、实现和性能数据均未移入本仓库。

## 分期与完成标准

| 阶段 | 范围 | 验收目标 |
| --- | --- | --- |
| P1 基础库与离线验证 | 工作区、VT 与屏幕、会话状态、TOML、主题、快照工具 | 任意分块解码、跨会话隔离、配置往返、纯文本和 HTML 快照可重复测试 |
| P2 本地交互 | PTY / ConPTY、本地 Shell、基础桌面窗口、键鼠、剪贴板、串口、TCP 与 Telnet | 本地交互、窗口尺寸同步、回环测试、跨平台冒烟测试 |
| P3 远程会话 | SSH、转发、代理、tmux、连接生命周期 | 在受控测试环境验证会话建立、结束、重连和多路复用 |
| P4 文件与传输 | SFTP、SCP、Modem 系列传输、本地和远程文件操作 | 用临时目录验证文件往返、取消、错误清理和进度反馈 |
| P5 工作台 | 多语言、标签、面板、搜索、编辑、会话恢复、外观 | 键鼠操作、布局恢复、搜索定位、主题切换可重复验证 |
| P6 兼容性与性能 | 终端型号差异、扩展、压缩、基准和回归 | 按终端型号记录兼容性，按平台公开可复现实测结果 |

这里的阶段是本项目的计划。表中“完成”限于所列范围，“部分”说明已有可调用的实现，“计划”表示待开发。“保留”仅登记原文位置，不展开内容。

### 桌面、文件与工作台进度

[桌面工作台](../README.md#桌面工作台)默认用 egui 打开。终端绘制直接读取会话屏幕，文件、标签、会话、大纲和对话框由独立控件呈现。文本快照与 HTML 需要显式选项。运行示例与快捷键见 README，验证范围和待完成项见[交接记录](../HANDOFF.md)。

[桌面测试](../apps/windterm/src/gui/tests.rs)、[分组模型](../crates/workbench/src/layout/groups.rs)、[内容导航](../crates/workbench/tests/content.rs)、[旧布局恢复](../crates/workbench/tests/restore.rs)、[日志](../crates/session/tests/logging.rs)和[文件任务测试](../crates/workbench/src/sftp/tests.rs)随工作区测试执行。SFTP 和 Modem 另有可选外部程序互操作测试。未配置相应测试程序时，这些测试会提前返回。

### P6 兼容性与性能

在 `[terminal]` 中设置 `term`，默认值为 `xterm-256color`。型号影响 PTY 的 `TERM`、Telnet 终端类型协商、设备属性应答和颜色处理。[型号实现](../crates/terminal/src/model.rs)共用同一个 VT 解析器。下表的 DA1 列省略起始的 CSI 和末尾的 `c`。

| 型号 | DA1 参数 | SGR 前景色和背景色 | 其他差异 |
| --- | --- | --- | --- |
| `vt100` | `?1;2` | 恢复默认色 | |
| `vt220` | `?62;6` | 恢复默认色 | |
| `vt340` | `?63;6` | 保留 | |
| `vt420` | `?64;6` | 恢复默认色 | 响应 DECRQSS 对 DECSCL 的查询，报告 `64;1` |
| `vt520` | `?65;6` | 保留 | 同一查询报告 `65;1` |
| `xterm`、`xterm-256color` | `?1;2` | 保留 | `xterm-256-colors` 和 `xterm-256colors` 归一为 `xterm-256color` |
| 其他合法名称 | `?1;2` | 保留 | 保留自定义名称，沿用通用解析行为 |

[VT 回归测试](../crates/terminal/tests/vt.rs)覆盖按字节分块、重置与调整尺寸、光标和状态报告、屏幕对齐、压缩行还原及换行编辑。旧版曾在 Linux 80×24 PTY 中运行本机 vttest 20230201，七个具名型号均可显示主菜单并选 0 正常退出。尚未逐页核对 vttest。

#### 解析器基准

[吞吐示例](../crates/terminal/examples/throughput.rs)使用 120×36 视口。ASCII 样本每行含 78 个固定种子生成的可打印字符，混合样本含颜色、中文、Emoji、组合字符及 Powerline 字符。每行以 CRLF 结束。在仓库根目录运行下列命令即可复测。没有 GNU time 时可去掉 `/usr/bin/time -v`，仅测耗时与吞吐。

```sh
cargo build --locked --release -p windterm-terminal --example throughput
for kind in ascii mixed; do
  for history in 0 20000; do
    for run in 1 2 3; do
      /usr/bin/time -v target/release/examples/throughput 1000000 "$history" "$kind"
    done
  done
done
```

Linux x86_64、Intel Xeon Platinum 8321HC、Rust 1.101.0、release 构建。每组运行 3 次，各列取中位数。P50 和 P99 为每批最多 128 行调用 `Terminal::feed` 的耗时。峰值 RSS 取独立示例进程的 `ru_maxrss`，Linux 的 KiB 值除以 1024 得到 MiB。

| 输入 | 回滚行数 | 耗时（秒） | 吞吐（MiB/s） | P50（µs） | P99（µs） | 峰值 RSS（MiB） |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |

这些数据仅覆盖内存中的解析和回滚。渲染、网络传输、按键到显示的延迟和其他平台仍待测量。

## Features 逐项核对

共 59 项，分成 16 项协议与文件、30 项界面、5 项终端、6 项会话和 2 项性能。当前完成 24 项、部分实现 30 项、保留 5 项。每个源条目占一行。

### 协议与文件（[L50–66](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#L50-L66)）

| 行 | 目标能力 | 当前状态和后续验收 |
| --- | --- | --- |
| 51 | SSH v2、Telnet、原始 TCP、串口、本地 Shell | 部分 P2/P3，命令行和工作台支持收发、调整尺寸、关闭与手动重连。SSH 依赖系统客户端，跨平台实机验收待补 |
| 52 | 保留 | P3 |
| 53 | SSH ControlMaster 连接复用 | 部分 P3，`multiplex` 启用系统客户端的连接复用。已核对参数，待验证多会话独立关闭与复用超时 |
| 54 | ProxyCommand 与 ProxyJump | 部分 P3，支持互斥的 `proxy_command` 和多跳 `jump`，已测参数校验与顺序。待验证真实链路中断 |
| 55 | 保留 | P3 |
| 56 | 保留 | P3 |
| 57 | 保留 | P3 |
| 58 | X11 转发 | 部分 P3，`x11` 可启用系统客户端的 `-X`，待验证图形应用与通道关闭 |
| 59 | 本地、远程、动态端口转发 | 部分 P3，支持 `local`、`remote`、`dynamic` 规则并限定回环监听，待实测端口建立、冲突与释放 |
| 60 | XModem、YModem、ZModem | 部分 P4，三种协议均支持单文件收发、进度和取消。已测 TCP 回环、空文件、异常中断和 lrzsz 互操作，串口实机待验 |
| 61 | 内置 SFTP / SCP，上传下载、删除、改名、新建文件与目录 | 部分 P4，工作台调用系统 SFTP 管理远端文件及目录，可选 SCP 传输。已测递归往返，远端编辑仍需跨平台验收 |
| 62 | 本地文件管理，移动、双向复制、删除、改名、新建文件与目录 | 完成 P4，面板支持根目录内移动、复制普通文件、改名、新建和删除文件或空目录。双向传输支持三种同名处理方式 |
| 63 | Windows Cmd、PowerShell 与提升权限运行 | 部分 P2，ConPTY 可指定程序和参数。不同启动方式及提升权限运行待 Windows 实机验证 |
| 64 | Linux Bash、Zsh、PowerShell Core 等 | 部分 P2，Linux PTY 已验证程序参数、输入、尺寸和退出，其他 Shell 需分别验证 |
| 65 | macOS Bash、Zsh、PowerShell Core 等 | 部分 P2，接入通用 PTY，待 macOS 实机冒烟测试 |
| 66 | tmux 集成 | 部分 P3，已在 Linux 上通过 tmux 3.4 验证创建、分离和重新附加同一命名会话。工作台分屏与 tmux 窗格尚未同步 |

### GUI（[L67–97](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#L67-L97)）

| 行 | 目标能力 | 当前状态和后续验收 |
| --- | --- | --- |
| 68 | Windows、macOS、Linux | egui 桌面为默认入口，平台验收分开记录 |
| 69 | 多语言 | 部分，中英切换，部分状态、工具提示和对话框仍为英文 |
| 70 | Unicode | 部分，延续 VT 字素、宽度和组合字符处理，未固定 Unicode 13 |
| 71 | 会话管理 | 分组、过滤、双击新建实例、编辑、重命名和复制，分组拖放待完善 |
| 72 | 补全 | 部分，本地行编辑匹配配置片段 |
| 73 | 自由编辑 | 部分，本地行编辑 |
| 74 | 专注模式 | 视图菜单隐藏和恢复工具面板 |
| 75 | 同步输入 | 选择目标、启动与停止，状态栏显示目标数 |
| 76 | 保留 | P5 |
| 77 | 命令面板 | Ctrl+Shift+P，筛选、方向键选择、确认或取消 |
| 78 | 发送器 | 目标、行尾及发送预览 |
| 79 | 已打开会话 | 独立实例列表，支持切换、关闭、同步和重连 |
| 80 | 独立 Shell | 底部 Shell 隐藏时继续运行 |
| 81 | 快捷命令 | 配置分组、图标、标题和内容，与功能键动作独立 |
| 82 | 粘贴预览 | 多行、制表符和多目标发送先预览，支持括号粘贴 |
| 83 | 输入模式 | 部分，Shift+Enter 切换本地行编辑，Vim 键位待完善 |
| 84 | 分屏与导航 | 分组、折叠、时间戳、行号、大纲和历史定位 |
| 85 | Powerline | 部分，依赖平台可用字体 |
| 86 | 终端色板 | 可按配置指定色板 |
| 87 | 搜索 | 当前及跨标签查找，预览和定位 |
| 88 | 配对符号 | 复用跨行匹配和自定义分隔符 |
| 89 | 界面主题 | 独立深浅色与字号 |
| 90 | 标签颜色 | 预设色、清除与恢复 |
| 91 | 标签查找 | 部分，已打开会话按组和实例号区分 |
| 92 | 关闭右侧 | 仅当前组，文件任务进行中需确认 |
| 93 | 透明度 | 部分，依赖窗口合成支持 |
| 94 | 剪贴板 | 系统复制粘贴、选中复制、右键和中键偏好 |
| 95 | 外部检索 | 显式预览和确认 |
| 96 | 隐藏指针 | 终端输入时隐藏，移动时恢复 |
| 97 | 遮屏 | 暂停前台输入，后台继续接收 |

### 终端（[L98–103](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#L98-L103)）

| 行 | 目标能力 | 当前状态和后续验收 |
| --- | --- | --- |
| 99 | VT100、VT220、VT340、VT420、VT520、xterm、xterm-256-colors | 部分 P6，已按[型号](#p6-兼容性与性能)区分设备应答和配色，控制序列共用解析器，各型号专属行为尚未逐项核对 |
| 100 | Unicode、Emoji、真彩色、鼠标协议 | 部分 P2/P6，已测宽字符、Emoji、真彩色、鼠标编码和混合文本压缩还原，字体与协议组合待实机验证 |
| 101 | 自动换行模式 | 完成 P1，验证右边界延迟换行、关闭换行和宽字符 |
| 102 | 自定义协议和终端类型 | 部分 P6，`custom` 通过 PTY 启动指定程序并传递参数，合法自定义终端名沿用通用解析器。尚无协议插件接口 |
| 103 | vttest 兼容性，原文单列 Tektronix 4014 例外 | 部分 P6，七个型号已验证 vttest 主菜单启动与退出。逐页验收和 Tektronix 4014 均未覆盖 |

### 会话（[L104–110](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#L104-L110)）

| 行 | 目标能力 | 当前状态和后续验收 |
| --- | --- | --- |
| 105 | HTTP 与 SOCKS5 代理 | 部分 P3，TCP 与 Telnet 支持 HTTP CONNECT 和 SOCKS5。[回环测试](../crates/protocol/tests/routing.rs)覆盖首包保留和截断应答，超时场景待补 |
| 106 | 跳板机代理 | 部分 P3，使用系统 OpenSSH 的多跳链路，已测参数生成，待验证各段故障与关闭 |
| 107 | 手动与自动会话日志 | 完成 P5，工作台手动启停，实时通道可配置自动记录，按大小和保留段数轮换 |
| 108 | 重命名、复制会话 | 完成 P1，稳定 ID、重名校验、复制设置与运行状态隔离 |
| 109 | 重启恢复上次的会话和布局 | 完成 P5，配置布局文件后按名称恢复标签、分屏树、比例和焦点，覆盖中断、缺失和损坏回退 |
| 110 | 启动时选择一个或多个会话 | 完成 P5，`choose_sessions` 启用连接前的多选界面，默认仍按启动项或已存布局打开标签 |

### 性能（[L111–113](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#L111-L113)）

| 行 | 目标能力 | 当前状态和后续验收 |
| --- | --- | --- |
| 112 | 动态内存压缩 | 完成 P6，连续同样式、列宽与字节长度的单元按段存储。回滚行按成本决定是否压缩，按需展开，纯文本搜索可直接读取压缩行 |
| 113 | 高吞吐、低内存、低延迟 | 部分 P6，已有 [Linux 百万行基准](#解析器基准)，覆盖两种输入、两档回滚、吞吐、峰值内存和分位耗时。跨平台和端到端数据待补 |

## Features 之外的公开项目

- [性能场景 L115–345](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#L115-L345) 涵盖约 5 GB 单文件与 4,400 个小文件的 SFTP 双向传输，Windows/Linux 的随机文本、百万至千万行连续输出、不同回滚上限和延迟。本阶段已测 Linux 百万行解析，大文件、多小文件、千万行和跨平台比较仍待验证。上游数据仅作场景参考。
- [快捷键入口 L346–348](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#L346-L348) 在 P2/P5 规划快捷键映射与冲突检测。README 只给了外部索引。
- [v2.7 规划 L360–368](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#L360-L368) 已有命名 tmux 会话、命令片段补全及跨标签搜索。L362、L365 仅保留索引。重复项以 Features 为准。
- [2.x 及远期方向 L370–390](https://github.com/kingToolbox/WindTerm/blob/a8336c1d1e3dd1a981500dae8ef9eb42066de95f/README.md#L370-L390) 包括外部工具、Mosh、Rlogin、自动补全、聊天模式、日志查看器、FTP/FTPS、脚本、宏、插件、触发器、事件、通知及机器学习辅助自动化。分别随 P3 至 P6 评估。发布节奏和远期设想不计入上述 59 项。
