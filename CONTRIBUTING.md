# Contributing to Cascade

Thank you for your interest in contributing to **Cascade**! Whether you are fixing a bug, improving accessibility, polishing the UI, or adding Linux desktop integrations, your help is very welcome.

---

## 🛠️ Development Setup

### Prerequisites (Ubuntu / Debian)
Install Node.js 22+, Rust (`rustup`), and the native Tauri / Linux media dependencies:

```bash
sudo apt-get update
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev \
  build-essential \
  curl \
  wget \
  file \
  libxdo-dev \
  libssl-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  patchelf \
  ffmpeg \
  poppler-utils
```

### Run Locally
```bash
git clone https://github.com/andremporto/cascade-files.git
cd cascade-files
npm install
npm run tauri dev
```

### Run Tests & Checks
```bash
# Frontend TypeScript + Vite build check
npm run build

# Frontend tests (every tests/*.test.ts and *.test.tsx)
npm test

# Rust unit tests
cargo test --manifest-path src-tauri/Cargo.toml
```

---

## 📁 Project Structure

```text
cascade-files/
├── src/                        # React + TypeScript frontend
│   ├── api/tauri.ts            # Typed Tauri IPC wrappers
│   ├── components/             # MillerColumns, TraditionalView, GalleryView, PreviewPanel, StorageView, CleanerView, etc.
│   ├── hooks/                  # State of the Cleaner, the Trash and running copies; drawing only what is on screen
│   ├── utils/                  # Helpers without UI: formatting, cleaner selection, error texts
│   ├── types/files.ts          # Shared TypeScript interfaces
│   ├── App.tsx                 # Tabs, navigation state, keyboard shortcuts, DnD, transfers
│   └── App.css                 # Light & Dark themes and component styling
├── tests/                      # Frontend tests
├── src-tauri/                  # Rust backend (Tauri v2)
│   └── src/
│       ├── fs_ops.rs           # Directory listing, copying each item, thumbnails, PDF/video previews
│       ├── copy_data.rs        # File contents: instant clones and sparse files
│       ├── transfer.rs         # Copies and moves the interface asks for: progress, cancelling, questions
│       ├── system.rs           # Drives, storage analysis, GTK3 clipboard, tags, update check
│       ├── host.rs             # Running commands on the host: Flatpak bridge, pkexec, AppImage environment
│       ├── paths.rs            # Home, cache, data and config folders
│       ├── preview_cache.rs    # Private folder for previews and thumbnails
│       ├── user_error.rs       # Error codes translated by src/utils/userError.ts
│       ├── cleaner/            # Cleaner: scan and cleanup of caches, Trash, /tmp and root tasks
│       ├── safe_fs/            # Deletion that never follows links or crosses mounts (cleaner and Trash)
│       ├── media_server.rs     # Localhost HTTP Range (206) server for smooth video/audio playback
│       ├── psd_preview.rs      # PSD/PSB thumbnail & preview renderer
│       └── models.rs           # Serde data models
└── packaging/                  # .deb desktop entry & Flatpak manifest/scripts
```

---

## 📝 Pull Request Guidelines

1. Keep changes focused and well-scoped.
2. Ensure `npm run build`, `npm test` and `cargo test --manifest-path src-tauri/Cargo.toml` pass with zero warnings.
3. Avoid blocking the GTK main thread—use `tauri::async_runtime::spawn_blocking` for filesystem or subprocess operations.
4. Write code comments in Portuguese and Rust test names in English, like the existing code. New texts go in all five languages of `src/i18n/translations.ts`.
5. Use clear [Conventional Commits](https://www.conventionalcommits.org/) messages (e.g., `feat:`, `fix:`, `docs:`, `refactor:`).

Thank you for helping make Linux file management faster and cleaner!
