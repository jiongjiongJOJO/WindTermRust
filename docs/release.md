# WindTermRust 发布与平台构建

[发布工作流](../.github/workflows/release.yml) 使用 Rust 1.85.0 和仓库的 `Cargo.lock`，六个桌面目标默认包含 egui，保留空的 `native` 特性兼容旧构建命令。每次发布应有 6 组 Actions artifact，共 14 个可下载文件。本文描述构建要求和验收方法，实际发布结果以对应标签的工作流记录为准。

## 支持矩阵

| 平台 | Rust target | GitHub 运行器 | 每组发布文件 |
| --- | --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | `ubuntu-24.04` | deb、rpm、Flatpak、tar.gz |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | `ubuntu-24.04-arm` | deb、rpm、Flatpak、tar.gz |
| macOS Intel | `x86_64-apple-darwin` | `macos-15-intel` | 含 `WindTermRust.app` 的 zip |
| macOS Apple Silicon | `aarch64-apple-darwin` | `macos-15` | 含 `WindTermRust.app` 的 zip |
| Windows x64 | `x86_64-pc-windows-msvc` | `windows-latest` | Inno Setup 安装器、便携 zip |
| Windows ARM64 | `aarch64-pc-windows-msvc` | `windows-latest` | Inno Setup 安装器、便携 zip |

Linux 和 macOS 使用对应架构的原生运行器。Linux 任务会比对 DEB 和 tar.gz 中的程序、核对 RPM 文件列表，并在 Xvfb 中启动窗口。Windows ARM64 使用 MSVC 的 `amd64_arm64` 交叉工具链。Linux 的 deb、tar.gz 和 Flatpak 文件名使用 `amd64` 或 `arm64`，RPM 使用 `x86_64` 或 `aarch64`。Windows 文件名使用 `x64` 或 `arm64`。

## 验证与发布

1. 修改根目录 `Cargo.toml` 中的 `[workspace.package].version`，同步 `Cargo.lock`。使用三段数字版本，例如 `0.1.0`。本地执行下方检查。
2. PR 运行脚本语法检查和 workspace 测试，分别覆盖默认配置和启用桌面功能的配置。手动运行 `build-and-release` 可以演练完整矩阵，包括从标签手动运行的情况。手动执行只上传 Actions artifact，保留 14 天。
3. 发布前检查项目许可信息。README 中的上游说明不能作为本仓库的许可声明。当前 RPM 和 Flatpak 元数据使用 `LicenseRef-Unknown`，应在项目确认许可后同步更新。
4. 推送与工作区版本一致的标签，例如 `v0.1.0`。工作流监听 `v*`，标签和版本不一致时提前失败。只有标签推送会创建或更新同名 GitHub Release，并覆盖同名附件。
5. [文件清单脚本](../scripts/release-assets.sh) 在每个目标上传前和发布前分别核对文件名和大小。任一必需文件缺失或为空都会中断流程。macOS 的应用目录只随 zip 分发，避免合并时两个同名目录互相覆盖。

工作流只使用 Actions 提供的短期发布授权来上传 Release，不把授权内容写入仓库、artifact 或日志。构建日志中不得打印任何授权值、签名材料或私有配置。

## Linux 打包

