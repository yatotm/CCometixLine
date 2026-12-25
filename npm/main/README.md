# @yatotm/ccline

CCometixLine - High-performance Claude Code StatusLine tool

## Installation

```bash
npm install -g @yatotm/ccline
```

## Features

- 🚀 **Fast**: Written in Rust for maximum performance
- 🌍 **Cross-platform**: Works on Windows, macOS, and Linux
- 📦 **Easy installation**: One command via npm
- 🔄 **Auto-update**: Built-in update notifications
- 🎨 **Beautiful**: Nerd Font icons and colors

## Usage

After installation, ccline is automatically configured for Claude Code at `~/.claude/ccline/ccline`.

You can also use it directly:

```bash
ccline --help
ccline --version
```

Windows without a Nerd Font shows emoji icons; run `ccline --install-font` once to install the bundled Nerd Font symbols for Windows Terminal.

## Subscription usage

CC Line reads `rate_limits` from [Claude Code’s status line](https://code.claude.com/docs/en/statusline#rate-limit-usage) without reading Claude credentials or making quota requests. The two percentages show weekly usage first and five-hour usage second. Each window can be missing until Claude Code receives a response. Missing data shows `--`. An expired five-hour window shows `0%` used until the next response supplies its new deadline.

Terminals using the same Claude configuration directory share local readings. To also display readings from other devices on the same subscription, configure [CodexBar](https://github.com/yatotm/CodexBar) and run `ccline --codexbar` or set `codexbar_sync = true` in the usage segment’s `[segments.options]`. This option is off by default.

The former `api_base_url`, `cache_duration` and `timeout` usage options are ignored. Existing themes and settings can stay in place.

## For Users in China

Use npm mirror for faster installation:

```bash
npm install -g @yatotm/ccline --registry https://registry.npmmirror.com
```

## More Information

- GitHub: https://github.com/yatotm/CCometixLine
- Issues: https://github.com/yatotm/CCometixLine/issues
- License: MIT