<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Cascade" width="76" />

# Cascade
### 面向 Linux 的 Finder 风格分栏（Miller Columns）文件管理器

<p align="center">
  <img src="docs/media/social-preview.png" alt="Cascade — Linux 文件管理器" width="100%" />
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.pt-BR.md">Português (BR)</a> · <a href="README.es.md">Español</a> · <b>简体中文</b> · <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  <b>基于 Tauri v2、Rust 与 React 构建的轻量级高速 Linux 桌面文件管理器。</b><br>
  界面简洁清爽、视觉舒适，支持多级分栏不迷路、Quick Look 即时预览、后台异步大文件传输不卡顿以及磁盘分析与安全清理。
</p>

<p align="center">
  <a href="https://github.com/andremporto/cascade-files/releases/latest"><img src="https://img.shields.io/github/v/release/andremporto/cascade-files?style=flat-square&color=1F1E1C&label=Release" height="22" alt="Release" /></a>
  <img src="https://img.shields.io/badge/Platform-Linux%20%7C%20GNOME%20%7C%20Wayland-4C7BD9?style=flat-square&logo=linux&logoColor=white" height="22" alt="Platform" />
  <img src="https://img.shields.io/badge/Stack-Tauri%20v2%20%2B%20Rust%20%2B%20React-E05A4F?style=flat-square&logo=rust&logoColor=white" height="22" alt="Stack" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-2FA86E?style=flat-square" height="22" alt="License" /></a>
</p>

</div>

---

### 📑 目录

1. [🎬 动态演示](#preview)
2. [📸 界面预览](#gallery)
3. [✨ 核心功能](#features)
4. [📦 安装方式](#installation)
5. [🔒 隐私与安全](#privacy)
6. [🤝 参与贡献](#contributing)
7. [☕ 支持项目](#support)

<a id="preview"></a>
## 🎬 动态演示

<p align="center">
  <img src="docs/media/demo.gif" alt="Cascade 功能演示" width="100%" />
</p>

---

<a id="gallery"></a>
## 📸 界面预览

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/01-miller-columns.png" alt="分栏视图与预览" width="100%" />
      <br /><sub><b>分栏视图、标签与实时预览</b></sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/02-storage-overview.png" alt="存储概览" width="100%" />
      <br /><sub><b>存储概览</b> — 分类环形图与外接磁盘</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/03-system-cleaner.png" alt="系统清理" width="100%" />
      <br /><sub><b>系统清理</b> — 安全清理缓存与废纸篓</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/04-dark-gallery.png" alt="暗色画廊视图" width="100%" />
      <br /><sub><b>画廊视图与暗色主题</b></sub>
    </td>
  </tr>
</table>

---

<a id="features"></a>
## ✨ 核心功能

- **4 种视图模式：** 图标 (`Ctrl+1`)、列表 (`Ctrl+2`)、分栏 (`Ctrl+3`) 与画廊 (`Ctrl+4`)。
- **Quick Look (`空格`)：** 原生快速预览图片、视频（支持 HTTP Range 流式播放）、音频、PDF、DOCX/ODT、PSD 与代码，并为大图提供轻量级缩略图缓存。
- **标签与文件夹配色：** 7 种 Finder 风格彩色标签，支持自定义文件夹图标颜色。
- **存储分析与系统清理：** 6 大分类环形图、外接 U 盘/移动硬盘实时检测，以及安全的系统缓存清理。
- **后台异步传输：** 大文件复制/移动在后台分块执行，配备实时进度卡片与取消按钮，界面不卡顿。
- **可编辑路径栏：** 点击路径栏空白处（或 `Ctrl+L`）编辑路径，支持一键复制路径（`Ctrl+Shift+C`）。
- **类似 Dolphin 的图标缩放：** `Ctrl++` / `Ctrl+-` / `Ctrl+0`（也支持 `Ctrl+Shift+=` 与 `Ctrl`+鼠标滚轮），或使用状态栏滑块，最大可放大到 224 px 缩略图。
- **融入你的桌面：** 默认的 **跟随桌面** 会使用你在桌面上的设置（默认或自定义）：主题配色（Plasma 配色方案、COSMIC 主题，或来自 `~/.local/share/themes`、`~/.themes` 及系统目录的 GTK 主题）、浅色/深色模式、强调色与界面字体，修改后实时生效。也可在 **外观 → 风格** 中选择 **Cascade**，使用 Cascade 原生风格。并会使用你的**图标主题**（Breeze、Papirus、Cosmic、Mint-Y…），支持 KDE、GNOME、COSMIC、XFCE、Cinnamon 与 MATE；Cascade 风格保留自带图标。

---

<a id="installation"></a>
## 📦 安装方式

前往 [**Releases**](https://github.com/andremporto/cascade-files/releases/latest) 下载对应安装包：

```bash
# Debian / Ubuntu / Mint (.deb)
sudo apt install ./Cascade_0.4.1_amd64.deb

# 通用 Flatpak (.flatpak)
flatpak install --user ./Cascade_0.4.1_x86_64.flatpak && flatpak run com.cascade.files

# 便携版 AppImage (.AppImage)
chmod +x ./Cascade_0.4.1_amd64.AppImage && ./Cascade_0.4.1_amd64.AppImage
```

---

<a id="privacy"></a>
## 🔒 隐私与安全

- **本地运行：** 零遥测、零追踪，仅有一种外部请求：每天向 GitHub 查询一次最新版本（Flatpak 版本不会自动查询）。
- **此处的 Flatpak 不提供隔离：** 文件管理器需要访问您的文件，因此 Flatpak 版本可访问整个系统（`--filesystem=host`），并在沙盒之外运行命令（`org.freedesktop.Flatpak`）。请像对待通过 `.deb` 安装的应用一样对待它。
- **本地存储：** 所有个人配置仅保存在 `~/.config/cascade-files/`。

---

<a id="contributing"></a>
## 🤝 参与贡献

欢迎提交 Issue 或 Pull Request！详细开发环境与构建步骤请参考 [CONTRIBUTING.md](CONTRIBUTING.md)。

---

<a id="support"></a>
## ☕ 支持项目

如果 **Cascade** 提升了你的日常效率，欢迎通过 PIX 请我喝杯咖啡！☕

<table>
  <tr>
    <td align="center" width="190">
      <img src="docs/media/pix-qrcode.png" alt="PIX QR Code — André Porto" width="168" />
    </td>
    <td>
      <img src="https://img.shields.io/badge/PIX-Support%20via%20PIX-32BCAD?style=flat-square&logo=pix&logoColor=white" height="24" alt="Support via Pix" /><br /><br />
      <b>PIX 密钥 (随机)：</b><br />
      <code>883e07ea-968b-44eb-ba00-4ee5cef1221d</code><br /><br />
      <sub><b>收款人：</b> André Menezes Porto (Banco Inter)</sub>
    </td>
  </tr>
</table>

---

## 📄 开源协议

基于 [MIT](LICENSE) 协议开源 · 作者：<a href="https://andreporto.vercel.app/" target="_blank">André Porto</a>
