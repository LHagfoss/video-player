# video-player

A clean, fast video player for macOS and Linux, built on libmpv and Tauri.

## Install

**macOS (Apple Silicon) / Linux:**

```sh
curl -fsSL https://raw.githubusercontent.com/LHagfoss/video-player/main/scripts/install.sh | bash
```

**Windows (PowerShell — scaffolded, builds coming with Windows backend):**

```powershell
irm https://raw.githubusercontent.com/LHagfoss/video-player/main/scripts/install.ps1 | iex
```

On macOS, `install.sh` verifies `SHA256SUMS`, installs the self-contained `video-player.app` (with `libmpv` bundled — no Homebrew required) to `/Applications` (or `~/Applications`), and symlinks the `video-player` CLI onto your `PATH`.

## Develop

```sh
bun install
bun run tauri dev
```

Development builds link against system `libmpv`: `brew install mpv` (macOS) or `pacman -S mpv` (Arch Linux).
