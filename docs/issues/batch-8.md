# WindTerm 开放 issue 核查 · 第 8 批

按编号升序排列开放 issue，取第 **2150–2456 条**，共 **307 条**，原编号从 **#3019** 到 **#3743**。对照 WindTermRust `a42cdcf`，其中 **存在 118 条**、**不存在 70 条**、**不适用 119 条**。

## 范围与判定

- 2027-01-01（UTC）从 [GitHub REST API 首页](https://api.github.com/repos/kingToolbox/WindTerm/issues?state=open&sort=created&direction=asc&per_page=100&page=1) 开始，每页 100 条，沿响应头的 `rel="next"` 游标取完 25 页。核对 2461 条记录的原编号严格递增且无重复，排除 5 个 PR（#2823、#2959、#3558、#3646、#3718）后得到 2456 条开放 issue。第 2149 条是 #3018，下一条为本批起点。按原帖分别计数，重复反馈保留，编号空缺不补齐。
- **存在**表示当前实现仍有对应问题或缺少所需能力。多项诉求中至少一项明确缺失时，依据指出具体缺口。**不存在**表示相应行为已有实现，或对照源码和列明的测试未发现同一故障机制。**不适用**涵盖上游特有流程、非产品议题，以及条件不足、无法建立可靠对应的报告。
- 标题用中文概述，个别仅保留可公开的功能范围。原编号链接到上游，依据链接到本仓库的源码或测试。区分单会话 `--connect`、终端工作台 `--gui` 和原生窗口 `--window`。发行包类需求只核查仓库提供的产物和发布流程，不推断其他架构的编译结果。

## 本机验证范围

在 Linux x86_64 上运行 `cargo test --workspace --locked --offline`，再加上 `--features native` 重跑，两次均通过 113 项。未配置外部互操作工具的可选测试会提前返回。另做以下定向检查。

- 用普通字符夹住控制序列，输入快照工具检查可见结果。OSC 104、133、3008、9 和 7501 分别使用 BEL、ST 结束，并测试了几种私有 CSI。OSC 66 额外检查了序列内的可见文字。
- 在 80×24 伪终端中采集 Vim、less 和 whiptail 的输出，交由本项目解析。翻页使用 1000 行 JSON 文本，另向快照工具连续输入一万行。仅验证给定样本。
- 在 `--gui` 中分别改变窗口宽度和高度并核对子进程收到的行列数。回滚设为 10000 行，连续输出 12000 行后检查输入和退出。另用临时测试程序直接调用输入与编辑模块，核对组合键、粘贴、补全、路径及行尾编码。
- 在本地 TCP 回环捕获 YModem 首帧并核对 CRC。用虚拟串口检查空闲后接收数据和断开后的工作台响应。未对原帖中的远端设备、实体串口、Windows、macOS 或多显示器环境逐一复现。

## 第 2150–2198 条（API 第 22 页）

| 序位 | 原 issue | 中文标题 | 结论 | 依据 |
| ---: | ---: | --- | :---: | --- |
| 2150 | [#3019](https://github.com/kingToolbox/WindTerm/issues/3019) | 同一会话多开时日志混写 | 不存在 | [session/logging.rs#L55](../../crates/session/src/logging.rs#L55) 每次录制都新建独立目录，段文件以独占方式创建，名称相同也不共用文件。 |
| 2151 | [#3021](https://github.com/kingToolbox/WindTerm/issues/3021) | 单独用作外部连接管理器的终端 | 不存在 | [main.rs#L153](../../apps/windterm/src/main.rs#L153) 可用 `--connect` 进入单会话，[config/lib.rs#L148](../../crates/config/src/lib.rs#L148) 可指定程序和参数。未验证 XPipe 的调用约定。 |
| 2152 | [#3022](https://github.com/kingToolbox/WindTerm/issues/3022) | Windows 上程序崩溃 | 不适用 | 报告堆栈涉及 Qt5Core。[Cargo.toml#L27](../../apps/windterm/Cargo.toml#L27) 原生窗口使用 eframe，无该模块。 |
| 2153 | [#3023](https://github.com/kingToolbox/WindTerm/issues/3023) | 中断传输后卡住、连接崩溃与快捷命令只能排一行 | 存在 | [desktop/render.rs#L199](../../apps/windterm/src/desktop/render.rs#L199) 快捷栏固定单行，超宽停止绘制。拖放中断和拒连崩溃未复现，本行按布局缺失判定。 |
| 2154 | [#3024](https://github.com/kingToolbox/WindTerm/issues/3024) | 无法使用 VirtualBox 主机管道串口 | 存在 | [protocol/lib.rs#L125](../../crates/protocol/src/lib.rs#L125) 将设备名交给串口驱动，没有将命名管道作为字节流打开的分支。 |
| 2155 | [#3027](https://github.com/kingToolbox/WindTerm/issues/3027) | 请求支持新版 OpenSSH 协商选项 | 不适用 | [pty.rs#L49](../../crates/protocol/src/pty.rs#L49) 调用系统客户端，具体能力取决于该客户端版本，项目没有自己的协商实现。 |
| 2156 | [#3028](https://github.com/kingToolbox/WindTerm/issues/3028) | Windows 剪贴板历史在 Git Bash 与 WSL 中粘贴异常 | 不适用 | [native.rs#L121](../../apps/windterm/src/desktop/native.rs#L121) 将系统粘贴转成文本，[interaction.rs#L148](../../apps/windterm/src/desktop/interaction.rs#L148) 按终端模式发送。未实测 Windows 历史弹窗能否在两类 Shell 下产生相同事件，无法确认平台现象。 |
| 2157 | [#3029](https://github.com/kingToolbox/WindTerm/issues/3029) | 切换显示器后卡住 | 不适用 | [native.rs#L185](../../apps/windterm/src/desktop/native.rs#L185) 只看到按逻辑尺寸调整网格，缺显示器组合、事件记录和可复现的卡住位置。 |
| 2158 | [#3030](https://github.com/kingToolbox/WindTerm/issues/3030) | 快捷命令能否整组复制或导出 | 存在 | [config/workbench.rs#L43](../../crates/config/src/workbench.rs#L43) 的文本片段与快捷栏配置能随 TOML 迁移，但快捷栏只绑定固定动作，不能导出或导入整组自定义发送命令。 |
| 2159 | [#3031](https://github.com/kingToolbox/WindTerm/issues/3031) | 开启补全后输入时仍不提示 | 存在 | [editor.rs#L149](../../apps/windterm/src/desktop/editor.rs#L149) 仅本地编辑按 Tab 触发，普通字符只插入文本，没有随输随显的自动弹出模式。 |
| 2160 | [#3032](https://github.com/kingToolbox/WindTerm/issues/3032) | 串口长时间连接后停止接收 | 不适用 | [protocol/lib.rs#L261](../../crates/protocol/src/lib.rs#L261) 超时继续读，[tests/channels.rs#L168](../../crates/protocol/tests/channels.rs#L168) 及本次虚拟串口空闲后均收到后续数据。缺十余小时实体设备运行记录，无法判断长时停收。 |
| 2161 | [#3033](https://github.com/kingToolbox/WindTerm/issues/3033) | 找不到宏配置和执行入口 | 存在 | [config/workbench.rs#L9](../../crates/config/src/workbench.rs#L9) 快捷动作是固定枚举，片段供补全使用，无宏录制、编排或回放。 |
| 2162 | [#3034](https://github.com/kingToolbox/WindTerm/issues/3034) | 文件管理器需要限速和收藏路径 | 存在 | [workbench/explorer.rs#L20](../../crates/workbench/src/explorer.rs#L20) 没有收藏操作，[transfer.rs#L213](../../crates/workbench/src/transfer.rs#L213) 下载任务统计字节数，无速率设置。 |
| 2163 | [#3035](https://github.com/kingToolbox/WindTerm/issues/3035) | Debian 远端文件缺少属主和组信息 | 存在 | [sftp.rs#L350](../../crates/workbench/src/sftp.rs#L350) 长列表只返回类型、大小和名称，属主与组没有存入文件条目。 |
| 2164 | [#3036](https://github.com/kingToolbox/WindTerm/issues/3036) | 鼠标选择文本自动发送 Ctrl+C | 不存在 | [interaction.rs#L203](../../apps/windterm/src/desktop/interaction.rs#L203) 松开鼠标只更新选区和副本，复制路径不向会话发送中断字节。 |
| 2165 | [#3037](https://github.com/kingToolbox/WindTerm/issues/3037) | 快速发送破坏含反斜杠和连字符的路径 | 不存在 | [editor.rs#L150](../../apps/windterm/src/desktop/editor.rs#L150) 发送缓冲区的原始 UTF-8 字节再附加行尾。补测含反斜杠和连字符的路径，选择空行尾后发送字节与输入一致。 |
| 2166 | [#3039](https://github.com/kingToolbox/WindTerm/issues/3039) | 日志要等关闭会话才可见 | 不存在 | [session/logging.rs#L73](../../crates/session/src/logging.rs#L73) 每批可见输出直接写文件，[tests/logging.rs#L19](../../crates/session/tests/logging.rs#L19) 覆盖开始与停止之间的记录。 |
| 2167 | [#3040](https://github.com/kingToolbox/WindTerm/issues/3040) | macOS 中 Insert 不能切换 Vim 模式 | 不存在 | [native.rs#L65](../../apps/windterm/src/desktop/native.rs#L65) 映射 Insert。补测 [input.rs#L70](../../apps/windterm/src/input.rs#L70) 收到该键后编码为 CSI 2~，前提是键盘实际发出 Insert 事件。 |
| 2168 | [#3042](https://github.com/kingToolbox/WindTerm/issues/3042) | 拖入无写权限的目录时上传文件夹崩溃 | 不适用 | [desktop/explorer.rs#L87](../../apps/windterm/src/desktop/explorer.rs#L87) 用按键发起复制，无文件夹拖放入口。等价任务失败会由 [workbench/explorer.rs#L449](../../crates/workbench/src/explorer.rs#L449) 返回错误。 |
| 2169 | [#3043](https://github.com/kingToolbox/WindTerm/issues/3043) | 本机和服务器版本不同时 SSH 导致段错误 | 不存在 | [pty.rs#L53](../../crates/protocol/src/pty.rs#L53) 在独立进程运行 SSH，[session/lib.rs#L307](../../crates/session/src/lib.rs#L307) 将退出或通道错误转为会话停止，不在主进程加载对端协议库。 |
| 2170 | [#3044](https://github.com/kingToolbox/WindTerm/issues/3044) | macOS 后台占满一个 CPU 核 | 不适用 | [native.rs#L254](../../apps/windterm/src/desktop/native.rs#L254) 确有 16 毫秒重绘请求，无法据此推断后台 CPU 占用，缺同平台采样。 |
| 2171 | [#3052](https://github.com/kingToolbox/WindTerm/issues/3052) | 部分表情符号无法显示 | 存在 | [tests/vt.rs#L44](../../crates/terminal/tests/vt.rs#L44) 已覆盖组合表情解析，但 [native.rs#L23](../../apps/windterm/src/desktop/native.rs#L23) 只补充固定字体，缺少完整表情字体回退和用户选项。 |
| 2172 | [#3053](https://github.com/kingToolbox/WindTerm/issues/3053) | 工作台截获远端 Bash 快捷键 | 存在 | [desktop.rs#L411](../../apps/windterm/src/desktop.rs#L411) 在分发前处理 Ctrl+W、Ctrl+L 等固定键。原例 Alt+D 不在拦截表，会按 [input.rs#L28](../../apps/windterm/src/input.rs#L28) 加 ESC 前缀。 |
| 2173 | [#3054](https://github.com/kingToolbox/WindTerm/issues/3054) | 不重连就切换会话字符集 | 存在 | [config/lib.rs#L73](../../crates/config/src/lib.rs#L73) 只设置尺寸、回滚和终端型号，[terminal/lib.rs#L231](../../crates/terminal/src/lib.rs#L231) 将原始字节交给同一解析器，无在线转码。 |
| 2174 | [#3055](https://github.com/kingToolbox/WindTerm/issues/3055) | 用 Tab 和 Shift+Tab 循环选择补全项 | 不存在 | [editor.rs#L98](../../apps/windterm/src/desktop/editor.rs#L98) 用 Tab、BackTab 双向循环。补测先向后再向前切换，Enter 正确替换前缀，提交时未重复前缀。 |
| 2175 | [#3056](https://github.com/kingToolbox/WindTerm/issues/3056) | Windows 出错后找不到调试日志 | 存在 | [session/logging.rs#L73](../../crates/session/src/logging.rs#L73) 只录制终端可见文本，[main.rs#L28](../../apps/windterm/src/main.rs#L28) 报错走标准错误，未提供应用诊断日志。 |
| 2176 | [#3057](https://github.com/kingToolbox/WindTerm/issues/3057) | macOS 上如何调用 X11 转发 | 不存在 | [ssh.rs#L58](../../crates/protocol/src/ssh.rs#L58) 在启用 `x11` 时给系统 SSH 加 `-X`。外部显示服务仍需可用。 |
| 2177 | [#3058](https://github.com/kingToolbox/WindTerm/issues/3058) | 会话连接出错后应用退出 | 不适用 | [pty.rs#L49](../../crates/protocol/src/pty.rs#L49) 交给外部进程处理，原报告涉及的交互窗口未实现，无法按原步骤触发。 |
| 2178 | [#3059](https://github.com/kingToolbox/WindTerm/issues/3059) | 希望跨会话同步设置变更 | 存在 | [config/lib.rs#L94](../../crates/config/src/lib.rs#L94) 以单条会话为配置单位，没有在多条会话间联动更新该设置的机制。[interaction.rs#L120](../../apps/windterm/src/desktop/interaction.rs#L120) 只能同步实时输入。 |
| 2179 | [#3060](https://github.com/kingToolbox/WindTerm/issues/3060) | 隧道需要逐连接查看和断开 | 存在 | [ssh.rs#L74](../../crates/protocol/src/ssh.rs#L74) 在启动时构造转发参数，[menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 未提供活动连接表或单条连接控制。 |
| 2180 | [#3061](https://github.com/kingToolbox/WindTerm/issues/3061) | Vim 垂直分屏线错位 | 不存在 | [parser.rs#L280](../../crates/terminal/src/parser.rs#L280) 按行列定位。Vim 双窗格回放中 22 行都显示左右两侧文本，分隔线在同一列。 |
| 2181 | [#3062](https://github.com/kingToolbox/WindTerm/issues/3062) | Arch 更新后命令提示符显示异常 | 不适用 | 原报告缺具体字节流。[parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 只处理标题类 OSC，不能仅由内核更新判断是哪种提示符序列。 |
| 2182 | [#3063](https://github.com/kingToolbox/WindTerm/issues/3063) | 新建会话随即断开且无日志 | 不适用 | [interaction.rs#L27](../../apps/windterm/src/desktop/interaction.rs#L27) 建连失败会回退至离线屏幕，自动记录需通道已打开。缺退出原因，无法将服务器现象归为同一故障。 |
| 2183 | [#3064](https://github.com/kingToolbox/WindTerm/issues/3064) | 会话选项变更后仍提示失败 | 不适用 | [config/lib.rs#L104](../../crates/config/src/lib.rs#L104) 没有原版记忆选项或其更新流程，无法触发同一失败提示。 |
| 2184 | [#3065](https://github.com/kingToolbox/WindTerm/issues/3065) | 拖动标签到独立窗口 | 存在 | [native.rs#L18](../../apps/windterm/src/desktop/native.rs#L18) 只创建一个工作台窗口，[desktop.rs#L505](../../apps/windterm/src/desktop.rs#L505) 点击标签仅激活，没有拆出窗口操作。 |
| 2185 | [#3067](https://github.com/kingToolbox/WindTerm/issues/3067) | 大文件上传阻塞命令输入 | 不存在 | [transfer.rs#L128](../../crates/workbench/src/transfer.rs#L128) 在后台执行传输，[desktop.rs#L322](../../apps/windterm/src/desktop.rs#L322) 非阻塞轮询。可用 Esc 隐藏面板后继续输入，上传仍运行。 |
| 2186 | [#3068](https://github.com/kingToolbox/WindTerm/issues/3068) | X11 转发下部分 Mesa 程序无法运行 | 不适用 | [ssh.rs#L58](../../crates/protocol/src/ssh.rs#L58) 仅传递转发开关，报告涉及远端图形栈及显示服务，没有内置 OpenGL 转发实现。 |
| 2187 | [#3069](https://github.com/kingToolbox/WindTerm/issues/3069) | 希望提供苹果 M 系列原生版本 | 存在 | [Cargo.toml#L24](../../apps/windterm/Cargo.toml#L24) 提供原生窗口源码，仓库中未提供 Apple Silicon 安装包或相应发布流程。 |
| 2188 | [#3070](https://github.com/kingToolbox/WindTerm/issues/3070) | 在 screen 中运行 Python 后 Vim 布局混乱 | 不适用 | [terminal/lib.rs#L185](../../crates/terminal/src/lib.rs#L185) 隔离主备屏，常规 Vim 回放正常。缺原 screen 环境与切屏字节，不能确认该组合的错排。 |
| 2189 | [#3071](https://github.com/kingToolbox/WindTerm/issues/3071) | 动态隧道比直接运行系统 SSH 慢 | 不存在 | [ssh.rs#L89](../../crates/protocol/src/ssh.rs#L89) 直接让系统 SSH 执行 `-D`，应用不逐包中转，未见题述与直接调用不同的转发路径。未测原网络吞吐。 |
| 2190 | [#3072](https://github.com/kingToolbox/WindTerm/issues/3072) | tmux 下无法把文件路径复制到终端 | 存在 | [desktop/explorer.rs#L87](../../apps/windterm/src/desktop/explorer.rs#L87) 的复制键执行文件传输，未定义将路径插入终端的动作，tmux 也没有此入口。 |
| 2191 | [#3073](https://github.com/kingToolbox/WindTerm/issues/3073) | less 上翻时 JSON 字段首字母丢失 | 不存在 | [parser.rs#L309](../../crates/terminal/src/parser.rs#L309) 处理插行与滚动。本机 less 连续下翻两屏再回翻，每屏 23 条记录均保留字段开头。 |
| 2192 | [#3074](https://github.com/kingToolbox/WindTerm/issues/3074) | 打开串口时无法指定置位 DTR | 存在 | [protocol/lib.rs#L126](../../crates/protocol/src/lib.rs#L126) 只指定设备、速率及超时，未提供 DTR 开关，实际初值依赖驱动。 |
| 2193 | [#3075](https://github.com/kingToolbox/WindTerm/issues/3075) | systemd 的 OSC 3008 泄漏到提示符 | 不存在 | [parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 忽略非标题 OSC。本机分别回放 start 和 end，两种终止方式均未留下控制文本。 |
| 2194 | [#3076](https://github.com/kingToolbox/WindTerm/issues/3076) | OSC 104 使串口日志覆盖前一行 | 不存在 | [parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 不移动光标，回放前后两个可见字符相邻。回到行首由 [parser.rs#L143](../../crates/terminal/src/parser.rs#L143) 的 CR 单独触发。 |
| 2195 | [#3077](https://github.com/kingToolbox/WindTerm/issues/3077) | 外部键盘宏重复首字符 | 不存在 | [native.rs#L122](../../apps/windterm/src/desktop/native.rs#L122) 逐字符转发当前文本，[input.rs#L28](../../apps/windterm/src/input.rs#L28) 每个事件单独编码，未复用首个字符。 |
| 2196 | [#3078](https://github.com/kingToolbox/WindTerm/issues/3078) | 发送命令时选择是否附加回车 | 不存在 | [editor.rs#L120](../../apps/windterm/src/desktop/editor.rs#L120) 用 Ctrl+N 循环选择行尾，[editor.rs#L152](../../apps/windterm/src/desktop/editor.rs#L152) 包括回车和空行尾两档。 |
| 2197 | [#3079](https://github.com/kingToolbox/WindTerm/issues/3079) | 允许配置左右切换标签的快捷键 | 存在 | [desktop.rs#L597](../../apps/windterm/src/desktop.rs#L597) 只循环到下一项，[desktop.rs#L701](../../apps/windterm/src/desktop.rs#L701) 已有 Ctrl+Tab，但缺上一项及任意组合键重绑。 |
| 2198 | [#3080](https://github.com/kingToolbox/WindTerm/issues/3080) | 内置 Docker、VNC 和 RDP 会话 | 存在 | [endpoint.rs#L9](../../crates/protocol/src/endpoint.rs#L9) 协议枚举没有这三类。可启动外部命令，未集成容器管理或远程桌面。 |

## 第 2199–2298 条（API 第 23 页）

| 序位 | 原 issue | 中文标题 | 结论 | 依据 |
| ---: | ---: | --- | :---: | --- |
| 2199 | [#3081](https://github.com/kingToolbox/WindTerm/issues/3081) | 关闭自动换行后 vi 只显示半屏 | 不存在 | [parser.rs#L56](../../crates/terminal/src/parser.rs#L56) 只改变行末换行策略，不改变行数。Vim 关闭换行后上下翻页都显示 23 行数据，未使用原附件。 |
| 2200 | [#3082](https://github.com/kingToolbox/WindTerm/issues/3082) | Windows 文件选择希望使用系统通用对话框 | 存在 | [desktop/explorer.rs#L25](../../apps/windterm/src/desktop/explorer.rs#L25) 自行创建双栏文件面板，未调用 Windows 通用选择器，不能接入其扩展。 |
| 2201 | [#3085](https://github.com/kingToolbox/WindTerm/issues/3085) | 从命令行直接打开指定会话 | 不存在 | [windterm/live.rs#L120](../../apps/windterm/src/live.rs#L120) 可用 `--config 文件 --session 名称 --connect` 按名连接。[main.rs#L156](../../apps/windterm/src/main.rs#L156) 的两个工作台入口不使用这一筛选参数。 |
| 2202 | [#3086](https://github.com/kingToolbox/WindTerm/issues/3086) | 会话问题（细节略） | 不适用 | 原帖没有可单独核对的通用操作或复现步骤，无法据此判断对应缺陷。 |
| 2203 | [#3087](https://github.com/kingToolbox/WindTerm/issues/3087) | Windows 程序在 Qt5Core 中崩溃 | 不适用 | 原报告指向 Qt 动态库，[Cargo.toml#L27](../../apps/windterm/Cargo.toml#L27) 使用 eframe，不含所述 Qt 运行时。 |
| 2204 | [#3088](https://github.com/kingToolbox/WindTerm/issues/3088) | 相同主机的会话需要不同显示名 | 不存在 | [config/lib.rs#L94](../../crates/config/src/lib.rs#L94) 将名称与连接目标分开，[session/lib.rs#L240](../../crates/session/src/lib.rs#L240) 支持改名。可在配置中按端口命名，界面尚无就地改名按钮。 |
| 2205 | [#3089](https://github.com/kingToolbox/WindTerm/issues/3089) | 经跳板菜单按步骤自动输入 | 存在 | [ssh.rs#L62](../../crates/protocol/src/ssh.rs#L62) 支持跳转链，[editor.rs#L150](../../apps/windterm/src/desktop/editor.rs#L150) 只一次性发送文本，不能等待多次菜单提示并按步骤应答。 |
| 2206 | [#3093](https://github.com/kingToolbox/WindTerm/issues/3093) | 显示串口设备的友好名称 | 存在 | [config/lib.rs#L162](../../crates/config/src/lib.rs#L162) 只使用设备路径与波特率，[desktop/render.rs#L263](../../apps/windterm/src/desktop/render.rs#L263) 展示配置名，无设备枚举或系统描述。 |
| 2207 | [#3094](https://github.com/kingToolbox/WindTerm/issues/3094) | 长文本未自动换行 | 不存在 | [terminal/lib.rs#L127](../../crates/terminal/src/lib.rs#L127) 默认开启自动换行。本机向 80 列网格写 81 个普通字符，第 81 个进入下一行。 |
| 2208 | [#3095](https://github.com/kingToolbox/WindTerm/issues/3095) | 找不到锁屏后的恢复入口 | 不存在 | [desktop.rs#L372](../../apps/windterm/src/desktop.rs#L372) 处理 Ctrl+L，[desktop/render.rs#L132](../../apps/windterm/src/desktop/render.rs#L132) 在遮屏时明确显示恢复键，不依赖原版设置文件。 |
| 2209 | [#3096](https://github.com/kingToolbox/WindTerm/issues/3096) | 鼠标选中复制、粘贴及回车后空白高亮 | 不存在 | [interaction.rs#L203](../../apps/windterm/src/desktop/interaction.rs#L203) 支持选中复制，[desktop.rs#L490](../../apps/windterm/src/desktop.rs#L490) 可配置右键或中键粘贴内部副本。回车本身不创建选区。 |
| 2210 | [#3098](https://github.com/kingToolbox/WindTerm/issues/3098) | 清屏后输入又带回旧内容 | 不存在 | [screen.rs#L223](../../crates/terminal/src/screen.rs#L223) 区分清视口与清历史。[desktop.rs#L361](../../apps/windterm/src/desktop.rs#L361) 发送后跟随实时输出，清屏后回放只剩新文本。工作台的 Ctrl+L 用于遮屏。 |
| 2211 | [#3099](https://github.com/kingToolbox/WindTerm/issues/3099) | 隐藏主菜单后无法再打开设置 | 不适用 | [menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 提供命令面板，未实现原版可关闭的主菜单。Ctrl+P 的入口不随栏位隐藏。 |
| 2212 | [#3100](https://github.com/kingToolbox/WindTerm/issues/3100) | 需要跳到文件地址栏等面板快捷键 | 存在 | [desktop.rs#L710](../../apps/windterm/src/desktop.rs#L710) 有文件面板快捷键，但 [desktop/explorer.rs#L87](../../apps/windterm/src/desktop/explorer.rs#L87) 无可聚焦地址栏，也不能一键复制当前路径。 |
| 2213 | [#3101](https://github.com/kingToolbox/WindTerm/issues/3101) | 连接特定地址后闪退 | 不适用 | [pty.rs#L49](../../crates/protocol/src/pty.rs#L49) 启动外部 SSH，未给出可区分客户端退出与窗口崩溃的 Rust 调用栈或等价复现条件。 |
| 2214 | [#3102](https://github.com/kingToolbox/WindTerm/issues/3102) | 如何用快捷键呼出截图中的界面 | 不适用 | 原帖仅用图片指代目标，未说明各面板名称。[desktop.rs#L701](../../apps/windterm/src/desktop.rs#L701) 有按键表，无法逐一对应所指按钮。 |
| 2215 | [#3104](https://github.com/kingToolbox/WindTerm/issues/3104) | 在已开会话中切换 UTF-8 和 GB18030 | 存在 | [terminal/lib.rs#L235](../../crates/terminal/src/lib.rs#L235) 直接把字节交给 VTE，[config/lib.rs#L73](../../crates/config/src/lib.rs#L73) 无编码配置或动态解码器。 |
| 2216 | [#3105](https://github.com/kingToolbox/WindTerm/issues/3105) | macOS 如何设置快捷命令 | 存在 | [config/workbench.rs#L43](../../crates/config/src/workbench.rs#L43) 允许设置文本片段与预定义动作，[desktop/render.rs#L199](../../apps/windterm/src/desktop/render.rs#L199) 不能将任意命令绑定为一键发送按钮。 |
| 2217 | [#3106](https://github.com/kingToolbox/WindTerm/issues/3106) | 命令行前出现 systemd 控制文本 | 不存在 | 帖内讨论指向 systemd 提示符扩展。[parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 忽略未知 OSC，实测 OSC 3008 无可见残留。 |
| 2218 | [#3109](https://github.com/kingToolbox/WindTerm/issues/3109) | 请求支持 VBS 脚本 | 存在 | [menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 没有脚本运行操作。[pty.rs#L36](../../crates/protocol/src/pty.rs#L36) 可启动外部进程，未嵌入 VBS 脚本环境。 |
| 2219 | [#3110](https://github.com/kingToolbox/WindTerm/issues/3110) | macOS 会话执行 exit 后崩溃并循环重启 | 不存在 | [session/lib.rs#L307](../../crates/session/src/lib.rs#L307) 收到退出事件后停止该会话，[desktop.rs#L330](../../apps/windterm/src/desktop.rs#L330) 结束本轮轮询，没有自动重启循环。 |
| 2220 | [#3112](https://github.com/kingToolbox/WindTerm/issues/3112) | 会话跨版本和跨工具导入导出 | 存在 | [config/lib.rs#L252](../../crates/config/src/lib.rs#L252) 可读写本项目 TOML，但未实现原版或第三方列表导入和转换向导。 |
| 2221 | [#3114](https://github.com/kingToolbox/WindTerm/issues/3114) | 连接 iStoreOS 时协商失败 | 不适用 | [pty.rs#L53](../../crates/protocol/src/pty.rs#L53) 使用本机 SSH 客户端，协商结果依赖客户端和设备组合。缺相同环境，不能认定同一失败。 |
| 2222 | [#3115](https://github.com/kingToolbox/WindTerm/issues/3115) | 希望把不可见控制字符显示为符号 | 存在 | [parser.rs#L121](../../crates/terminal/src/parser.rs#L121) 对未定义控制字节直接忽略。实测 0x01 无可见输出，缺少显示控制符选项。 |
| 2223 | [#3116](https://github.com/kingToolbox/WindTerm/issues/3116) | 只有部分华为设备连不上 | 不适用 | [protocol/lib.rs#L110](../../crates/protocol/src/lib.rs#L110) 按协议选择通道，原帖未给协议差异、失败阶段和可重放的设备响应，不能按品牌判定。 |
| 2224 | [#3117](https://github.com/kingToolbox/WindTerm/issues/3117) | SFTP 返回上级或新建目录后未选中目标 | 存在 | [workbench/explorer.rs#L54](../../crates/workbench/src/explorer.rs#L54) 只保留与原条目路径一致的选项，否则回到首项。[workbench/explorer.rs#L420](../../crates/workbench/src/explorer.rs#L420) 新建后只刷新列表。 |
| 2225 | [#3120](https://github.com/kingToolbox/WindTerm/issues/3120) | macOS 卡顿并偶发退出 | 不适用 | [native.rs#L254](../../apps/windterm/src/desktop/native.rs#L254) 为独立窗口事件循环，帖子未给操作序列、退出位置或性能数据，缺可验证触发条件。 |
| 2226 | [#3121](https://github.com/kingToolbox/WindTerm/issues/3121) | Vim 半屏及粘贴 YAML 缩进变化 | 不存在 | Vim 回放填满编辑区。[dialog.rs#L66](../../apps/windterm/src/desktop/dialog.rs#L66) 保留换行、制表符和空格，[input.rs#L90](../../apps/windterm/src/input.rs#L90) 可按模式包裹粘贴。编辑器自动缩进仍由对端控制。 |
| 2227 | [#3122](https://github.com/kingToolbox/WindTerm/issues/3122) | 自定义快捷栏停靠位置 | 存在 | [desktop/render.rs#L207](../../apps/windterm/src/desktop/render.rs#L207) 将按钮固定在第二行，超宽即停止。配置只能更换按钮及次序。 |
| 2228 | [#3123](https://github.com/kingToolbox/WindTerm/issues/3123) | 取消 rz 上传后卡死 | 不适用 | [transfer/modem.rs#L94](../../crates/workbench/src/transfer/modem.rs#L94) 仅允许独立 TCP 或串口传输，SSH 中没有自动唤起的 rz 对话框。独立任务取消有 [tests/modem.rs#L71](../../crates/workbench/tests/modem.rs#L71) 覆盖。 |
| 2229 | [#3124](https://github.com/kingToolbox/WindTerm/issues/3124) | 回车后总是出现高亮 | 不存在 | [input.rs#L45](../../apps/windterm/src/input.rs#L45) 只编码行尾，[desktop/render.rs#L404](../../apps/windterm/src/desktop/render.rs#L404) 高亮来自命中、选区或配对，没有回车着色分支。 |
| 2230 | [#3125](https://github.com/kingToolbox/WindTerm/issues/3125) | 升级 Fedora 43 后提示符显示异常 | 不存在 | 讨论指向 systemd。[parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 不回显 OSC 3008，已回放完整起止序列，未在原发行版上实测。 |
| 2231 | [#3126](https://github.com/kingToolbox/WindTerm/issues/3126) | Linux 选中文本只能在应用内粘贴 | 存在 | [interaction.rs#L215](../../apps/windterm/src/desktop/interaction.rs#L215) 先更新内部副本，只有 [native.rs#L201](../../apps/windterm/src/desktop/native.rs#L201) 把副本送往系统剪贴板。终端工作台缺此步骤。 |
| 2232 | [#3127](https://github.com/kingToolbox/WindTerm/issues/3127) | 运行中删除一条或多条命令历史 | 存在 | [editor.rs#L70](../../apps/windterm/src/desktop/editor.rs#L70) 从最近 512 行及配置片段生成候选，无独立历史条目及选择删除操作。 |
| 2233 | [#3128](https://github.com/kingToolbox/WindTerm/issues/3128) | 长行拖选无法自动横滚或用 Shift+End 扩选 | 存在 | [interaction.rs#L179](../../apps/windterm/src/desktop/interaction.rs#L179) 只取可见行的单元格，[input.rs#L52](../../apps/windterm/src/input.rs#L52) 把修饰后的 End 编给应用，未扩展选区。 |
| 2234 | [#3129](https://github.com/kingToolbox/WindTerm/issues/3129) | SFTP 需要默认编辑器、上传提示音和修改提示设置 | 存在 | [desktop/explorer.rs#L73](../../apps/windterm/src/desktop/explorer.rs#L73) 支持文件管理但无外部编辑回传，[workbench/explorer.rs#L431](../../crates/workbench/src/explorer.rs#L431) 完成后只更新状态和列表。 |
| 2235 | [#3131](https://github.com/kingToolbox/WindTerm/issues/3131) | 拖放文件到不可写目录导致崩溃 | 不适用 | [native.rs#L113](../../apps/windterm/src/desktop/native.rs#L113) 未处理外部文件拖入，原操作链不存在。键盘复制失败由 [workbench/explorer.rs#L449](../../crates/workbench/src/explorer.rs#L449) 记录。 |
| 2236 | [#3132](https://github.com/kingToolbox/WindTerm/issues/3132) | 保存日志时带上行时间 | 存在 | [desktop/render.rs#L383](../../apps/windterm/src/desktop/render.rs#L383) 时间只绘制在视图上，[session/logging.rs#L75](../../crates/session/src/logging.rs#L75) 记录解析出的文本，不附加显示时间。 |
| 2237 | [#3134](https://github.com/kingToolbox/WindTerm/issues/3134) | 远端启动脚本额外输出会干扰 SFTP | 存在 | [sftp.rs#L50](../../crates/workbench/src/sftp.rs#L50) 依赖系统 SFTP，未隔离远端启动脚本输出。另在 [sftp.rs#L395](../../crates/workbench/src/sftp.rs#L395) 逐行解析列表时，插入非列表文本也会失败。未确认中文本身是原因。 |
| 2238 | [#3135](https://github.com/kingToolbox/WindTerm/issues/3135) | Mac 更新工具后运行架构发生变化 | 不适用 | [pty.rs#L92](../../crates/protocol/src/pty.rs#L92) 启动配置程序并设置 TERM，没有切换处理器架构的逻辑。需核对外部程序和运行环境。 |
| 2239 | [#3136](https://github.com/kingToolbox/WindTerm/issues/3136) | 新会话需要自动启用日志 | 不存在 | [interaction.rs#L41](../../apps/windterm/src/desktop/interaction.rs#L41) 连接成功后检查自动日志配置，[windterm/live.rs#L144](../../apps/windterm/src/live.rs#L144) 单会话模式也有同一开关。 |
| 2240 | [#3137](https://github.com/kingToolbox/WindTerm/issues/3137) | 无明确问题（qq） | 不适用 | 只有占位标题，无操作、现象或功能诉求。 |
| 2241 | [#3138](https://github.com/kingToolbox/WindTerm/issues/3138) | 无明确问题（标题占位） | 不适用 | 正文为空，无法建立代码对应关系。 |
| 2242 | [#3139](https://github.com/kingToolbox/WindTerm/issues/3139) | 改进繁体中文界面 | 存在 | [desktop.rs#L192](../../apps/windterm/src/desktop.rs#L192) 仅对 zh 和 zh-CN 启用中文，[menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 只有简体中文和英文，未接入繁体语言资源。 |
| 2243 | [#3140](https://github.com/kingToolbox/WindTerm/issues/3140) | 快捷命令窗口需要调节高度 | 存在 | [desktop.rs#L249](../../apps/windterm/src/desktop.rs#L249) 普通工作台表头固定两行，[desktop/render.rs#L222](../../apps/windterm/src/desktop/render.rs#L222) 快捷按钮只占其中一行。 |
| 2244 | [#3141](https://github.com/kingToolbox/WindTerm/issues/3141) | 会话树希望改为双击打开 | 存在 | [desktop.rs#L505](../../apps/windterm/src/desktop.rs#L505) 在鼠标左键按下时直接激活会话，不计点击次数，也没有切换单双击的设置。 |
| 2245 | [#3142](https://github.com/kingToolbox/WindTerm/issues/3142) | 请求恢复 Chocolatey 包 | 不适用 | 涉及上游包源的发布和下架状态，Rust 代码不能决定该包是否可安装。 |
| 2246 | [#3143](https://github.com/kingToolbox/WindTerm/issues/3143) | Oh My Posh 主题符号或间距异常 | 存在 | [native.rs#L23](../../apps/windterm/src/desktop/native.rs#L23) 固定字体回退列表且按固定网格绘制，未提供 Powerline 专用字体选择。具体截图错位未复现。 |
| 2247 | [#3144](https://github.com/kingToolbox/WindTerm/issues/3144) | Windows 双击程序不出现窗口 | 存在 | [main.rs#L156](../../apps/windterm/src/main.rs#L156) 只有显式选择 `--window` 且构建时启用 native 才打开窗口，默认读取标准输入。 |
| 2248 | [#3146](https://github.com/kingToolbox/WindTerm/issues/3146) | 设置右键粘贴后缺少呼出菜单的替代操作 | 存在 | [desktop.rs#L490](../../apps/windterm/src/desktop.rs#L490) 右键只检查是否粘贴，不处理修饰键菜单。命令面板独立于鼠标操作。 |
| 2249 | [#3147](https://github.com/kingToolbox/WindTerm/issues/3147) | Ctrl+T 被应用占用而无法透传 | 不存在 | [desktop.rs#L701](../../apps/windterm/src/desktop.rs#L701) 未绑定 Ctrl+T，普通终端输入由 [input.rs#L33](../../apps/windterm/src/input.rs#L33) 转为控制字节。通用重绑另见 #3540。 |
| 2250 | [#3148](https://github.com/kingToolbox/WindTerm/issues/3148) | 动态代理报通道不存在而系统 SSH 正常 | 不存在 | [ssh.rs#L89](../../crates/protocol/src/ssh.rs#L89) 使用系统 SSH 建立动态转发，不维护原版内部通道编号或关闭消息。 |
| 2251 | [#3150](https://github.com/kingToolbox/WindTerm/issues/3150) | 连接特定气象手持机时断开 | 不适用 | [session/lib.rs#L307](../../crates/session/src/lib.rs#L307) 能将远端关闭转为会话停止，缺设备响应及原环境，无法推断该设备能否建立连接。 |
| 2252 | [#3151](https://github.com/kingToolbox/WindTerm/issues/3151) | 导出当前终端文本并用指定编辑器打开 | 存在 | [main.rs#L165](../../apps/windterm/src/main.rs#L165) 提供离线快照，[menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 没有把活动屏幕导出到临时文件再启动编辑器的动作。 |
| 2253 | [#3152](https://github.com/kingToolbox/WindTerm/issues/3152) | 需要 TCP 服务端监听模式 | 存在 | [protocol/lib.rs#L114](../../crates/protocol/src/lib.rs#L114) 主动连接目标，生产通道未提供监听和接受入站连接的入口。 |
| 2254 | [#3153](https://github.com/kingToolbox/WindTerm/issues/3153) | 串口设备日志出现重复行 | 不适用 | [protocol/lib.rs#L261](../../crates/protocol/src/lib.rs#L261) 每次按实际读取长度投递，[session/lib.rs#L299](../../crates/session/src/lib.rs#L299) 每包只送入终端一次。截图没有对应的串口字节流，无法判断重复源于发送端还是接收端。 |
| 2255 | [#3154](https://github.com/kingToolbox/WindTerm/issues/3154) | SSH 端口转发延迟高 | 不适用 | [ssh.rs#L78](../../crates/protocol/src/ssh.rs#L78) 将规则交给系统 SSH，本仓库不转发每个数据包。无同端点、同负载的比较，无法确认延迟差距。 |
| 2256 | [#3159](https://github.com/kingToolbox/WindTerm/issues/3159) | 上翻长篇多行历史命令时屏幕错乱 | 不适用 | [input.rs#L52](../../apps/windterm/src/input.rs#L52) 发送上方向键，历史展开与重绘由 Shell 产生。缺具体 Shell 和重绘序列，无法按截图还原。 |
| 2257 | [#3160](https://github.com/kingToolbox/WindTerm/issues/3160) | 希望永久隐藏快捷栏按钮 | 不存在 | [config/workbench.rs#L43](../../crates/config/src/workbench.rs#L43) 可将 `quick_bar` 配为空数组，重启后按钮仍隐藏。[desktop.rs#L249](../../apps/windterm/src/desktop.rs#L249) 仍保留表头空间，不能停靠到底部。 |
| 2258 | [#3161](https://github.com/kingToolbox/WindTerm/issues/3161) | 本地文件选择器不能粘贴地址直达目录 | 存在 | [desktop/explorer.rs#L87](../../apps/windterm/src/desktop/explorer.rs#L87) 只有选择、逐级进入及返回动作，未提供地址输入栏。 |
| 2259 | [#3163](https://github.com/kingToolbox/WindTerm/issues/3163) | macOS 的会话自动化选项不生效 | 存在 | [config/lib.rs#L94](../../crates/config/src/lib.rs#L94) 只规定是否自动启动，不提供原帖所需的会话交互自动化。 |
| 2260 | [#3164](https://github.com/kingToolbox/WindTerm/issues/3164) | Windows SSH 的特定交互选项 | 不适用 | [pty.rs#L49](../../crates/protocol/src/pty.rs#L49) 直接启动系统客户端，不包含原版的对应选项窗口，不能复核该窗口的行为。 |
| 2261 | [#3166](https://github.com/kingToolbox/WindTerm/issues/3166) | 跨 Windows、macOS 和 Linux 自动同步设置 | 存在 | [config/lib.rs#L252](../../crates/config/src/lib.rs#L252) 从本地文件读取，[config/lib.rs#L286](../../crates/config/src/lib.rs#L286) 只写新文件，无跨设备同步后端或变更监听。 |
| 2262 | [#3167](https://github.com/kingToolbox/WindTerm/issues/3167) | 上传文件夹至不可写目录时窗口退出 | 不适用 | [native.rs#L113](../../apps/windterm/src/desktop/native.rs#L113) 不接收目录拖入，等价复制路径在 [workbench/explorer.rs#L449](../../crates/workbench/src/explorer.rs#L449) 返回失败，不要求关闭窗口。 |
| 2263 | [#3169](https://github.com/kingToolbox/WindTerm/issues/3169) | OpenCode 图标缺失 | 存在 | [native.rs#L25](../../apps/windterm/src/desktop/native.rs#L25) 字体列表不包含专用图标字体，也没有界面字体选择器。外层终端模式取决于外层字体。 |
| 2264 | [#3170](https://github.com/kingToolbox/WindTerm/issues/3170) | PowerShell 连按 Ctrl+C 只回显符号 | 不适用 | [input.rs#L33](../../apps/windterm/src/input.rs#L33) 只编码中断字节，不绘制回显。是否换行还取决于 PowerShell、PTY 及运行环境，缺原平台实测。 |
| 2265 | [#3171](https://github.com/kingToolbox/WindTerm/issues/3171) | Vim 换行处多出大于号 | 不存在 | [screen.rs#L263](../../crates/terminal/src/screen.rs#L263) 到达边缘时换行或覆盖末列，不追加标记。[desktop/render.rs#L358](../../apps/windterm/src/desktop/render.rs#L358) 的焦点箭头只在窗格标题上。 |
| 2266 | [#3172](https://github.com/kingToolbox/WindTerm/issues/3172) | 跳转连接明显慢于直接使用 ssh -J | 不存在 | [ssh.rs#L62](../../crates/protocol/src/ssh.rs#L62) 正是通过系统客户端的 `-J` 构造跳转链，无应用层转接。未测具体线路。 |
| 2267 | [#3173](https://github.com/kingToolbox/WindTerm/issues/3173) | 滚动条缺少逐行上下箭头 | 存在 | [desktop.rs#L529](../../apps/windterm/src/desktop.rs#L529) 滚轮按三行移动，另有翻页键，未绘制可点击的逐行箭头。 |
| 2268 | [#3174](https://github.com/kingToolbox/WindTerm/issues/3174) | Windows 中 nano 无法使用 Alt+U | 不存在 | [input.rs#L28](../../apps/windterm/src/input.rs#L28) 将 Alt+U 编为 ESC 前缀加字符，[desktop.rs#L701](../../apps/windterm/src/desktop.rs#L701) 未占用该组合。系统需将事件交给应用。 |
| 2269 | [#3232](https://github.com/kingToolbox/WindTerm/issues/3232) | 触发脚本请求网络数据并送入终端 | 存在 | [menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 无触发器管理或脚本引擎，[editor.rs#L150](../../apps/windterm/src/desktop/editor.rs#L150) 只能发送编辑好的文本。 |
| 2270 | [#3233](https://github.com/kingToolbox/WindTerm/issues/3233) | 触发器通过 HTTP 请求获取待发送文本 | 存在 | [config/workbench.rs#L9](../../crates/config/src/workbench.rs#L9) 预置操作没有网络请求动作，在线检索只打开浏览器，不将响应送回会话。 |
| 2271 | [#3252](https://github.com/kingToolbox/WindTerm/issues/3252) | YModem 起始帧长度和 CRC 不正确 | 不存在 | [xy.rs#L42](../../crates/workbench/src/transfer/modem/xy.rs#L42) 短元数据使用 SOH，长于 128 字节才用 STX。回环实收 133 字节，块号为零，独立核对 CRC 一致。 |
| 2272 | [#3253](https://github.com/kingToolbox/WindTerm/issues/3253) | Alt 组合键未发送 ESC 前缀 | 不存在 | [native.rs#L65](../../apps/windterm/src/desktop/native.rs#L65) 传递 Alt 标记，[input.rs#L30](../../apps/windterm/src/input.rs#L30) 为普通字符添加 ESC。实测 Alt+T、Alt+M 均有前缀，两者也未被工作台占用。 |
| 2273 | [#3254](https://github.com/kingToolbox/WindTerm/issues/3254) | 图形面板上传到不可写目录时崩溃 | 不存在 | [transfer.rs#L110](../../crates/workbench/src/transfer.rs#L110) 把工作线程异常转换为失败，[workbench/explorer.rs#L449](../../crates/workbench/src/explorer.rs#L449) 将传输错误存入面板。无须退出应用。 |
| 2274 | [#3277](https://github.com/kingToolbox/WindTerm/issues/3277) | 仓库出现大量异常帖子 | 不适用 | 属于上游议题管理，与终端运行行为无关。 |
| 2275 | [#3331](https://github.com/kingToolbox/WindTerm/issues/3331) | 修正韩语界面翻译 | 存在 | [desktop.rs#L192](../../apps/windterm/src/desktop.rs#L192) 对韩语回退英文，[menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 没有韩语翻译资源，当前缺整套语言支持。 |
| 2276 | [#3342](https://github.com/kingToolbox/WindTerm/issues/3342) | 通过本地端口转发访问数据库耗时过长 | 不适用 | [ssh.rs#L78](../../crates/protocol/src/ssh.rs#L78) 使用系统客户端建立本地映射。缺原数据库、网络与计时基线，未能归因到 Rust 端。 |
| 2277 | [#3498](https://github.com/kingToolbox/WindTerm/issues/3498) | 无法彻底禁用 ENQ 固定应答 | 不存在 | [parser.rs#L132](../../crates/terminal/src/parser.rs#L132) 未为 0x05 定义应答。直接输入 ENQ 后读取解析器回复，结果为空。 |
| 2278 | [#3504](https://github.com/kingToolbox/WindTerm/issues/3504) | 系统监视刷新后首次输入延迟 | 不适用 | [desktop.rs#L318](../../apps/windterm/src/desktop.rs#L318) 轮询会话和文件任务，无原版系统监视器或 WindEdit 的定时刷新链。 |
| 2279 | [#3518](https://github.com/kingToolbox/WindTerm/issues/3518) | 反馈有人重复刷帖 | 不适用 | 上游社区管理问题，未描述可对照的产品行为。 |
| 2280 | [#3523](https://github.com/kingToolbox/WindTerm/issues/3523) | 希望提供 macOS 和 Linux 的 ARM 构建 | 存在 | [Cargo.toml#L1](../../Cargo.toml#L1) 为 Cargo 源码工作区，未提供这两个平台的 ARM 发布包及打包流程。 |
| 2281 | [#3525](https://github.com/kingToolbox/WindTerm/issues/3525) | 询问第三方网站是否官方 | 不适用 | 站点归属需由上游确认，不能根据本项目源码判定。 |
| 2282 | [#3526](https://github.com/kingToolbox/WindTerm/issues/3526) | Windows 下载长路径文件失败 | 存在 | [sftp.rs#L327](../../crates/workbench/src/sftp.rs#L327) 在传给外部客户端前去掉 Windows 扩展路径前缀，未提供长路径回退，存在兼容性缺口。未在 Windows 验证失败阈值。 |
| 2283 | [#3527](https://github.com/kingToolbox/WindTerm/issues/3527) | Qwen Code 候选选中项未高亮 | 不适用 | [style.rs#L42](../../crates/terminal/src/style.rs#L42) 能解析反显，[theme.rs#L93](../../crates/config/src/theme.rs#L93) 计算前背景色。补测普通反显有效，但没有原程序选中项的实际样式流，不能确认其高亮效果。 |
| 2284 | [#3528](https://github.com/kingToolbox/WindTerm/issues/3528) | OpenCode 界面显示异常 | 不适用 | 原帖只给界面截图，缺出错位置和具体序列。[parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 可过滤常见 OSC，不能据此判定全部界面行为。 |
| 2285 | [#3530](https://github.com/kingToolbox/WindTerm/issues/3530) | 从表格粘贴到新建会话框时保留行尾 | 不适用 | [picker.rs#L12](../../apps/windterm/src/desktop/picker.rs#L12) 仅从已有配置选择会话，无原版新建表单。[config/lib.rs#L94](../../crates/config/src/lib.rs#L94) 由配置提供会话名。 |
| 2286 | [#3532](https://github.com/kingToolbox/WindTerm/issues/3532) | 长时间锁屏后其他会话无法点击 | 不适用 | [desktop.rs#L372](../../apps/windterm/src/desktop.rs#L372) 解锁后恢复统一事件路由，[desktop.rs#L777](../../apps/windterm/src/desktop.rs#L777) 覆盖普通锁定与恢复。缺同平台长时间待机后点击事件的记录，无法确认原故障。 |
| 2287 | [#3533](https://github.com/kingToolbox/WindTerm/issues/3533) | 请求 Mac ARM64 发行版 | 存在 | [Cargo.toml#L27](../../apps/windterm/Cargo.toml#L27) 定义窗口依赖，项目未附 macOS ARM64 应用包或对应发布任务。 |
| 2288 | [#3535](https://github.com/kingToolbox/WindTerm/issues/3535) | SSH 连接 Arch 后输出格式混乱 | 不适用 | [model.rs#L1](../../crates/terminal/src/model.rs#L1) 可切换终端型号，未取得虚拟机使用的型号和原始控制流，不能确定是解析还是远端输出问题。 |
| 2289 | [#3536](https://github.com/kingToolbox/WindTerm/issues/3536) | Windows 11 新建会话时崩溃 | 不适用 | [picker.rs#L12](../../apps/windterm/src/desktop/picker.rs#L12) 只选择预先配置的会话，没有原版新建流程。上游崩溃记录无法映射到该界面。 |
| 2290 | [#3537](https://github.com/kingToolbox/WindTerm/issues/3537) | macOS 上无法使用隧道 | 不存在 | [ssh.rs#L74](../../crates/protocol/src/ssh.rs#L74) 的本地、远程和动态转发没有排除 macOS，调用系统 SSH。未在该平台验证实际连接。 |
| 2291 | [#3538](https://github.com/kingToolbox/WindTerm/issues/3538) | 升级迁移旧目录后部分会话立即超时 | 不适用 | [config/lib.rs#L252](../../crates/config/src/lib.rs#L252) 只加载指定的 TOML，不读取或迁移上游版本目录。 |
| 2292 | [#3539](https://github.com/kingToolbox/WindTerm/issues/3539) | 发送次数修改无效 | 存在 | [desktop.rs#L429](../../apps/windterm/src/desktop.rs#L429) 发送器仅发送一次就关闭，[editor.rs#L150](../../apps/windterm/src/desktop/editor.rs#L150) 没有发送次数参数或计数循环。 |
| 2293 | [#3540](https://github.com/kingToolbox/WindTerm/issues/3540) | 复制粘贴等快捷键不能自定义 | 存在 | [desktop.rs#L701](../../apps/windterm/src/desktop.rs#L701) 固定工作台组合键，[native.rs#L116](../../apps/windterm/src/desktop/native.rs#L116) 处理系统复制粘贴事件，未暴露按键映射编辑器。 |
| 2294 | [#3541](https://github.com/kingToolbox/WindTerm/issues/3541) | 询问当年是否发布更新 | 不适用 | 属于上游发布计划，未提出软件行为或功能缺口。 |
| 2295 | [#3542](https://github.com/kingToolbox/WindTerm/issues/3542) | OSC 133 提示标记显示为正文 | 不存在 | [parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 静默忽略该序列，回放没有残留，满足原帖给出的最低要求。未利用标记实现命令导航。 |
| 2296 | [#3543](https://github.com/kingToolbox/WindTerm/issues/3543) | Shell 列表显示错误 | 不适用 | [pty.rs#L41](../../crates/protocol/src/pty.rs#L41) 启动默认或指定程序，不扫描并生成原版 Shell 清单。原帖未给出错误条目的文字信息。 |
| 2297 | [#3544](https://github.com/kingToolbox/WindTerm/issues/3544) | 路由器经特定网络连接时 SSH 卡住 | 不适用 | [pty.rs#L53](../../crates/protocol/src/pty.rs#L53) 交给系统客户端，局域网对照不足以确定外部链路、路由器或客户端中的阻塞点。 |
| 2298 | [#3545](https://github.com/kingToolbox/WindTerm/issues/3545) | macOS 打开远端文件就提示变更，希望自动回传 | 存在 | [desktop/explorer.rs#L73](../../apps/windterm/src/desktop/explorer.rs#L73) 没有远端编辑、变更监视及自动回传流程。按自动回传缺失判定，未确认误报。 |

## 第 2299–2396 条（API 第 24 页）

| 序位 | 原 issue | 中文标题 | 结论 | 依据 |
| ---: | ---: | --- | :---: | --- |
| 2299 | [#3547](https://github.com/kingToolbox/WindTerm/issues/3547) | 终端与文件管理器的远端权限不一致 | 存在 | [sftp.rs#L50](../../crates/workbench/src/sftp.rs#L50) 另起 SFTP 客户端，不继承终端运行中变更的权限。扩展 SSH 端点也未接入此面板。 |
| 2300 | [#3549](https://github.com/kingToolbox/WindTerm/issues/3549) | 希望增加 1500000 和 921600 等波特率 | 不存在 | [config/lib.rs#L162](../../crates/config/src/lib.rs#L162) 允许直接填入数值，[endpoint.rs#L127](../../crates/protocol/src/endpoint.rs#L127) 不限制在预置列表内。本机虚拟串口以 921600 打开。 |
| 2301 | [#3550](https://github.com/kingToolbox/WindTerm/issues/3550) | macOS 需要摆脱 x86 转译的 ARM 包 | 存在 | [Cargo.toml#L24](../../apps/windterm/Cargo.toml#L24) 仅声明原生窗口特性，仓库没有 Apple Silicon 发布产物。不能据此推断源码不能编译。 |
| 2302 | [#3551](https://github.com/kingToolbox/WindTerm/issues/3551) | 按 Ctrl+C 或 Ctrl+V 出现乱码 | 不适用 | [input.rs#L33](../../apps/windterm/src/input.rs#L33) 编码控制键，[native.rs#L116](../../apps/windterm/src/desktop/native.rs#L116) 还处理系统剪贴板事件。原帖缺按键实际字节和接收程序，无法判别异常回显。 |
| 2303 | [#3552](https://github.com/kingToolbox/WindTerm/issues/3552) | 希望默认关闭语法着色 | 不存在 | [desktop/render.rs#L69](../../apps/windterm/src/desktop/render.rs#L69) 按终端样式和选区绘制，未默认套用 Linux 语法规则。程序主动输出的颜色另由 SGR 控制。 |
| 2304 | [#3553](https://github.com/kingToolbox/WindTerm/issues/3553) | 连接 Windows Server 内置 SSH 服务时应用崩溃 | 不存在 | [pty.rs#L53](../../crates/protocol/src/pty.rs#L53) 独立启动系统客户端，[desktop.rs#L330](../../apps/windterm/src/desktop.rs#L330) 将退出或通道错误限制在该会话，未见原版进程内崩溃链。 |
| 2305 | [#3554](https://github.com/kingToolbox/WindTerm/issues/3554) | 希望上游完整开放源码供社区维护 | 不适用 | 属于原项目源码发布和治理决策，不对应本工作区的运行缺陷。 |
| 2306 | [#3555](https://github.com/kingToolbox/WindTerm/issues/3555) | 如何设置黑底绿字 | 不存在 | [theme.rs#L128](../../crates/config/src/theme.rs#L128) 可分别覆盖主题前景与背景，[config/lib.rs#L303](../../crates/config/src/lib.rs#L303) 将自定义主题加入可选列表。 |
| 2307 | [#3556](https://github.com/kingToolbox/WindTerm/issues/3556) | 大屏幕下卡死或变形 | 不适用 | [native.rs#L185](../../apps/windterm/src/desktop/native.rs#L185) 每维最多 512 格，超大视口可能受限。但未给分辨率、缩放和停顿记录，不能确认所述故障。 |
| 2308 | [#3557](https://github.com/kingToolbox/WindTerm/issues/3557) | 希望控制会话管理器的地址排序与手动排序 | 存在 | [tree.rs#L155](../../crates/workbench/src/tree.rs#L155) 按配置顺序建立会话树，[tree.rs#L242](../../crates/workbench/src/tree.rs#L242) 模型虽支持移动，界面没有手动拖排或按地址数值排序的选项。 |
| 2309 | [#3560](https://github.com/kingToolbox/WindTerm/issues/3560) | 请求增加会话连接方式 | 存在 | [config/lib.rs#L104](../../crates/config/src/lib.rs#L104) 只有现有连接字段，[pty.rs#L49](../../crates/protocol/src/pty.rs#L49) 交给系统程序，工作台没有所请求的分步交互入口。 |
| 2310 | [#3561](https://github.com/kingToolbox/WindTerm/issues/3561) | 弱网下同时使用 SCP 与终端时假死或崩溃 | 不适用 | [transfer.rs#L102](../../crates/workbench/src/transfer.rs#L102) 普通轮询不等待，[transfer.rs#L116](../../crates/workbench/src/transfer.rs#L116) 释放任务时仍会等待线程。无弱网复现数据，无法确定是哪一环节。 |
| 2311 | [#3562](https://github.com/kingToolbox/WindTerm/issues/3562) | Windows 上 Qt 核心模块异常退出 | 不适用 | 报告给出的故障模块为 Qt5Core，[Cargo.toml#L27](../../apps/windterm/Cargo.toml#L27) 使用 eframe，不包含该动态库。 |
| 2312 | [#3563](https://github.com/kingToolbox/WindTerm/issues/3563) | 询问何时更新 | 不适用 | 没有给出可核查的故障或功能请求，发布时间由上游决定。 |
| 2313 | [#3564](https://github.com/kingToolbox/WindTerm/issues/3564) | Wayland 下列数偏小且半屏提前换行 | 不适用 | [native.rs#L185](../../apps/windterm/src/desktop/native.rs#L185) 按逻辑宽度和单元宽度算列数，[desktop.rs#L279](../../apps/windterm/src/desktop.rs#L279) 扣除侧栏等占位后同步 PTY。终端工作台实测宽度正确，未实测对应 Wayland 缩放环境。 |
| 2314 | [#3565](https://github.com/kingToolbox/WindTerm/issues/3565) | 快捷栏需要停靠、树形分组及命令间延时 | 存在 | [config/workbench.rs#L43](../../crates/config/src/workbench.rs#L43) 是一维动作数组，[desktop/render.rs#L199](../../apps/windterm/src/desktop/render.rs#L199) 单行布局，无停靠容器、分组或执行间隔。 |
| 2315 | [#3566](https://github.com/kingToolbox/WindTerm/issues/3566) | 切换字符集需要快捷操作 | 存在 | [config/lib.rs#L73](../../crates/config/src/lib.rs#L73) 无转码参数，[desktop.rs#L701](../../apps/windterm/src/desktop.rs#L701) 也没有字符集切换键，改变终端型号不会切换文本编码。 |
| 2316 | [#3567](https://github.com/kingToolbox/WindTerm/issues/3567) | 大纲缺失已输入的命令历史 | 存在 | [workbench/content.rs#L49](../../crates/workbench/src/content.rs#L49) 从屏幕与回滚的非空行推断区段，依赖提示符特征。未单独记录每条命令，非标准提示符可能让多条命令合并在同一区段。 |
| 2317 | [#3568](https://github.com/kingToolbox/WindTerm/issues/3568) | 项目是否已停止维护 | 不适用 | 属于上游项目状态询问，不能从 Rust 程序行为判定。 |
| 2318 | [#3569](https://github.com/kingToolbox/WindTerm/issues/3569) | 标签较多或频繁使用 SFTP 时闪退 | 不适用 | [config/lib.rs#L319](../../crates/config/src/lib.rs#L319) 限制启动规模，[workbench/explorer.rs#L146](../../crates/workbench/src/explorer.rs#L146) 管理面板任务。没有标签数量、操作轨迹和资源采样，不能由这些限制排除或确认崩溃。 |
| 2319 | [#3570](https://github.com/kingToolbox/WindTerm/issues/3570) | 催促修复已报问题并发布新版本 | 不适用 | 原帖以发布计划为主，没有新增可定位的技术现象。 |
| 2320 | [#3572](https://github.com/kingToolbox/WindTerm/issues/3572) | 部分 SSH 会话无法启用 SFTP | 存在 | [desktop.rs#L575](../../apps/windterm/src/desktop.rs#L575) 尝试从会话端点构造客户端，[sftp.rs#L50](../../crates/workbench/src/sftp.rs#L50) 仅接受普通 SSH 或 SFTP。含扩展选项的 SSH 标签缺远端面板。 |
| 2321 | [#3574](https://github.com/kingToolbox/WindTerm/issues/3574) | zsh 启用 Starship 后看不到历史命令 | 存在 | [workbench/content.rs#L57](../../crates/workbench/src/content.rs#L57) 仅识别有限提示符样式。[editor.rs#L77](../../apps/windterm/src/desktop/editor.rs#L77) 从近期输出取词，没有接入 zsh 历史的独立列表。未确认安装 Starship 导致原有记录消失。 |
| 2322 | [#3575](https://github.com/kingToolbox/WindTerm/issues/3575) | 希望会话启动时运行脚本 | 存在 | [config/lib.rs#L94](../../crates/config/src/lib.rs#L94) 无启动后脚本字段，[interaction.rs#L27](../../apps/windterm/src/desktop/interaction.rs#L27) 打开通道后只初始化视图和日志。 |
| 2323 | [#3576](https://github.com/kingToolbox/WindTerm/issues/3576) | 按分组批量设置会话并允许继承 | 存在 | [tree.rs#L167](../../crates/workbench/src/tree.rs#L167) 支持目录组织，[config/lib.rs#L94](../../crates/config/src/lib.rs#L94) 的会话配置没有父组和继承标记，也没有批量更新操作。 |
| 2324 | [#3577](https://github.com/kingToolbox/WindTerm/issues/3577) | 独立管理并复用代理预设 | 存在 | [config/lib.rs#L104](../../crates/config/src/lib.rs#L104) 代理属于单条连接配置，未提供命名预设表或从管理器选择的入口。 |
| 2325 | [#3578](https://github.com/kingToolbox/WindTerm/issues/3578) | 设置自定义背景图 | 存在 | [native.rs#L224](../../apps/windterm/src/desktop/native.rs#L224) 用主题颜色填充背景，[config/workbench.rs#L43](../../crates/config/src/workbench.rs#L43) 只有透明度等设置，没有图片路径或图层。 |
| 2326 | [#3579](https://github.com/kingToolbox/WindTerm/issues/3579) | 会话设置需支持附加命令处理选项 | 存在 | [config/lib.rs#L104](../../crates/config/src/lib.rs#L104) 未提供连接后自动执行命令的设置，[editor.rs#L150](../../apps/windterm/src/desktop/editor.rs#L150) 发送器只在用户主动提交时发送。 |
| 2327 | [#3580](https://github.com/kingToolbox/WindTerm/issues/3580) | 开机后首次运行经常崩溃 | 不适用 | 原帖依赖上游转储文件。[main.rs#L102](../../apps/windterm/src/main.rs#L102) 的启动流程与上游不同，没有对应该工作区的退出位置或重现记录。 |
| 2328 | [#3581](https://github.com/kingToolbox/WindTerm/issues/3581) | 主面板文字太亮，希望提供多套主题 | 不存在 | [config/lib.rs#L303](../../crates/config/src/lib.rs#L303) 内置明暗两套并支持自定义，[menu.rs#L205](../../apps/windterm/src/desktop/menu.rs#L205) 会将所选主题应用到当前工作台。 |
| 2329 | [#3582](https://github.com/kingToolbox/WindTerm/issues/3582) | 愚人节问候 | 不适用 | 只有节日问候，未报告产品问题。 |
| 2330 | [#3583](https://github.com/kingToolbox/WindTerm/issues/3583) | 愚人节问候（另一帖） | 不适用 | 独立编号，内容仍为问候，没有可比较的功能。 |
| 2331 | [#3584](https://github.com/kingToolbox/WindTerm/issues/3584) | 需要按会话配置自动化脚本 | 存在 | [interaction.rs#L27](../../apps/windterm/src/desktop/interaction.rs#L27) 建连后未运行脚本，[menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 也没有脚本管理器。 |
| 2332 | [#3585](https://github.com/kingToolbox/WindTerm/issues/3585) | 历史命令缺少单条或批量删除操作 | 存在 | [editor.rs#L70](../../apps/windterm/src/desktop/editor.rs#L70) 候选临时生成，[editor.rs#L98](../../apps/windterm/src/desktop/editor.rs#L98) 可切换、接受或关闭，不能删除来源历史。 |
| 2333 | [#3586](https://github.com/kingToolbox/WindTerm/issues/3586) | 复制输出的制表符时变成空格 | 存在 | [parser.rs#L30](../../crates/terminal/src/parser.rs#L30) 制表只移动光标，[interaction.rs#L197](../../apps/windterm/src/desktop/interaction.rs#L197) 复制网格单元。实测 A 与 B 间的一个制表符变成七个空格。 |
| 2334 | [#3587](https://github.com/kingToolbox/WindTerm/issues/3587) | 按关键字过滤显示行及日志 | 存在 | [workbench/content.rs#L22](../../crates/workbench/src/content.rs#L22) 返回搜索命中，未改变可见行集合。[session/logging.rs#L75](../../crates/session/src/logging.rs#L75) 也不按内容筛选记录。 |
| 2335 | [#3588](https://github.com/kingToolbox/WindTerm/issues/3588) | 快捷命令区高度不可调 | 存在 | [desktop.rs#L249](../../apps/windterm/src/desktop.rs#L249) 表头高度仅在专注和普通模式间切换，[desktop/render.rs#L222](../../apps/windterm/src/desktop/render.rs#L222) 固定快捷栏纵坐标。 |
| 2336 | [#3589](https://github.com/kingToolbox/WindTerm/issues/3589) | 日志轮换编号只到第一段 | 不存在 | [session/logging.rs#L82](../../crates/session/src/logging.rs#L82) 每满一段递增编号，超保留数才删除最早段。[tests/logging.rs#L43](../../crates/session/tests/logging.rs#L43) 覆盖多次轮换。 |
| 2337 | [#3590](https://github.com/kingToolbox/WindTerm/issues/3590) | 双击或三击拖动后不能按词或整行扩选 | 存在 | [interaction.rs#L161](../../apps/windterm/src/desktop/interaction.rs#L161) 仅记录锚点和结束单元格，没有多击次数或按词、行扩展的选择模式。 |
| 2338 | [#3591](https://github.com/kingToolbox/WindTerm/issues/3591) | 下载目录需要记住最近位置 | 存在 | [desktop/explorer.rs#L27](../../apps/windterm/src/desktop/explorer.rs#L27) 每个新面板从工作目录初始化，复用期间保留当前位置，[persistence.rs#L18](../../crates/workbench/src/layout/persistence.rs#L18) 不保存最近目录列表。 |
| 2339 | [#3592](https://github.com/kingToolbox/WindTerm/issues/3592) | 询问是否维护并建议开放代码 | 不适用 | 这是上游维护与授权安排，没有独立的软件行为可复核。 |
| 2340 | [#3593](https://github.com/kingToolbox/WindTerm/issues/3593) | 与 fish 4.0.2 的兼容性异常 | 不适用 | 原文仅给出版本和截图，未说明异常序列。[parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 能忽略一部分扩展，不能证明整个 Shell 组合可用。 |
| 2341 | [#3594](https://github.com/kingToolbox/WindTerm/issues/3594) | 希望增加服务器级会话选项 | 存在 | [config/lib.rs#L94](../../crates/config/src/lib.rs#L94) 以单条会话为配置单位，未提供题述的服务器级保存或复用开关。 |
| 2342 | [#3595](https://github.com/kingToolbox/WindTerm/issues/3595) | 请求提供 AArch 架构的发行包 | 存在 | [Cargo.toml#L1](../../Cargo.toml#L1) 定义构建成员，仓库无面向 AArch 的独立发行包或发布配置。 |
| 2343 | [#3596](https://github.com/kingToolbox/WindTerm/issues/3596) | SFTP 初始化时报数据包长度异常 | 不适用 | [sftp.rs#L50](../../crates/workbench/src/sftp.rs#L50) 调用外部 sftp，[sftp.rs#L391](../../crates/workbench/src/sftp.rs#L391) 解析命令输出，不在 Rust 内解析该协议包。缺同一服务端的复现条件。 |
| 2344 | [#3597](https://github.com/kingToolbox/WindTerm/issues/3597) | 在 Linux 终端按回车出现异常回显 | 不适用 | [input.rs#L45](../../apps/windterm/src/input.rs#L45) 对 SSH 默认只发送 CR，[parser.rs#L143](../../crates/terminal/src/parser.rs#L143) 收到 CR 只将光标移到行首。缺少远端实际回显字节，无法判断原图异常。 |
| 2345 | [#3598](https://github.com/kingToolbox/WindTerm/issues/3598) | 询问哪个上游版本最稳定 | 不适用 | 需要上游各版本的统计和运行环境，不对应单一 Rust 功能。 |
| 2346 | [#3599](https://github.com/kingToolbox/WindTerm/issues/3599) | 希望直接导入导出会话列表 | 存在 | [config/lib.rs#L277](../../crates/config/src/lib.rs#L277) 支持完整 TOML 序列化，[menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 无列表级导入、导出及合并入口。 |
| 2347 | [#3600](https://github.com/kingToolbox/WindTerm/issues/3600) | Plasma Wayland 下强制全屏且缺失窗口装饰 | 不存在 | [Cargo.toml#L31](../../apps/windterm/Cargo.toml#L31) 启用 Wayland，[native.rs#L11](../../apps/windterm/src/desktop/native.rs#L11) 沿用窗口装饰默认值，只指定初始大小和最小尺寸。未实测该桌面环境。 |
| 2348 | [#3601](https://github.com/kingToolbox/WindTerm/issues/3601) | 历史设为一万行后会话卡死 | 不存在 | [screen.rs#L165](../../crates/terminal/src/screen.rs#L165) 有界回滚。工作台设为一万行，连续输出 12000 行后仍可输入及退出。原帖长时间与特定应用交互的卡死条件未复现。 |
| 2349 | [#3603](https://github.com/kingToolbox/WindTerm/issues/3603) | 多屏休眠唤醒后缩放及点击位置不一致 | 不适用 | [native.rs#L104](../../apps/windterm/src/desktop/native.rs#L104) 与 [native.rs#L185](../../apps/windterm/src/desktop/native.rs#L185) 都按同一逻辑单元换算坐标。未在 Windows 混合缩放双屏上验证唤醒状态。 |
| 2350 | [#3604](https://github.com/kingToolbox/WindTerm/issues/3604) | 启用 tmux 鼠标模式后无法选择文本 | 不存在 | [desktop.rs#L500](../../apps/windterm/src/desktop.rs#L500) 工作台仍由本地处理拖选。[windterm/live.rs#L209](../../apps/windterm/src/live.rs#L209) 单会话模式按应用请求上报鼠标，选区行为与工作台不同。 |
| 2351 | [#3605](https://github.com/kingToolbox/WindTerm/issues/3605) | 上游升级后经跳板机连接延迟增大 | 不适用 | [ssh.rs#L62](../../crates/protocol/src/ssh.rs#L62) 使用系统 ProxyJump，原版两个版本之间的性能回退不可直接迁移，未取得同线路计时。 |
| 2352 | [#3606](https://github.com/kingToolbox/WindTerm/issues/3606) | 希望提供 Mac ARM64 原生发行版 | 存在 | [Cargo.toml#L25](../../apps/windterm/Cargo.toml#L25) 可启用桌面后端，但未随仓库提供 macOS ARM64 发行包。 |
| 2353 | [#3607](https://github.com/kingToolbox/WindTerm/issues/3607) | macOS 上 SSH 交互过程中崩溃 | 不适用 | 原堆栈依赖 Qt、内嵌 SSH 库及转译环境，[pty.rs#L53](../../crates/protocol/src/pty.rs#L53) 的外部进程没有同一调用链。 |
| 2354 | [#3609](https://github.com/kingToolbox/WindTerm/issues/3609) | 希望默认不把 CRLF 和 LF 转成 CR | 不存在 | [dialog.rs#L66](../../apps/windterm/src/desktop/dialog.rs#L66) 保留 CR、LF 和制表符，[input.rs#L90](../../apps/windterm/src/input.rs#L90) 不进行行尾归一化，默认即可保留原换行。 |
| 2355 | [#3610](https://github.com/kingToolbox/WindTerm/issues/3610) | OpenCode 输入时看不到光标 | 存在 | [desktop.rs#L54](../../apps/windterm/src/desktop.rs#L54) 隐藏外层光标，[desktop/render.rs#L379](../../apps/windterm/src/desktop/render.rs#L379) 未在对应单元重画光标，[native.rs#L226](../../apps/windterm/src/desktop/native.rs#L226) 也只绘制背景与文字。[windterm/live.rs#L113](../../apps/windterm/src/live.rs#L113) 单会话模式会显示光标。 |
| 2356 | [#3611](https://github.com/kingToolbox/WindTerm/issues/3611) | 快捷栏分组需要纵向按钮布局 | 存在 | [desktop/render.rs#L199](../../apps/windterm/src/desktop/render.rs#L199) 顺序累计横坐标，超宽即停止。[config/workbench.rs#L43](../../crates/config/src/workbench.rs#L43) 没有组和纵向展开方式。 |
| 2357 | [#3612](https://github.com/kingToolbox/WindTerm/issues/3612) | 多次交互后 Windows 客户端直接退出 | 不适用 | [session/lib.rs#L307](../../crates/session/src/lib.rs#L307) 将外部进程退出转换为会话停止。原帖所述次数限制依赖上游交互流程，未找到相同的计数逻辑。 |
| 2358 | [#3613](https://github.com/kingToolbox/WindTerm/issues/3613) | 重启后只能恢复一个窗口 | 存在 | [persistence.rs#L18](../../crates/workbench/src/layout/persistence.rs#L18) 快照只含一套标签、焦点与窗格树，[native.rs#L18](../../apps/windterm/src/desktop/native.rs#L18) 只启动一个窗口，无多工作区恢复。 |
| 2359 | [#3616](https://github.com/kingToolbox/WindTerm/issues/3616) | 请求 macOS 原生 Apple Silicon 客户端 | 存在 | [Cargo.toml#L27](../../apps/windterm/Cargo.toml#L27) 使用可移植的窗口依赖，仓库未提供无需转译的成品应用。 |
| 2360 | [#3617](https://github.com/kingToolbox/WindTerm/issues/3617) | 询问项目是否还在维护 | 不适用 | 属于上游维护状态，缺具体待验证行为。 |
| 2361 | [#3618](https://github.com/kingToolbox/WindTerm/issues/3618) | 切换终端型号后 OSC 66 内容仍不正常 | 存在 | [parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 忽略这类序列。本机回放时未出现原始转义文本，但序列内的可见字符也被丢弃，缺少按指定宽度显示文字的能力。 |
| 2362 | [#3620](https://github.com/kingToolbox/WindTerm/issues/3620) | 更换环境后连接输入不便 | 不适用 | [pty.rs#L49](../../crates/protocol/src/pty.rs#L49) 不提供原版交互窗体，帖子未给可单独对照的普通按键故障。 |
| 2363 | [#3621](https://github.com/kingToolbox/WindTerm/issues/3621) | 连接 Kubuntu 26.04 后每行多出字符 | 不存在 | 讨论指向 systemd 提示符。[parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 忽略 OSC 3008，回放时起止标记均未作为正文显示。 |
| 2364 | [#3622](https://github.com/kingToolbox/WindTerm/issues/3622) | 请求适配各代 Apple Silicon 的原生包 | 存在 | [Cargo.toml#L1](../../Cargo.toml#L1) 只有源码工作区，未包含面向苹果芯片的构建发布任务或通用应用包。 |
| 2365 | [#3623](https://github.com/kingToolbox/WindTerm/issues/3623) | Claude 启动时查询序列显示为乱码 | 不存在 | [parser.rs#L258](../../crates/terminal/src/parser.rs#L258) 忽略未支持的私有 CSI，本机回放 `CSI >0q`、`CSI <1q` 无可见文本。未验证应用等待响应的时长。 |
| 2366 | [#3625](https://github.com/kingToolbox/WindTerm/issues/3625) | 希望禁用内置地址、链接等自动高亮 | 不存在 | [desktop/render.rs#L404](../../apps/windterm/src/desktop/render.rs#L404) 只附加搜索、选区与配对高亮，没有题述的自动识别触发器，默认无此类下划线。 |
| 2367 | [#3628](https://github.com/kingToolbox/WindTerm/issues/3628) | 无法关闭多行粘贴确认框 | 存在 | [desktop.rs#L476](../../apps/windterm/src/desktop.rs#L476) 常规工作台粘贴总是进入预览，[config/workbench.rs#L43](../../crates/config/src/workbench.rs#L43) 无跳过确认的配置。单会话输入另行处理。 |
| 2368 | [#3629](https://github.com/kingToolbox/WindTerm/issues/3629) | Claude Code 的 CSI 与 OSC 控制文本外露 | 不存在 | [parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 与 [parser.rs#L258](../../crates/terminal/src/parser.rs#L258) 对未知扩展静默处理。回放 `CSI >0q`、`CSI <u` 和 OSC 9 均无残留。 |
| 2369 | [#3630](https://github.com/kingToolbox/WindTerm/issues/3630) | 询问原项目是否维护及如何编译 | 不适用 | 问题针对上游源码和构建流程。本仓库独立采用 [Cargo.toml#L1](../../Cargo.toml#L1) 的 Cargo 工作区。 |
| 2370 | [#3631](https://github.com/kingToolbox/WindTerm/issues/3631) | 希望开放主要源码 | 不适用 | 属于上游代码发布决定，与终端实现缺陷无关。 |
| 2371 | [#3632](https://github.com/kingToolbox/WindTerm/issues/3632) | 外接高分屏断电重开后界面错位 | 不适用 | [native.rs#L185](../../apps/windterm/src/desktop/native.rs#L185) 对逻辑尺寸变化重新布局，但未取得同一 Windows 双屏热插拔与缩放轨迹，无法确认该错位。 |
| 2372 | [#3633](https://github.com/kingToolbox/WindTerm/issues/3633) | Ubuntu Wayland 启动、提示符残留与桌面图标 | 存在 | [Cargo.toml#L31](../../apps/windterm/Cargo.toml#L31) 已启用 Wayland，回放 OSC 3008 也无显示残留。仓库仍缺桌面启动项和生成图标的流程。 |
| 2373 | [#3634](https://github.com/kingToolbox/WindTerm/issues/3634) | 希望增加 AI 辅助操作 | 存在 | [menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 只有固定工作台命令和选区检索，没有模型调用或辅助面板。 |
| 2374 | [#3635](https://github.com/kingToolbox/WindTerm/issues/3635) | macOS x86 版本间歇卡顿 | 不适用 | 仅给平台和架构，未提供触发操作或耗时。[native.rs#L254](../../apps/windterm/src/desktop/native.rs#L254) 的重绘周期不能证明该现象。 |
| 2375 | [#3636](https://github.com/kingToolbox/WindTerm/issues/3636) | whiptail 或 dialog 菜单无法显示 | 不存在 | [parser.rs#L342](../../crates/terminal/src/parser.rs#L342) 支持 DEC 线框，本机 whiptail 菜单回放在切换选项前后都显示标题与两项文本。未覆盖所有控件。 |
| 2376 | [#3637](https://github.com/kingToolbox/WindTerm/issues/3637) | 是否停止更新 | 不适用 | 仅询问上游更新计划，没有具体产品行为。 |
| 2377 | [#3638](https://github.com/kingToolbox/WindTerm/issues/3638) | 希望解决 Mac 对 Intel 应用的兼容提示 | 存在 | [Cargo.toml#L24](../../apps/windterm/Cargo.toml#L24) 只有窗口构建选项，仓库内没有免转译的 Apple Silicon 发布包。 |
| 2378 | [#3639](https://github.com/kingToolbox/WindTerm/issues/3639) | 咨询 3.0 版本发布进展 | 不适用 | 上游版本排期不属于 Rust 实现的功能范围。 |
| 2379 | [#3640](https://github.com/kingToolbox/WindTerm/issues/3640) | 向路由器发送 Ctrl+C 后终端卡住 | 不适用 | [input.rs#L33](../../apps/windterm/src/input.rs#L33) 会发送中断字节，[pty.rs#L99](../../crates/protocol/src/pty.rs#L99) 用写线程排队。缺相同设备的回包与阻塞记录，无法确认停顿原因。 |
| 2380 | [#3641](https://github.com/kingToolbox/WindTerm/issues/3641) | 原版访问域名引发外部告警 | 不适用 | 告警对应上游二进制和外部监测记录。[interaction.rs#L223](../../apps/windterm/src/desktop/interaction.rs#L223) 只说明选区检索的打开行为，不能判定该事件。 |
| 2381 | [#3642](https://github.com/kingToolbox/WindTerm/issues/3642) | 备用屏滚轮路由和清屏行为异常 | 存在 | [terminal/lib.rs#L185](../../crates/terminal/src/lib.rs#L185) 已隔离主备屏，清屏回放正常。但 [desktop.rs#L529](../../apps/windterm/src/desktop.rs#L529) 工作台仍把滚轮用于本地回滚，不会交给请求鼠标输入的全屏应用。 |
| 2382 | [#3644](https://github.com/kingToolbox/WindTerm/issues/3644) | 串口日志被保存为十六进制转储 | 不存在 | [session/logging.rs#L73](../../crates/session/src/logging.rs#L73) 各协议统一记录可见文本，[parser.rs#L104](../../crates/terminal/src/parser.rs#L104) 直接追加字符，没有自动十六进制格式化。 |
| 2383 | [#3645](https://github.com/kingToolbox/WindTerm/issues/3645) | ProxyJump 下输入卡顿 | 不适用 | [ssh.rs#L62](../../crates/protocol/src/ssh.rs#L62) 由系统客户端执行多跳，[pty.rs#L99](../../crates/protocol/src/pty.rs#L99) 采用同一 PTY 写队列。未取得相同链路的直连和跳转延迟数据。 |
| 2384 | [#3647](https://github.com/kingToolbox/WindTerm/issues/3647) | 打开 Claude Code 时显示查询控制串 | 不存在 | [parser.rs#L258](../../crates/terminal/src/parser.rs#L258) 遇到不支持的私有前缀直接返回，实测 `CSI >0q` 不进入可见网格。 |
| 2385 | [#3648](https://github.com/kingToolbox/WindTerm/issues/3648) | 串口场景需要自定义快捷命令布局 | 存在 | [desktop/render.rs#L207](../../apps/windterm/src/desktop/render.rs#L207) 按单行横排功能键，[config/workbench.rs#L43](../../crates/config/src/workbench.rs#L43) 不支持多列、换行或折叠按钮组。 |
| 2386 | [#3649](https://github.com/kingToolbox/WindTerm/issues/3649) | macOS 下载时找不到外部 exFAT 卷 | 存在 | [desktop/explorer.rs#L28](../../apps/windterm/src/desktop/explorer.rs#L28) 从工作目录建立根，[files.rs#L274](../../crates/workbench/src/files.rs#L274) 不允许访问根外路径。没有系统卷选择器，外部挂载点可能不可达。 |
| 2387 | [#3650](https://github.com/kingToolbox/WindTerm/issues/3650) | 连接内网 OpenSSH 服务器时超时 | 不适用 | [pty.rs#L53](../../crates/protocol/src/pty.rs#L53) 使用系统 SSH 且设置连接超时，参数可能不同于手动启动。缺原网络和对端记录，不能直接判为相同故障。 |
| 2388 | [#3652](https://github.com/kingToolbox/WindTerm/issues/3652) | 需要 M1 至 M5 可用的原生程序 | 存在 | [Cargo.toml#L24](../../apps/windterm/Cargo.toml#L24) 仅提供从源码启用窗口的构建选项，未提供相应 Mac ARM 包。 |
| 2389 | [#3653](https://github.com/kingToolbox/WindTerm/issues/3653) | SSH 连接 Ubuntu 26 时显示原始 OSC 3008 | 不存在 | [session/lib.rs#L299](../../crates/session/src/lib.rs#L299) 先解析收到的字节，[parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 跳过非标题 OSC。两类终止符回放均未泄漏文本。 |
| 2390 | [#3654](https://github.com/kingToolbox/WindTerm/issues/3654) | 空闲连接易断且无法有效调整保活 | 存在 | [ssh.rs#L9](../../crates/protocol/src/ssh.rs#L9) 交互会话缺少保活间隔和重试配置。[sftp.rs#L66](../../crates/workbench/src/sftp.rs#L66) 的保活只用于文件客户端，未复现两分钟断开。 |
| 2391 | [#3655](https://github.com/kingToolbox/WindTerm/issues/3655) | 直接读取本地文本文件作为待发送命令 | 存在 | [editor.rs#L150](../../apps/windterm/src/desktop/editor.rs#L150) 仅发送当前编辑缓冲区，[menu.rs#L220](../../apps/windterm/src/desktop/menu.rs#L220) 没有从文件载入内容的步骤。 |
| 2392 | [#3656](https://github.com/kingToolbox/WindTerm/issues/3656) | 会话配置的专项导入需求 | 存在 | [config/lib.rs#L252](../../crates/config/src/lib.rs#L252) 只接受本项目完整配置，[menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 没有题述的单项导入入口。 |
| 2393 | [#3657](https://github.com/kingToolbox/WindTerm/issues/3657) | 自定义高亮无法保存并应用到全部会话 | 存在 | [desktop/render.rs#L404](../../apps/windterm/src/desktop/render.rs#L404) 只根据当前视图状态绘制，[config/workbench.rs#L43](../../crates/config/src/workbench.rs#L43) 可设分隔符但无持久化关键字规则列表。 |
| 2394 | [#3658](https://github.com/kingToolbox/WindTerm/issues/3658) | macOS 连接 Windows SSH 时崩溃 | 不适用 | [pty.rs#L53](../../crates/protocol/src/pty.rs#L53) 使用独立客户端进程，没有上游交互流程。缺跨平台实机复现与可对应的 Rust 堆栈。 |
| 2395 | [#3661](https://github.com/kingToolbox/WindTerm/issues/3661) | Linux 按 Ctrl+C 直接断开终端 | 不存在 | [input.rs#L27](../../apps/windterm/src/input.rs#L27) 断开条件是 Ctrl+] 或 Ctrl+5，Ctrl+C 编为中断字节。对端程序仍可自行结束。 |
| 2396 | [#3662](https://github.com/kingToolbox/WindTerm/issues/3662) | Windows 和 Debian 文件面板单双击行为不同 | 不适用 | [desktop/explorer.rs#L87](../../apps/windterm/src/desktop/explorer.rs#L87) 统一用 Enter 进入目录，工作台没有文件列表双击打开动作，无法触发所述平台差异。 |

## 第 2397–2456 条（API 第 25 页）

| 序位 | 原 issue | 中文标题 | 结论 | 依据 |
| ---: | ---: | --- | :---: | --- |
| 2397 | [#3663](https://github.com/kingToolbox/WindTerm/issues/3663) | macOS 新建 SSH 连接后崩溃 | 不适用 | 报告涉及上游 Qt 的对象和定时器，[pty.rs#L87](../../crates/protocol/src/pty.rs#L87) 使用独立 PTY 子进程，未加载同一连接组件。 |
| 2398 | [#3664](https://github.com/kingToolbox/WindTerm/issues/3664) | 查看超过 300 行文件导致卡死 | 不存在 | [screen.rs#L165](../../crates/terminal/src/screen.rs#L165) 超出容量后回收旧行。工作台连续输出 12000 行后仍能接收输入并正常退出，没有触发 300 行卡死。 |
| 2399 | [#3665](https://github.com/kingToolbox/WindTerm/issues/3665) | OpenCode 在 UTF-8 环境中仍显示转义字符 | 不适用 | [terminal/lib.rs#L235](../../crates/terminal/src/lib.rs#L235) 对普通文字和控制流走同一解析器。原帖未给具体转义序列，仅有 tmux 对照，无法定位是哪项扩展。 |
| 2400 | [#3667](https://github.com/kingToolbox/WindTerm/issues/3667) | 点击发送栏中的一行就发送该行 | 存在 | [editor.rs#L150](../../apps/windterm/src/desktop/editor.rs#L150) 只有单个编辑缓冲区，按 Enter 整体发送，没有逐行点击目标。 |
| 2401 | [#3668](https://github.com/kingToolbox/WindTerm/issues/3668) | 发送面板增加逐行点击发送 | 存在 | [menu.rs#L220](../../apps/windterm/src/desktop/menu.rs#L220) 选择目标后打开单行编辑器，[desktop.rs#L429](../../apps/windterm/src/desktop.rs#L429) 发送完关闭。另一条同类请求也未实现。 |
| 2402 | [#3669](https://github.com/kingToolbox/WindTerm/issues/3669) | 在 SSH 与串口间复用常用交互设置 | 存在 | [config/lib.rs#L104](../../crates/config/src/lib.rs#L104) 按连接保存参数，[menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 没有跨协议选择和切换该类预设的管理界面。 |
| 2403 | [#3670](https://github.com/kingToolbox/WindTerm/issues/3670) | Ubuntu 26.04 显示 3008 起始标记 | 不存在 | [parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 只取标题类 OSC，已用两种结束符验证 3008 起始标记不显示。 |
| 2404 | [#3671](https://github.com/kingToolbox/WindTerm/issues/3671) | 询问今后是否还有更新 | 不适用 | 上游维护安排，不对应具体实现。 |
| 2405 | [#3673](https://github.com/kingToolbox/WindTerm/issues/3673) | 同一二维码在串口显示乱码而 SSH 正常 | 不适用 | [protocol/lib.rs#L210](../../crates/protocol/src/lib.rs#L210) 串口和进程数据都直接送往终端。缺两端实际字节及串口参数，无法证明显示差异来自解码。 |
| 2406 | [#3674](https://github.com/kingToolbox/WindTerm/issues/3674) | 介绍另一个 Rust 终端 OxideTerm | 不适用 | 属于独立项目介绍，没有请求核查某个 WindTerm 现象。 |
| 2407 | [#3676](https://github.com/kingToolbox/WindTerm/issues/3676) | 希望导出高亮规则供其他工具复用 | 存在 | [config/workbench.rs#L43](../../crates/config/src/workbench.rs#L43) 有配对分隔符配置，[desktop/render.rs#L404](../../apps/windterm/src/desktop/render.rs#L404) 没有可序列化、可交换的规则集合。 |
| 2408 | [#3677](https://github.com/kingToolbox/WindTerm/issues/3677) | 远端无响应时双击导致界面冻结 | 不适用 | [desktop.rs#L327](../../apps/windterm/src/desktop.rs#L327) 对已连接会话以零超时轮询。[interaction.rs#L27](../../apps/windterm/src/desktop/interaction.rs#L27) 新建连接时才可能同步等待网络，未确认无响应后双击引起的冻结。 |
| 2409 | [#3679](https://github.com/kingToolbox/WindTerm/issues/3679) | 分享独立终端项目 iTerm | 不适用 | 原帖介绍另一个程序及其功能，无具体缺陷或移植请求。 |
| 2410 | [#3681](https://github.com/kingToolbox/WindTerm/issues/3681) | 崩溃后会话配置被清空 | 不存在 | [config/lib.rs#L286](../../crates/config/src/lib.rs#L286) 新建配置拒绝覆盖，[persistence.rs#L124](../../crates/workbench/src/layout/persistence.rs#L124) 布局另写临时文件，完成同步后才替换，常规保存不清空会话列表。 |
| 2411 | [#3682](https://github.com/kingToolbox/WindTerm/issues/3682) | 希望下载 macOS ARM 版本 | 存在 | [Cargo.toml#L24](../../apps/windterm/Cargo.toml#L24) 提供源码构建入口，未提供可下载的原生 Mac ARM 成品或打包任务。 |
| 2412 | [#3683](https://github.com/kingToolbox/WindTerm/issues/3683) | 下载 34 MB 文件导致当前 SSH 会话断开 | 不存在 | [sftp.rs#L50](../../crates/workbench/src/sftp.rs#L50) 文件客户端与交互通道分离，[transfer.rs#L237](../../crates/workbench/src/transfer.rs#L237) 按实际字节数核对下载。列表大小限制不用于文件载荷。 |
| 2413 | [#3685](https://github.com/kingToolbox/WindTerm/issues/3685) | 询问某下载站是否得到官方认可 | 不适用 | 属于外部站点与上游的关系，不能由 Rust 实现作出判断。 |
| 2414 | [#3686](https://github.com/kingToolbox/WindTerm/issues/3686) | 保存会话发送间隔并在重启后恢复 | 存在 | [editor.rs#L150](../../apps/windterm/src/desktop/editor.rs#L150) 发送是一次性操作，[config/workbench.rs#L43](../../crates/config/src/workbench.rs#L43) 没有周期发送或持久化间隔字段。 |
| 2415 | [#3687](https://github.com/kingToolbox/WindTerm/issues/3687) | 分享另一款 C++ 终端 | 不适用 | 属于第三方项目展示，未提出本项目需补充的明确行为。 |
| 2416 | [#3688](https://github.com/kingToolbox/WindTerm/issues/3688) | 呼吁继续维护和开发 WindTerm | 不适用 | 属于上游维护与社区协作请求，未给出具体功能验收条件。 |
| 2417 | [#3690](https://github.com/kingToolbox/WindTerm/issues/3690) | 某云主机通过应用连不上而系统 SSH 正常 | 不适用 | [pty.rs#L53](../../crates/protocol/src/pty.rs#L53) 虽使用系统 SSH，但附加参数和运行环境可能不同。没有同条件结果可确认该主机问题。 |
| 2418 | [#3691](https://github.com/kingToolbox/WindTerm/issues/3691) | 经 SSH 使用 rz 上传中文文件名乱码 | 不适用 | [transfer/modem.rs#L100](../../crates/workbench/src/transfer/modem.rs#L100) 不支持在已有 SSH 会话中唤起 rz。独立 ZModem 路径由 [transfer/modem.rs#L37](../../crates/workbench/src/transfer/modem.rs#L37) 生成 UTF-8 文件信息。 |
| 2419 | [#3692](https://github.com/kingToolbox/WindTerm/issues/3692) | Windows 新建或修改会话属性后卡死 | 不适用 | [picker.rs#L12](../../apps/windterm/src/desktop/picker.rs#L12) 只从预配置项选择，[menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 无可保存属性的编辑窗口，不存在该操作流程。 |
| 2420 | [#3693](https://github.com/kingToolbox/WindTerm/issues/3693) | ZModem 需要在不同系统间自动转换文件名编码 | 存在 | [transfer/modem.rs#L31](../../crates/workbench/src/transfer/modem.rs#L31) 只接受可转成 Rust 字符串的名称并按 UTF-8 发送，[z.rs#L171](../../crates/workbench/src/transfer/modem/z.rs#L171) 未检测对端编码。未复现原始乱码。 |
| 2421 | [#3695](https://github.com/kingToolbox/WindTerm/issues/3695) | 介绍开源轻量终端 EdgeTerm | 不适用 | 原帖为独立软件展示，未提出具体交互异常或新增功能请求。 |
| 2422 | [#3696](https://github.com/kingToolbox/WindTerm/issues/3696) | SSH 连接串口服务器闪退或菜单多出分号 | 不适用 | [session/lib.rs#L301](../../crates/session/src/lib.rs#L301) 只回送解析器产生的应答，没有固定追加分号的操作。缺设备对话数据，不能判定退出和多余字符的来源。 |
| 2423 | [#3698](https://github.com/kingToolbox/WindTerm/issues/3698) | herdr 多窗格切换与光标定位异常 | 存在 | [desktop.rs#L488](../../apps/windterm/src/desktop.rs#L488) 工作台在本地消费鼠标，[desktop/render.rs#L379](../../apps/windterm/src/desktop/render.rs#L379) 未在窗格内容上绘制远端光标。存在交互缺口，未实测 herdr。 |
| 2424 | [#3699](https://github.com/kingToolbox/WindTerm/issues/3699) | 反馈旧问题在 2.7 中仍出现 | 不适用 | 正文仅有截图，未指明旧问题编号、操作或可核对的异常内容。 |
| 2425 | [#3700](https://github.com/kingToolbox/WindTerm/issues/3700) | 反馈 2.7 仍有某个问题 | 不适用 | 只有标题，没有说明所指问题或复现方式，独立保留记录。 |
| 2426 | [#3701](https://github.com/kingToolbox/WindTerm/issues/3701) | 同步输入时补全内容重复拼接前缀 | 不存在 | [editor.rs#L105](../../apps/windterm/src/desktop/editor.rs#L105) 先在本地替换前缀，补测提交文本无前缀重复。[desktop.rs#L434](../../apps/windterm/src/desktop.rs#L434) 只在提交时向各目标发送同一份完整文本。 |
| 2427 | [#3703](https://github.com/kingToolbox/WindTerm/issues/3703) | 关闭标签后中文输入法无法继续输入 | 存在 | [native.rs#L113](../../apps/windterm/src/desktop/native.rs#L113) 处理文本和按键，未接收独立的输入法预编辑及提交事件。存在原生输入法支持缺口，未确认关闭标签是触发条件。 |
| 2428 | [#3707](https://github.com/kingToolbox/WindTerm/issues/3707) | 取消自动换行后 vi 画面不全 | 不存在 | [screen.rs#L273](../../crates/terminal/src/screen.rs#L273) 关闭换行时只覆盖末列，不缩短视口。Vim 关闭换行的上下翻页回放均显示完整编辑区。 |
| 2429 | [#3708](https://github.com/kingToolbox/WindTerm/issues/3708) | SSH 连接特定交换机时崩溃 | 不适用 | [pty.rs#L53](../../crates/protocol/src/pty.rs#L53) 与上游连接实现不同。仅有交换机型号和版本，缺失败阶段及对应的进程状态，无法认定同一崩溃。 |
| 2430 | [#3711](https://github.com/kingToolbox/WindTerm/issues/3711) | armbian-config 等 TUI 画面加载不完整 | 不适用 | [parser.rs#L342](../../crates/terminal/src/parser.rs#L342) 有线框字符支持，普通 whiptail 菜单回放正常。缺原程序控制流，不能将菜单样本直接等同于该界面。 |
| 2431 | [#3712](https://github.com/kingToolbox/WindTerm/issues/3712) | 希望为苹果芯片提供原生构建 | 存在 | [Cargo.toml#L1](../../Cargo.toml#L1) 为源码工作区，未提供 Apple Silicon 安装包或相应自动发布配置。 |
| 2432 | [#3713](https://github.com/kingToolbox/WindTerm/issues/3713) | 询问仓库是否仍有人维护 | 不适用 | 仅询问原仓库状态，没有软件行为可比较。 |
| 2433 | [#3714](https://github.com/kingToolbox/WindTerm/issues/3714) | tmux 新建或删除会话后管理列表不刷新 | 存在 | [pty.rs#L31](../../crates/protocol/src/pty.rs#L31) 仅执行创建或附加命名会话，没有控制模式的列表订阅、刷新或终止会话面板。 |
| 2434 | [#3715](https://github.com/kingToolbox/WindTerm/issues/3715) | Windows SSH 交互后冻结并出现访问异常 | 不适用 | 原报告涉及上游专有交互链，[pty.rs#L53](../../crates/protocol/src/pty.rs#L53) 使用外部系统程序，缺对应组件和同一异常栈。 |
| 2435 | [#3716](https://github.com/kingToolbox/WindTerm/issues/3716) | Ctrl+W 会关闭标签且不能改绑 | 存在 | [desktop.rs#L411](../../apps/windterm/src/desktop.rs#L411) 在文件面板处理前先匹配快捷键，[desktop.rs#L713](../../apps/windterm/src/desktop.rs#L713) 固定映射关闭标签。仅剩最后一个标签时有保护。 |
| 2436 | [#3717](https://github.com/kingToolbox/WindTerm/issues/3717) | 改变窗口或分屏尺寸时连接可能中断 | 存在 | [desktop.rs#L306](../../apps/windterm/src/desktop.rs#L306) 按行列对比尺寸。单独改宽、改高的 PTY 补测均保持连接，但 [session/lib.rs#L390](../../crates/session/src/lib.rs#L390) 在底层调整尺寸报错时直接停止会话，仍有条件性断开路径。 |
| 2437 | [#3719](https://github.com/kingToolbox/WindTerm/issues/3719) | macOS 长粘贴触发 PTY 暂时不可写 | 不适用 | [pty.rs#L99](../../crates/protocol/src/pty.rs#L99) 使用独立写线程，写队列满时 [desktop.rs#L362](../../apps/windterm/src/desktop.rs#L362) 会重试。底层写入错误仍会传回会话。[tests/channels.rs#L197](../../crates/protocol/tests/channels.rs#L197) 验证了大写入，未覆盖 macOS 上的临时错误。 |
| 2438 | [#3720](https://github.com/kingToolbox/WindTerm/issues/3720) | 提醒某仿冒站点有异常下载 | 不适用 | 涉及第三方网站和分发渠道，不涉及 Rust 终端的运行路径。未对站点作独立判定。 |
| 2439 | [#3721](https://github.com/kingToolbox/WindTerm/issues/3721) | 推荐替代软件 VsTerm | 不适用 | 属于第三方产品推荐，没有给出可单独核查的 WindTerm 问题。 |
| 2440 | [#3723](https://github.com/kingToolbox/WindTerm/issues/3723) | 特定输入窗口的问题（细节略） | 不适用 | 原文用图片指代特定窗口，[menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 没有对应操作，未给出可单独复核的通用行为。 |
| 2441 | [#3724](https://github.com/kingToolbox/WindTerm/issues/3724) | 希望提供水平滚动快捷键 | 存在 | [workbench/content.rs#L178](../../crates/workbench/src/content.rs#L178) 只按行改变视口，[desktop.rs#L701](../../apps/windterm/src/desktop.rs#L701) 没有横向移动动作。关闭换行也不会创建水平滚动缓冲区。 |
| 2442 | [#3725](https://github.com/kingToolbox/WindTerm/issues/3725) | 希望接入多种 AI 模型并自动判断和执行 | 存在 | [config/workbench.rs#L9](../../crates/config/src/workbench.rs#L9) 是固定操作集，没有模型配置、推理或自动执行流程。 |
| 2443 | [#3726](https://github.com/kingToolbox/WindTerm/issues/3726) | 询问为何停止更新 | 不适用 | 属于原项目维护安排，不对应代码中的缺陷或功能。 |
| 2444 | [#3728](https://github.com/kingToolbox/WindTerm/issues/3728) | CLI 单次输出过长后无法回看开头 | 存在 | [terminal/lib.rs#L31](../../crates/terminal/src/lib.rs#L31) 主屏默认只保留 2000 行，[terminal/lib.rs#L189](../../crates/terminal/src/lib.rs#L189) 备用屏不保留历史。超出容量的旧行无法回看。 |
| 2445 | [#3729](https://github.com/kingToolbox/WindTerm/issues/3729) | 日志需要及时落盘并能指定程序打开 | 存在 | [session/logging.rs#L92](../../crates/session/src/logging.rs#L92) 逐批写文件但未逐批强制同步到磁盘。[menu.rs#L8](../../apps/windterm/src/desktop/menu.rs#L8) 没有打开日志目录或指定分析程序的操作。 |
| 2446 | [#3730](https://github.com/kingToolbox/WindTerm/issues/3730) | 展示替代终端 Nexterm 并征求意见 | 不适用 | 主要诉求是试用另一个项目。提到的专注模式退出没有触发步骤，[desktop.rs#L637](../../apps/windterm/src/desktop.rs#L637) 由显式动作切换。 |
| 2447 | [#3731](https://github.com/kingToolbox/WindTerm/issues/3731) | 分享选用 Motty 的体验 | 不适用 | 对其他终端的使用评价，未提出 WindTerm 的具体问题。 |
| 2448 | [#3732](https://github.com/kingToolbox/WindTerm/issues/3732) | 网站演示区域点击后出现意外下载 | 不适用 | 属于外部网页行为，[main.rs#L38](../../apps/windterm/src/main.rs#L38) 没有加载此网页或演示内容的启动步骤。 |
| 2449 | [#3733](https://github.com/kingToolbox/WindTerm/issues/3733) | Codex CLI 的 OSC 7501 状态标记原样显示 | 不存在 | [parser.rs#L199](../../crates/terminal/src/parser.rs#L199) 静默忽略该 OSC。将状态标记夹在两个字符之间，BEL 和 ST 结束时均只留下两侧字符。 |
| 2450 | [#3734](https://github.com/kingToolbox/WindTerm/issues/3734) | 推荐 verbterm | 不适用 | 原帖为其他产品的简短评价，无操作、故障或新增功能请求。 |
| 2451 | [#3736](https://github.com/kingToolbox/WindTerm/issues/3736) | Linux 拔掉 USB 串口后界面卡死且内存增长 | 不存在 | [protocol/lib.rs#L261](../../crates/protocol/src/lib.rs#L261) 遇到 EOF 或普通错误退出读取，[protocol/lib.rs#L112](../../crates/protocol/src/lib.rs#L112) 限制队列长度。虚拟串口断开后工作台能打开命令面板并正常退出，未测实体热拔。 |
| 2452 | [#3738](https://github.com/kingToolbox/WindTerm/issues/3738) | 使用求助但未说明具体问题 | 不适用 | 标题与正文没有指出操作对象、预期结果或异常现象。 |
| 2453 | [#3739](https://github.com/kingToolbox/WindTerm/issues/3739) | Windows 外壳扩展与附带的运行库冲突 | 不适用 | [desktop/explorer.rs#L25](../../apps/windterm/src/desktop/explorer.rs#L25) 使用自绘列表，[Cargo.toml#L27](../../apps/windterm/Cargo.toml#L27) 未打包报告中的运行库与资源管理器扩展组合。 |
| 2454 | [#3741](https://github.com/kingToolbox/WindTerm/issues/3741) | 断开的网络盘导致每次 SSH 连接冻结 | 不存在 | [interaction.rs#L27](../../apps/windterm/src/desktop/interaction.rs#L27) 启动会话时不枚举盘符，[desktop/explorer.rs#L27](../../apps/windterm/src/desktop/explorer.rs#L27) 仅在首次打开面板时访问工作目录。未验证工作目录本身位于失联盘的情况。 |
| 2455 | [#3742](https://github.com/kingToolbox/WindTerm/issues/3742) | Windows 执行 rz 时因外壳扩展冲突崩溃 | 不适用 | [transfer/modem.rs#L100](../../crates/workbench/src/transfer/modem.rs#L100) 仅支持独立串口或 TCP 任务，不会在 SSH 中触发原版文件选择器及其扩展加载链。 |
| 2456 | [#3743](https://github.com/kingToolbox/WindTerm/issues/3743) | 分享改用 NyaTerm 的体验 | 不适用 | 为替代软件推荐与主观体验，没有具体待核查的程序行为。 |
