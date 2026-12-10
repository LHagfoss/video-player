# VidP

A clean, fast video player for macOS and Linux, built on libmpv and Tauri.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/LHagfoss/video-player/main/scripts/install.sh | bash
```

Installs `VidP.app` (libmpv bundled) and the `vidp` CLI. macOS on Apple Silicon for now; Linux builds are coming, so build from source until then.

## Usage

```sh
vidp movie.mkv            # open a file
vidp ctl status --json    # control the running player; see `vidp --help`
vidp bench <file> --json  # measure startup
vidp doctor               # check the setup
```

## Develop

Needs [bun](https://bun.sh), Rust and libmpv (`brew install mpv` or `pacman -S mpv`).

```sh
bun install
bun run tauri dev
bun run smoke             # drive a real window end to end, after a build
```

For agents, [`skill/SKILL.md`](skill/SKILL.md) covers the command line.