在 Ubuntu 24.04 上安装编译环境及打包工具。运行下面的命令会在当前用户下配置 Flathub。`FLATPAK_REMOTE` 让构建器按[清单](../packaging/flatpak/io.github.windterm.WindTermRust.yml)安装对应架构的 GNOME Platform 和 SDK。清单当前使用 50 分支。

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config dpkg-dev rpm flatpak flatpak-builder desktop-file-utils
flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
BUILD_FLATPAK=1 FLATPAK_REMOTE=flathub scripts/package-linux.sh x86_64-unknown-linux-gnu 0.1.0 dist
scripts/release-assets.sh 0.1.0 x86_64-unknown-linux-gnu
```

ARM64 主机将上面两处 target 换成 `aarch64-unknown-linux-gnu`。脚本使用 Cargo 编译出的可执行文件和随附的桌面入口、图标、AppStream 元数据。Flatpak 允许网络连接，程序在沙箱内运行，可用的本地命令和设备取决于运行时及沙箱权限。

运行 tar.gz 中的程序时，需自行安装与 `packaging/deb/control` 或 `packaging/rpm/windterm.spec` 对应的运行库。

本地始终生成 tar.gz。检测到 `dpkg-deb` 时生成 deb，原生构建还可通过 `dpkg-shlibdeps` 推导运行库版本。检测到 `rpmbuild` 时生成 RPM。默认检测到两项 Flatpak 工具后尝试构建，缺少运行时会报错。`BUILD_FLATPAK=0` 跳过该步骤，`BUILD_FLATPAK=1` 要求完成该步骤。仅需跨架构构建二进制和常规包时，可以安装 `cross` 并设置 `CARGO_CMD=cross BUILD_FLATPAK=0`。完整发布需在对应架构上运行 Flatpak 构建。

## macOS 应用

使用安装了 Xcode 命令行工具和对应 Rust target 的 Mac。按主机架构选择一条命令。

```sh
scripts/package-macos.sh x86_64-apple-darwin 0.1.0 dist
scripts/package-macos.sh aarch64-apple-darwin 0.1.0 dist
```

脚本使用 `lipo` 和 `plutil` 检查架构和 `Info.plist`，再用 `ditto` 生成并检查 zip。双击应用时启动器传入 `--window`。命令行入口仍为 `WindTermRust.app/Contents/MacOS/windterm`。

脚本默认不签名，适合本地验证。发布时由维护者在 CI 的受控签名环境中提供签名身份，脚本只把该身份传给 `codesign`，不回显其值。公证和 Apple 账号配置属于发布环境设置，仓库不保存相关材料。

## Windows 安装器和便携版

使用 PowerShell、MSVC C++ 构建工具和对应 Rust target。安装 Inno Setup 6.3 或更新的 6.x 版本，将 `ISCC.exe` 加入 PATH 或安装到默认目录。构建 ARM64 时还需要 ARM64 编译工具和 Windows SDK。

```powershell
.\scripts\package-windows.ps1 -Target x86_64-pc-windows-msvc -Version 0.1.0 -RequireInstaller
.\scripts\package-windows.ps1 -Target aarch64-pc-windows-msvc -Version 0.1.0 -RequireInstaller
```

[安装器清单](../packaging/windows/windterm.iss) 按目标选择 `x64compatible` 或 `arm64`。开始菜单和桌面快捷方式打开窗口。解压便携 zip 后双击 `WindTermRust.cmd`，也可以运行 `windterm.exe --window`。本地省略 `-RequireInstaller` 时找不到 Inno Setup 仍可保留 zip，`-SkipInstaller` 只生成便携包。

Windows ARM64 安装器使用同一安装目录和快捷方式定义，二进制本身是 `aarch64-pc-windows-msvc` 架构。代码签名不在脚本中强制执行，发布环境可在产物生成后使用组织自己的签名流程。

## 本地检查与验收

```bash
for script in scripts/*.sh; do bash -n "$script" || exit 1; done
shellcheck scripts/*.sh
actionlint .github/workflows/release.yml
desktop-file-validate packaging/deb/*.desktop packaging/flatpak/*.desktop
appstreamcli validate --no-net packaging/flatpak/*.metainfo.xml
cargo test --workspace --locked
cargo test --workspace --locked --all-features
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

```powershell
$errors = $null
$null = [System.Management.Automation.Language.Parser]::ParseFile(
    (Resolve-Path scripts/package-windows.ps1).Path, [ref]$null, [ref]$errors)
if ($errors.Count) { throw ($errors -join [Environment]::NewLine) }
```

将六组 artifact 的文件合并到仓库根目录的 `dist/` 后，运行 `scripts/release-assets.sh 0.1.0`。在各架构实机上检查包内文件和架构，安装后打开桌面入口，确认能显示窗口。Linux 可用 `dpkg-deb -I`、`rpm -qpi` 和 `tar -tzf` 检查包，用 `flatpak install --user <文件路径>` 安装后运行 `flatpak run io.github.windterm.WindTermRust --window`。Windows 同时验证便携版、安装器和卸载，macOS 解压后从 Finder 打开应用。
