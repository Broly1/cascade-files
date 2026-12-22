<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Cascade" width="76" />

# Cascade
### Finder-Inspired Miller Columns File Manager for Linux

<p align="center">
  <img src="docs/media/social-preview.png" alt="Cascade — File Manager for Linux" width="100%" />
</p>

<p align="center">
  <b>English</b> · <a href="README.pt-BR.md">Português (BR)</a> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  <b>Fast, clean, and thoughtfully crafted Linux desktop file manager built with Tauri v2, Rust, and React.</b><br>
  Designed for effortless visual clarity, deep folder navigation without losing context, instant file previews, and zero-freeze transfers on Ubuntu / GNOME / Wayland.
</p>

<p align="center">
  <a href="https://github.com/andremporto/cascade-files/releases/latest"><img src="https://img.shields.io/github/v/release/andremporto/cascade-files?style=flat-square&color=1F1E1C&label=Release" height="22" alt="Release" /></a>
  <img src="https://img.shields.io/badge/Platform-Linux%20%7C%20GNOME%20%7C%20Wayland-4C7BD9?style=flat-square&logo=linux&logoColor=white" height="22" alt="Platform" />
  <img src="https://img.shields.io/badge/Stack-Tauri%20v2%20%2B%20Rust%20%2B%20React-E05A4F?style=flat-square&logo=rust&logoColor=white" height="22" alt="Stack" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-2FA86E?style=flat-square" height="22" alt="License" /></a>
</p>

</div>

---

## 💡 Why Cascade?

Most Linux file managers force you to jump back and forth between folders, wait on external apps just to inspect a file, or freeze the entire window when copying gigabytes to an external USB drive.

**Cascade solves this with a clean, distraction-free interface built for speed and visual comfort:**
- **Never lose context in deep folders:** Cascading **Miller Columns** keep your entire path visible side by side with fluid keyboard and mouse navigation.
- **Inspect anything in one tap (`Space`):** Built-in **Quick Look** previews images, videos, audio, PDFs, DOCX/ODT, PSDs, and code instantly—no extra windows needed.
- **Zero-freeze large transfers:** Copying or moving heavy folders to USB drives runs asynchronously in the background with a live progress card, speed readout, and instant **Cancel** button.
- **See and reclaim disk space effortlessly:** Visual storage breakdown across internal and external drives plus a safe system cache cleaner that lets you pick what goes.

### 📑 Contents

