# CCometixLine

[English](README.md) | [中文](README.zh.md)

基于 Rust 的高性能 Claude Code 状态栏工具，集成 Git 信息、使用量跟踪、交互式 TUI 配置和 Claude Code 补丁工具。

![Language:Rust](https://img.shields.io/static/v1?label=Language&message=Rust&color=orange&style=flat-square)
![License:MIT](https://img.shields.io/static/v1?label=License&message=MIT&color=blue&style=flat-square)

> **Fork 说明** — 本仓库是 [Haleclipse/CCometixLine](https://github.com/Haleclipse/CCometixLine)（基于 v1.1.2）的维护分支，npm 包名为 `@yatotm/ccline`。相对上游 v1 的改动：
> - **用量段** 从 Claude Code 状态栏输入的 `rate_limits` 读取七天和五小时已用比例（`7d% 5h%`），不读取 Claude 登录凭据，也不请求额度接口。可选的 CodexBar 跨机显示默认关闭。
> - **上下文窗口** 优先使用 Claude Code 原生 `context_window` 字段（`context_window_size`、`current_usage`、`used_percentage`），支持 1M 自动识别、Fable/Mythos 默认 1M，以及阈值动态变色（`≥60%` 黄色、`≥80%` 红色）。
> - **Prompt Cache 与 Claude Code 2.1.x 新字段**：新增 `Cache` 段显示缓存剩余保鲜时间与命中率；`Model` 段显示推理强度（`Low`/`Med`/`High`/`xHigh`/`Max`）、fast mode 与当前子代理；`Git` 段支持 worktree 标记并合并为单次 `git status --porcelain=v2 --branch`（Windows 隐藏黑窗）；`Session` 显示 `/rename` 会话名（可在配置中通过 `show_name = false` 关闭）；`OutputStyle` 显示 Vim 模式。
> - **窄终端按需双行/多行显示**：读取 `COLUMNS` 并在终端变窄时按段优雅换行，宽屏保持单行不变。
> - **Windows 图标**：使用系统自带字体（未安装 Nerd Font）的 cmd/PowerShell 下，图标自动退回主题的 emoji 版本而不是显示 `?`；已安装 Nerd Font 时，把 BMP 之外的 Material Design 图标替换为 BMP 内等价图标。可用 `CCLINE_NERD_FONT=1` / `0` 强制指定；`ccline --install-font` 可为 Windows Terminal 安装内置的 Nerd Font 符号字体。
> - **默认配置** 为 `cometix` 主题且所有段落启用。
> - 单字段容错反序列化（兼容字符串 `model`、浮点毫秒、缺失/`null` 字段）。

## 离线订阅额度

[Claude Code 状态栏](https://code.claude.com/docs/en/statusline#rate-limit-usage)在会话收到首次响应后才可能提供额度，两个窗口可独立缺失。CC Line 在各自的 `CLAUDE_CONFIG_DIR` 下用 `ccline/.native_usage.json` 共享本机各终端的读数，默认目录为 `~/.claude`。缺少有效记录时显示 `--`，已知五小时窗口到期后显示已用 `0%`，等待下次真实响应确定新截止时间。周额度后的日期沿用原来的本地时间格式。

旧配置的 `api_base_url`、`cache_duration`、`timeout` 不再生效。旧版 `.api_usage_cache.json` 保留原样，不用来填补缺失数据。

同一订阅的多台设备可在用量段的 `[segments.options]` 设置 `codexbar_sync = true`，也可直接使用 `ccline --codexbar`。这两种方式都允许配套的 CodexBar 和探针通过用户配置的中枢交换额度。CC Line 仅读取本地的 `codexbar-usage/claude-quota.json`，不自行联网。未使用 CodexBar 时无需任何配置。不同订阅应使用不同配置目录，不要把它们放入同一同步组。

## 截图

![CCometixLine](assets/img1.png)

状态栏显示：模型 | 目录 | Git 分支状态 | 上下文窗口信息

## 特性

### 核心功能
- **Git 集成** 显示分支、状态和跟踪信息
- **模型显示** 简化的 Claude 模型名称
- **使用量跟踪** 基于转录文件分析  
- **目录显示** 显示当前工作空间
- **简洁设计** 使用 Nerd Font 图标

### 交互式 TUI 功能
- **交互式主菜单** 无输入时直接执行显示菜单
- **TUI 配置界面** 实时预览配置效果
- **主题系统** 多种内置预设主题
- **段落自定义** 精细化控制各段落
- **配置管理** 初始化、检查、编辑配置

### Claude Code 增强
- **禁用上下文警告** 移除烦人的"Context low"消息
- **启用详细模式** 增强输出详细信息
- **稳定补丁器** 适应 Claude Code 版本更新
- **自动备份** 安全修改，支持轻松恢复

## 安装

### 快速安装（推荐）

通过 npm 安装（适用于所有平台）：

```bash
# 全局安装
npm install -g @yatotm/ccline

# 或使用 yarn
yarn global add @yatotm/ccline

# 或使用 pnpm
pnpm add -g @yatotm/ccline
```

使用镜像源加速下载：
```bash
npm install -g @yatotm/ccline --registry https://registry.npmmirror.com
```

安装后：
- ✅ 全局命令 `ccline` 可在任何地方使用
- ⚙️ 按照下方提示进行配置以集成到 Claude Code
- 🎨 运行 `ccline -c` 打开配置面板进行主题选择

### Claude Code 配置

添加到 Claude Code `settings.json`：

**跨平台通用（推荐）**
```json
{
  "statusLine": {
    "type": "command",
    "command": "~/.claude/ccline/ccline",
    "padding": 0
  }
}
```

> **Windows 用户注意：** 从 Claude Code v2.1.47+ 开始，Windows 上支持 Unix 风格路径解析。`~` 符号会自动展开为您的用户主目录。**请勿使用 `%USERPROFILE%`** — 它在 v2.1.47+ 版本中不再可靠。
> - 推荐：`~/.claude/ccline/ccline`（跨平台通用）
> - 备选：`"ccline"`（需要 npm 全局安装）

**后备方案 (npm 安装):**
```json
{
  "statusLine": {
    "type": "command",
    "command": "ccline",
    "padding": 0
  }
}
```
*如果 npm 全局安装已在 PATH 中可用，则使用此配置*

### Windows：显示真正的 Nerd Font 图标（可选）

Windows 自带字体里没有 Nerd Font 字形，所以 ccline 在 Windows 上默认显示 emoji 图标。想在 Windows Terminal（Win11 下 cmd/PowerShell 的默认宿主）里看到原版图标，执行一次：

```powershell
ccline --install-font
```

它会把内置的 [Symbols Nerd Font Mono](https://github.com/ryanoasis/nerd-fonts)（MIT，见 `assets/fonts/`）安装到当前用户（无需管理员），并通过 Windows Terminal fragment 给 Command Prompt / PowerShell 配置加上该字体作为回退（需要 Windows Terminal 1.20+）。重启 Windows Terminal 后 ccline 会自动切换到 Nerd Font 图标。其他终端或 profile 请手动把字体设为 `Cascadia Mono, Symbols Nerd Font Mono`。

### 更新

```bash
npm update -g @yatotm/ccline
```

<details>
<summary>手动安装（点击展开）</summary>

或者从 [Releases](https://github.com/yatotm/CCometixLine/releases) 手动下载：

#### Linux

#### 选项 1: 动态链接版本（推荐）
```bash
mkdir -p ~/.claude/ccline
wget https://github.com/yatotm/CCometixLine/releases/latest/download/ccline-linux-x64.tar.gz
tar -xzf ccline-linux-x64.tar.gz
cp ccline ~/.claude/ccline/
chmod +x ~/.claude/ccline/ccline
```
*系统要求: Ubuntu 22.04+, CentOS 9+, Debian 11+, RHEL 9+ (glibc 2.35+)*

#### 选项 2: 静态链接版本（通用兼容）
```bash
mkdir -p ~/.claude/ccline
wget https://github.com/yatotm/CCometixLine/releases/latest/download/ccline-linux-x64-static.tar.gz
tar -xzf ccline-linux-x64-static.tar.gz
cp ccline ~/.claude/ccline/
chmod +x ~/.claude/ccline/ccline
```
*适用于任何 Linux 发行版（静态链接，无依赖）*

#### macOS (Intel)

```bash  
mkdir -p ~/.claude/ccline
wget https://github.com/yatotm/CCometixLine/releases/latest/download/ccline-macos-x64.tar.gz
tar -xzf ccline-macos-x64.tar.gz
cp ccline ~/.claude/ccline/
chmod +x ~/.claude/ccline/ccline
```

#### macOS (Apple Silicon)

```bash
mkdir -p ~/.claude/ccline  
wget https://github.com/yatotm/CCometixLine/releases/latest/download/ccline-macos-arm64.tar.gz
tar -xzf ccline-macos-arm64.tar.gz
cp ccline ~/.claude/ccline/
chmod +x ~/.claude/ccline/ccline
```

#### Windows

```powershell
# 创建目录并下载
New-Item -ItemType Directory -Force -Path "$env:USERPROFILE\.claude\ccline"
Invoke-WebRequest -Uri "https://github.com/yatotm/CCometixLine/releases/latest/download/ccline-windows-x64.zip" -OutFile "ccline-windows-x64.zip"
Expand-Archive -Path "ccline-windows-x64.zip" -DestinationPath "."
Move-Item "ccline.exe" "$env:USERPROFILE\.claude\ccline\"
```

</details>

### 从源码构建

```bash
git clone https://github.com/yatotm/CCometixLine.git
cd CCometixLine
cargo build --release
cp target/release/ccometixline ~/.claude/ccline/ccline
```

## 使用

### 主题覆盖

```bash
# 临时使用指定主题（覆盖配置文件设置）
ccline --theme cometix
ccline --theme minimal
ccline --theme gruvbox
ccline --theme nord
ccline --theme powerline-dark

# 或使用 ~/.claude/ccline/themes/ 目录下的自定义主题
ccline --theme my-custom-theme
```

## 默认段落

首次安装默认使用 `cometix` 主题（Nerd Font 图标）并启用全部段落：
`模型 | 目录 | Git | 上下文窗口 | 缓存 | 用量 | 花费 | 会话 | 输出风格`

### Git 状态指示器

- 带 Nerd Font 图标的分支名
- 状态：`✓` 清洁，`●` 有更改，`⚠` 冲突
- 远程跟踪：`↑n` 领先，`↓n` 落后

### 模型显示

显示简化的 Claude 模型名称：
- `claude-3-5-sonnet` → `Sonnet 3.5`
- `claude-4-sonnet` → `Sonnet 4`

### 上下文窗口显示

基于转录文件分析的令牌使用百分比，包含上下文限制跟踪。

## 配置

CCometixLine 支持通过 TOML 文件和交互式 TUI 进行完整配置：

- **配置文件**: `~/.claude/ccline/config.toml`
- **交互式 TUI**: `ccline --config` 实时编辑配置并预览效果
- **主题文件**: `~/.claude/ccline/themes/*.toml` 自定义主题文件
- **自动初始化**: `ccline --init` 创建默认配置

### 可用段落

所有段落都支持配置：
- 启用/禁用切换
- 自定义分隔符和图标
- 颜色自定义
- 格式选项

支持的段落：目录、Git、模型、使用量、时间、成本、输出样式

### 模型配置 (`models.toml`)

文件位置：`~/.claude/ccline/models.toml`（首次运行时自动创建）

此文件配置模型 ID 的显示名称及其上下文窗口限制。Claude 模型（Sonnet、Opus、Haiku）会自动识别并提取版本号，此文件仅用于覆盖默认行为或添加第三方模型支持。

```toml
# 模型条目：基于模型 ID 的子字符串匹配
# 优先级高于内置 Claude 模型识别
[[models]]
pattern = "glm-4.5"
display_name = "GLM-4.5"
context_limit = 128000

[[models]]
pattern = "kimi-k2"
display_name = "Kimi K2"
context_limit = 128000

# 上下文修饰符：独立匹配，可与模型条目组合使用
# 覆盖 context_limit 并将 display_suffix 追加到显示名称
# 例如：模型 "Opus 4" + 修饰符 " 1M" = "Opus 4 1M"
[[context_modifiers]]
pattern = "[1m]"
display_suffix = " 1M"
context_limit = 1000000
```


## 系统要求

- **Git**: 版本 1.5+ (推荐 Git 2.22+ 以获得更好的分支检测)
- **终端**: 必须支持 Nerd Font 图标正常显示
  - 安装 [Nerd Font](https://www.nerdfonts.com/) 字体
  - 中文用户推荐: [Maple Font](https://github.com/subframe7536/maple-font) (支持中文的 Nerd Font)
  - 在终端中配置使用该字体
- **Claude Code**: 用于状态栏集成

## cclean：一键重置 Claude Code 环境

[`cclean/`](cclean/README.md) 是一个仅依赖标准库的单文件 Python 3 脚本，用来备份、清理并重装 Claude Code 和本状态栏：结束运行中的会话，卸载 npm / 原生 / brew / winget 安装，删除 `~/.claude` 和 `ANTHROPIC_*` / `CLAUDE_*` 用户级环境变量，然后经代理安装指定版本的 Claude Code、安装 `@yatotm/ccline`、写入隐私向的 `settings.json` 并登录。无需克隆仓库，直接运行：

```powershell
# Windows（PowerShell）
irm https://raw.githubusercontent.com/yatotm/CCometixLine/master/cclean/cclean.ps1 | iex
```

```bash
# macOS / Linux
curl -fsSL https://raw.githubusercontent.com/yatotm/CCometixLine/master/cclean/cclean.sh | sh
```

两个启动器都接受 cclean 参数，例如 `... | sh -s -- run --dry-run -y`。全部选项见 [cclean README](cclean/README.md)。

## 开发

```bash
# 构建开发版本
cargo build

# 运行测试
cargo test

# 构建优化版本
cargo build --release
```

### 发布（维护者）

1. 修改 `Cargo.toml` 的 `version` 并提交，然后 `git tag vX.Y.Z && git push origin master vX.Y.Z`。
2. GitHub Actions（`release.yml`）会编译全部 7 个平台并附加到 GitHub Release。
3. 在本机用自己的 `npm login` 会话发布到 npm（无需在 CI 里放 token）：
   ```bash
   node npm/scripts/publish-from-release.js X.Y.Z            # 加 --dry-run 可先演练
   ```

## 路线图

- [x] TOML 配置文件支持
- [x] TUI 配置界面
- [x] 自定义主题
- [x] 交互式主菜单
- [x] Claude Code 增强工具

## 贡献

欢迎贡献！请随时提交 issue 或 pull request。

## 许可证

本项目采用 [MIT 许可证](LICENSE)。

## Star History

[![Star History Chart](https://api.star-history.com/svg?repos=yatotm/CCometixLine&type=Date)](https://star-history.com/#yatotm/CCometixLine&Date)