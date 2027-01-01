# WindTermRust GUI 合并交接

## 当前总目标与验收标准

将 919f3ee 的 egui 桌面改版和两处 Windows 修复合入 main，删除已完成的设计方案文档。以 origin/main 的 010ea33 为基线，主分支新增一个压缩提交，Windows x64 Release 可启动，工作区全部适用测试通过。

## 已完成改动清单

- 919f3ee 已实现无参数启动 GUI、三栏工作台和显式离线转换入口，移除 TUI。入口位于 apps/windterm/src/main.rs，桌面实现在 apps/windterm/src/gui/。
- crates/workbench/src/files.rs 的 LocalFileBrowser::join_path 和 has_root_prefix 识别普通盘符或共享路径与规范化根目录的前缀差异，保留 canonical_in_root 检查。
- crates/workbench/tests/workbench.rs 增加 absolute_paths_accept_children_but_reject_sibling_directories，检查目录内访问、文件创建与删除及越界拒绝。
- crates/protocol/tests/channels.rs 的 drain_until_closed 和 child_status_follows_the_last_byte_even_on_immediate_exit 使用 Terminal 解析器应答 Windows 伪终端光标查询。
- 删除 docs 下已完成的 GUI 重构方案，更新 HANDOFF.md，移除失效的方案链接。

## 已运行验证与真实结果

- 原版 919f3ee 在 Windows 上有 95 项通过，2 项失败，分别为 OutsideRoot 和 exit deadline。另有 18 项受 Unix 条件编译限制。
- 修复副本运行 cargo test --workspace --locked --all-features --no-fail-fast，98 项全部通过，包含 8 项 GUI 测试。两项原失败测试和新增测试分别独立复跑 10 次，30 次全部通过。
- cargo build --locked --release -p windterm --features native --target x86_64-pc-windows-msvc 通过。便携包无参数、--gui、--window 均能启动，窗口有响应，正常关闭后退出码 0。快照、HTML 与无效模式检查通过。
- cargo check --workspace --locked --all-targets --all-features --target 分别指定 aarch64-apple-darwin 和 x86_64-apple-darwin 均通过。没有在 macOS 上链接或运行。

## 未完成事项与下一步第一条指令

1. 先执行 git status --short --branch 和 git log -1 --oneline main，核对本地主分支的合并状态。
2. 需要再次验证时，在没有其他并行编译的情况下执行 cargo test --workspace --locked --all-features --no-fail-fast。
3. 本轮范围为本地提交和压缩合并。远端发布及 macOS 真机验证不在本轮范围内。

## 关键约束与已排雷结论

- Windows 的普通绝对路径和规范化路径可指向同一目录，不能仅按原始前缀判定。未使用真实网络共享验证 UNC 路径。
- 伪终端测试保留原有 5,000 次输出、末尾标记、退出码和时间限制。大量并行编译时曾遇到 5 秒超时，分块输出仍可能超时，最终保留原始输出量。
- 便携包、日志和 VERIFICATION.md 位于本机 target/verify-919f3ee/，未纳入版本库。清理构建缓存前先保留需要的产物。
