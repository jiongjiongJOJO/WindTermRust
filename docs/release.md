# WindTermRust 发布与平台构建

本仓库的发布工作流位于 `.github/workflows/release.yml`。它在测试通过后按目标平台和 CPU 架构构建，并将每个组合单独上传为 Actions artifact。版本发布由 `v*` 标签触发，手动运行工作流也可以用于检查构建而不创建发布页。

## 支持矩阵

| 平台 | Rust target | 构建环境 | 产物 |
| --- | --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | Ubuntu | `.deb`、`.rpm`、`.flatpak`、`.tar.gz` |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | Ubuntu + `cross` | `.deb`、`.rpm`、`.flatpak`、`.tar.gz` |
| macOS Intel | `x86_64-apple-darwin` | `macos-13` | `WindTermRust.app`、`.zip` |
| macOS Apple Silicon | `aarch64-apple-darwin` | `macos-14` | `WindTermRust.app`、`.zip` |
| Windows x64 | `x86_64-pc-windows-msvc` | Windows | Inno Setup `.exe`、`.zip` |
| Windows ARM64 | `aarch64-pc-windows-msvc` | Windows | Inno Setup `.exe`、`.zip` |

所有桌面构建都启用 Cargo 的 `native` feature。Linux ARM64 使用 `cross` 进行交叉编译。Flatpak 清单使用已经由 Cargo 构建的本地二进制作为输入，避免在 Flatpak 沙箱内再次解析依赖。发布机需要安装对应的 Flatpak runtime 和 `flatpak-builder`，否则仍会保留 deb、rpm 与压缩包产物。

## 工作流用法

1. 先在本地运行 `cargo test --workspace --locked`。
2. 将版本写入 Cargo workspace 的 `version`，提交后创建形如 `v0.1.0` 的标签。
3. GitHub Actions 先运行 workspace 测试，再并行运行六个矩阵项。
4. 每个矩阵项上传带平台和架构名称的 artifact。标签构建完成后，发布 job 将这些文件附加到同名 GitHub Release。

工作流只使用 Actions 提供的短期发布授权来上传 Release，不把授权内容写入仓库、artifact 或日志。构建日志中不得打印任何授权值、签名材料或私有配置。

## Linux 打包

`scripts/package-linux.sh` 负责构建和组装 Linux 产物。它使用以下清单

- `packaging/deb/control`
- `packaging/deb/windterm.desktop`
- `packaging/rpm/windterm.spec`
- `packaging/flatpak/io.github.windterm.WindTermRust.yml`

在 Debian/Ubuntu 上安装 `dpkg-deb`，在 Fedora/RHEL 上安装 `rpmbuild`。两者缺一时脚本仍会生成 tarball。需要 Flatpak 时安装 `flatpak`、`flatpak-builder`、GNOME 运行时和 SDK，然后执行

```sh
BUILD_FLATPAK=1 scripts/package-linux.sh \
  x86_64-unknown-linux-gnu 0.1.0 dist
```

ARM64 的 Flatpak bundle 要在支持 ARM64 runtime 的构建机上生成。发布工作流会把 `aarch64` 目标架构传给 `flatpak-builder`，同一份清单也可用于 `x86_64`。

## macOS app

`scripts/package-macos.sh` 创建标准 `WindTermRust.app`，包含 `Info.plist`、`PkgInfo`、可执行文件和 README，并以 `ditto` 生成可分发 zip。示例

```sh
scripts/package-macos.sh x86_64-apple-darwin 0.1.0 dist
scripts/package-macos.sh aarch64-apple-darwin 0.1.0 dist
```

脚本默认不签名，适合本地验证。发布时由维护者在 CI 的受控签名环境中提供签名身份，脚本只把该身份传给 `codesign`，不回显其值。公证和 Apple 账号配置属于发布环境设置，仓库不保存相关材料。

## Windows 安装器

`packaging/windows/windterm.iss` 是 Inno Setup 清单，`scripts/package-windows.ps1` 先构建原生 target，再生成 zip。检测到 `ISCC.exe` 时还会生成 Inno Setup 安装器，否则只跳过安装器并保留 zip。示例

```powershell
.\scripts\package-windows.ps1 -Target x86_64-pc-windows-msvc -Version 0.1.0
.\scripts\package-windows.ps1 -Target aarch64-pc-windows-msvc -Version 0.1.0
```

Windows ARM64 安装器使用同一安装目录和快捷方式定义，二进制本身是 `aarch64-pc-windows-msvc` 架构。代码签名不在脚本中强制执行，发布环境可在产物生成后使用组织自己的签名流程。

## 本地检查

```sh
cargo test --workspace --locked
cargo fmt --all -- --check
scripts/package-linux.sh x86_64-unknown-linux-gnu 0.1.0 dist
scripts/package-macos.sh aarch64-apple-darwin 0.1.0 dist   # 仅 macOS
```

Linux 的交叉编译需要先安装目标工具链并将 `CARGO_CMD=cross` 传给 Linux 脚本。Windows 脚本需在 PowerShell 中运行，macOS 脚本需在 macOS 上运行。平台打包未改变 Cargo workspace 的测试入口，发布前仍以 `cargo test --workspace --locked` 的结果为准。