1. [🎬 Live Preview](#preview)
2. [📸 Visual Gallery](#gallery)
3. [✨ Features & Highlights](#features)
4. [📦 Installation](#installation)
5. [⌨️ Keyboard Shortcuts](#shortcuts)
6. [🔒 Privacy & Security](#privacy)
7. [🤝 Contributing](#contributing)
8. [☕ Support the Project](#support)

---

<a id="preview"></a>
## 🎬 Live Preview

<p align="center">
  <img src="docs/media/demo.gif" alt="Cascade Demo — Miller Columns, Storage Overview, System Cleaner, and Dark Mode" width="100%" />
</p>

---

<a id="gallery"></a>
## 📸 Visual Gallery

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/01-miller-columns.png" alt="Miller Columns & Preview" width="100%" />
      <br /><sub><b>Miller Columns, Tags &amp; Live Preview</b> — Clean High-Contrast Light Mode</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/02-storage-overview.png" alt="Storage Overview" width="100%" />
      <br /><sub><b>Storage Overview</b> — Category Donut &amp; External Drives</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/03-system-cleaner.png" alt="System Cleaner" width="100%" />
      <br /><sub><b>System Cleaner</b> — Pick What Goes, Confirm Before Deleting</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/04-dark-gallery.png" alt="Dark Mode & Gallery View" width="100%" />
      <br /><sub><b>Gallery View &amp; Dark Mode</b> — Filmstrip &amp; Quick Actions</sub>
    </td>
  </tr>
</table>

---

<a id="features"></a>
## ✨ Features & Highlights

- 🧭 **4 Seamless View Modes:**
  - Switch instantly between **Icons** (`Ctrl+1`), **List** (`Ctrl+2`), **Miller Columns** (`Ctrl+3`), and **Gallery** (`Ctrl+4`).
  - Automatic horizontal scroll keeps active columns comfortably in view even in deep project trees.
- 🔍 **Built-in Quick Look (`Space`) & Live Media Preview:**
  - Preview images (with zoom and EXIF/pixel dimensions), videos (backed by a local HTTP Range server for instant seeking), audio, multi-page PDFs, DOCX/ODT documents, PSD layers, and syntax-clean code.
  - Smart hybrid thumbnail cache generates lightweight previews for large 4K screenshots and photos without inflating RAM.
- 🏷️ **Finder-Style Tags & Custom Folder Colors:**
  - Organize files with 7 classic color tags (plus custom tags) and filter across your workspace from the sidebar.
  - Tint individual folders via right-click to visually group projects at a glance.
- 💽 **Storage Overview & Live USB Detection:**
  - Interactive donut chart breaking down **Apps**, **Images**, **Documents**, **Videos**, **Audio**, and **System & Other**.
  - External SSDs and USB flash drives appear automatically below the main disk with quick **Open** and **Eject** actions.
- 🧹 **Safe System Cleaner:**
  - Pick exactly which caches go, and confirm the list before anything is deleted. Deletion is permanent and includes the Trash if it is selected.
  - Passwordless user-space cleanup for Trash, media thumbnails, application/Flatpak caches, and `/tmp`.
  - Optional admin tasks (APT, Pacman or DNF package cache and old `journalctl` logs) executed with a single `pkexec` confirmation.
- ⚡ **Zero-Freeze Background Transfers & OS Integration:**
  - Chunked async copy/move with live progress card, speed indicator, and **Cancel** button that cleans up partial files.
  - Reorderable tabs, editable/copyable path bar (`Ctrl+L` / `Ctrl+Shift+C`), cross-pane drag-and-drop, and full GTK3/GNOME clipboard sync.
- 🎨 **Blends Into Your Desktop:**
  - **Match desktop** (the default) uses what you set on your desktop, default or custom: your theme's colors (Plasma color scheme, COSMIC theme, or GTK theme from `~/.local/share/themes`, `~/.themes` and the system folders), light/dark mode, accent color, and interface font, updated live when you change them.
  - Or pick **Cascade** under **Appearance → Style** for Cascade's own look. Works in the `.deb`, AppImage, and Flatpak builds.
  - Uses your **icon theme** (Breeze, Papirus, Cosmic, Mint-Y…) for files, folders, places and drives on KDE, GNOME, COSMIC, XFCE, Cinnamon and MATE; the Cascade style keeps its own icons.

---

<a id="installation"></a>
## 📦 Installation

Download the package for your Linux distribution from the [**Latest Release**](https://github.com/andremporto/cascade-files/releases/latest):

### 1. Debian / Ubuntu / Linux Mint / Pop!_OS (`.deb`)
```bash
sudo apt install ./Cascade_0.4.1_amd64.deb
```

### 2. Universal Flatpak (`.flatpak`)
```bash
flatpak install --user ./Cascade_0.4.1_x86_64.flatpak
flatpak run com.cascade.files
```

### 3. Portable AppImage (`.AppImage`)
```bash
chmod +x ./Cascade_0.4.1_amd64.AppImage
./Cascade_0.4.1_amd64.AppImage
```

> [!TIP]
> **Which format should I choose?**
> - Use **`.deb`** on Ubuntu/Debian/Mint for the tightest native integration and smallest download (~3.5 MB).
> - Use **`.flatpak`** on Fedora, Arch, openSUSE, or immutable distros.
> - Use **`.AppImage`** if you want a single portable executable with zero installation.
> - Verify any download with `sha256sum -c SHA256SUMS.txt` using the checksum file attached to each Release.

<details>
<summary>🛠️ <b>Build from Source (for developers)</b></summary>

<br />

**Prerequisites:** Node.js 22+, Rust (stable), `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `ffmpeg`, and `poppler-utils`.

```bash
git clone https://github.com/andremporto/cascade-files.git
cd cascade-files
npm install
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --bundles deb,appimage
./packaging/flatpak/build-flatpak.sh
```

</details>

---

<a id="shortcuts"></a>
## ⌨️ Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+1` / `2` / `3` / `4` | Switch between Icons, List, Columns, and Gallery views |
| `Space` | Open / close Quick Look preview |
| `Ctrl+T` / `Ctrl+W` | New tab / Close current tab |
| `Ctrl+L` | Edit or copy current path bar |
| `Ctrl+Shift+C` | Copy selected item or folder path to clipboard |
| `Ctrl+F` | Focus search bar (current folder or full disk) |
| `Ctrl+H` | Toggle hidden files |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Zoom icons in / out / reset (also `Ctrl+Shift+=`, `Ctrl`+mouse wheel, or the status bar slider) |
| `Ctrl+Shift+N` | Create new folder |
| `F2` / `Del` | Rename / Move to Trash |
| `Alt+←` / `Alt+→` | Navigate Back / Forward |

---

<a id="privacy"></a>
## 🔒 Privacy & Security

- **Local by Design:** Zero telemetry, zero analytics, and a single external request: the update check, which asks GitHub for the latest version once a day (the Flatpak version does not do it on its own).
- **User-Controlled Permissions:** System-level cleanup (APT, Pacman or DNF package cache, and `journalctl` logs) only runs when explicitly selected and authorized via `pkexec`.
- **Flatpak is not a sandbox here:** a file manager needs your files, so the Flatpak version has access to the whole system (`--filesystem=host`) and runs commands outside the sandbox (`org.freedesktop.Flatpak`). Treat it like an app installed from a `.deb`.
- **Local Storage:** Preferences (tags, folder colors, pinned folders, window geometry) are persisted strictly in `~/.config/cascade-files/`.

---

<a id="contributing"></a>
## 🤝 Contributing

Contributions from the open-source community are warmly welcome! If you want to report a bug, suggest a feature, or submit PRs:

1. **Fork** the repository.
2. Create a feature branch (`git checkout -b feature/my-new-feature`).
3. Commit your changes (`git commit -m 'feat: add awesome improvement'`).
4. Push to your branch (`git push origin feature/my-new-feature`).
5. Open a **Pull Request**.

For detailed setup instructions, architecture overview, and build commands, check our [Contribution Guide (CONTRIBUTING.md)](CONTRIBUTING.md).

---

<a id="support"></a>
## ☕ Support the Project

If **Cascade** makes your daily Linux workflow faster and more enjoyable and you'd like to support continued development, consider buying me a coffee! ☕

<table>
  <tr>
    <td align="center" width="190">
      <img src="docs/media/pix-qrcode.png" alt="PIX QR Code — André Porto" width="168" />
    </td>
    <td>
      <img src="https://img.shields.io/badge/PIX-Support%20via%20PIX-32BCAD?style=flat-square&logo=pix&logoColor=white" height="24" alt="Support via Pix" /><br /><br />
      <b>PIX Key (Random):</b><br />
      <code>883e07ea-968b-44eb-ba00-4ee5cef1221d</code><br /><br />
      <sub><b>Recipient:</b> André Menezes Porto (Banco Inter)</sub><br />
      <sub><i>Any amount is deeply appreciated and fuels upcoming features!</i></sub>
    </td>
  </tr>
</table>

---

## 📄 License

Distributed under the [MIT](LICENSE) License. Built for the open-source Linux community by <a href="https://andreporto.vercel.app/" target="_blank">André Porto</a>.
