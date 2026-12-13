# SubCraft | ساب كرافت

**100% Local Arabic Dialect Audio/Video-to-YouTube SRT Desktop Studio — Powered by Tauri v2, Pure Rust (`whisper.cpp`), and Svelte 5.**

**استوديو سطح مكتب محلي 100% لتحويل الفيديوهات والصوتيات إلى ملفات ترجمة يوتيوب SRT باللهجات العربية (العامية المصرية، الدارجة المغربية، الشامية، الخليجية...) بدون Python أو سحابة.**

---

## Key Features

- **100% Native Rust Engine (`whisper-rs` / `whisper.cpp`):** Zero Python runtime, zero cloud uploads, AVX2/FMA SIMD acceleration, and curated **quantized GGML (`Q5`) models** that cut RAM usage by ~65% (plus optional `F16` and native **Silero VAD** silence filtering).
- **8 Arabic Dialect Priming Profiles:** Moroccan Darija, Egyptian, Levantine, Gulf, Algerian, Tunisian, Modern Standard Arabic (MSA), and Custom Prompt + channel vocabulary keywords.
- **Zero-Copy Local Media Playback:** Opens video/audio directly by local OS path via Tauri's scoped `asset://` protocol — no file uploads, no duplicate copies.
- **Interactive Canvas Waveform Timeline:** High-DPI Canvas waveform extracted on a Rust background thread (`ffmpeg` pipe + `symphonia` fallback) with `Ctrl+Wheel` zoom, click-to-seek, magnetic anti-overlap IN/OUT edge dragging (with single-step Undo), double-click gap cue insertion, and right-click context menu.
- **Video Preview with YouTube Arabic RTL Overlay:** Dockable side pane or draggable floating PiP player showing synchronized YouTube-style Arabic RTL captions.
- **Subtitle Quality Control (QC):** Live CPS (characters/second), character limit, duration, and overlap warnings, plus 1-click *Filter Issues Only* and *Auto-Fix Overlaps*.
- **Sequential Batch Queue & SQLite Persistence:** Drop multiple videos to transcribe sequentially while keeping one Whisper model hot in RAM, auto-save every project in local SQLite (`~/.local/share/subcraft/subcraft.db`), optionally auto-export collision-safe `.srt` files beside each video, and receive desktop notifications.
- **RAM Protection Controls:** Live RSS memory readout, explicit **Unload Model** button, and configurable idle auto-unload timeout.

---

## Quick Start

### Prerequisites
- **Rust** (stable toolchain) + `cmake` + `libclang` (`clang-devel` on Fedora / `libclang-dev` on Ubuntu)
- **Node.js 20+** (or **Bun**)
- **Linux Tauri v2 deps:** `webkit2gtk-4.1`, `gtk+-3.0`, `librsvg2`, `libappindicator3`, GStreamer plugins, and `ffmpeg` (optional for video containers)

### Development & Packaging
```bash
# Install dependencies and generate icons
make setup

# Launch SubCraft (hot-reloading Svelte 5 + AVX2 whisper.cpp)
make dev

# Build production Linux desktop installers (AppImage / RPM / DEB)
make build

# Run Rust tests, Svelte type-check, Vitest unit tests, and 5,000-cue benchmark
make test
```

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Space` | Play / Pause media |
| `Enter` | Play selected cue segment |
| `Shift + Enter` | Insert line break inside cue |
| `Alt + ↑ / ↓` | Select previous / next cue |
| `← / →` | Seek backward / forward 2s |
| `Ctrl + S` | Quick-save `.SRT` to disk |
| `Ctrl + O` | Open video or audio file |
| `Ctrl + K` | Open Command Palette |
| `Ctrl + F` | Find & Replace (Arabic whole-word aware) |
| `Ctrl + Z / Y` | Undo / Redo |
| `Ctrl + Wheel` | Zoom waveform timeline |
| `?` | Keyboard Shortcuts cheatsheet |
