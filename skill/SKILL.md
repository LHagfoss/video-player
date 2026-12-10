---

name: vidp
description: Control and inspect the VidP video player from the command line. Use to open videos, play, pause, seek, pick audio or subtitle tracks, take screenshots, or check what VidP is doing.
---

# VidP

`vidp` is both the player and its remote control. It never prompts. Add `--json`
to get one JSON object on stdout; logs go to stderr.

```sh
vidp <file|url>                     # open; a running VidP takes it over
vidp ctl status --json              # what is playing, its tracks, the window
vidp ctl play | pause | toggle
vidp ctl seek 1:23 | +10 | -5 | 42%
vidp ctl volume <0-100>
vidp ctl track audio|sub <id|off>   # ids come from the status
vidp ctl sub-add <file>             # show an external subtitle file
vidp ctl sub-delay <seconds>        # this video only; negative is earlier
vidp ctl screenshot <out.png>       # the video frame, with subtitles
vidp ctl window-shot <out.png>      # the window: video, blur and controls (macOS)
vidp ctl quit
vidp bench <file> --json            # cold-start timings, then quits
vidp doctor --json                  # versions, GPU, decoding, control socket
```

| Exit code | Meaning                                         |
| --------- | ----------------------------------------------- |
| 0         | done                                            |
| 1         | wrong arguments                                 |
| 2         | VidP is not running, or no such file            |
| 3         | VidP or mpv refused, such as `no video is open` |

With `--json`, a failure prints `{"ok": false, "error": "...", "code": 2}`.
Commands other than `status` print `{"ok": true}`, plus `path` for the two
shots and `paused` for `toggle`.

## Status

```json
{
  "path": "/videos/a.mkv",
  "filename": "a.mkv",
  "error": null,
  "time_pos": 12.5,
  "duration": 5400.0,
  "paused": false,
  "seeking": false,
  "eof": false,
  "volume": 100.0,
  "muted": false,
  "sub_delay": 0.0,
  "hwdec": "videotoolbox",
  "video": { "width": 1920, "height": 1080 },
  "tracks": [
    {
      "kind": "audio",
      "id": 1,
      "lang": "eng",
      "title": null,
      "codec": "aac",
      "channels": 6,
      "selected": true,
      "forced": false,
      "external": false
    }
  ],
  "window": {
    "x": 0,
    "y": 30,
    "width": 1280,
    "height": 720,
    "scale": 2,
    "visible": true,
    "focused": false,
    "fullscreen": false
  },
  "version": "0.1.8",
  "pid": 4242
}
```

`path`, `time_pos` and `duration` are `null` until a video is loaded; `error`
says why the last one failed.

## Working with it

- Opening a file starts the player in the foreground of your shell when none is
  running, so run it in the background: `vidp movie.mkv &`. Then repeat
  `ctl status --json` until `path` is set.
- Someone may be watching. Opening a file replaces their video, and `quit`
  closes it: ask first. For tests, start your own copy by setting
  `VIDP_SOCKET=/tmp/my-test.sock` on every command, under about 100 characters.
  Debug builds have their own socket already.
- `pause` before a screenshot. `seek` returns once the new frame is there.
- The controls fade out when idle, so a `window-shot` usually shows only the
  video.
