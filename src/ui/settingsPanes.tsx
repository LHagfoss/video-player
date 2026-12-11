import { useEffect, useState } from "react";
import { isDefaultPlayer, makeDefaultPlayer, setSubDelay } from "../ipc/settings";
import { usePlayerStore } from "../state/player";
import { useSettingsStore } from "../state/settings";
import { Slider } from "./Slider";
import { EASE, Stepper, signedSeconds } from "./Stepper";
import { Group, Row, SwitchRow } from "./settingsRows";

const SEEK_STEPS = [5, 10, 15, 30];

/** Runs in `src/lib/shortcuts.ts` and `src/lib/surface.ts`. */
const SHORTCUTS: { title: string; keys: [string, string[]][] }[] = [
  {
    title: "Playback",
    keys: [
      ["Play or pause", ["Space", "Click"]],
      ["Skip back or forward", ["←", "→"]],
      ["Slower, faster, normal speed", ["−", "+", "⌫"]],
      ["Previous or next video", ["P", "N"]],
      ["Previous or next chapter", ["⇞", "⇟"]],
      ["Step one frame", [",", "."]],
      ["Loop a part (A–B)", ["L"]],
      ["Repeat the video", ["R"]],
    ],
  },
  {
    title: "Sound and picture",
    keys: [
      ["Volume", ["↑", "↓"]],
      ["Mute", ["M"]],
      ["Screenshot", ["S"]],
      ["Aspect ratio", ["A"]],
    ],
  },
  {
    title: "Window",
    keys: [
      ["Fullscreen", ["F", "Double-click"]],
      ["Mini player", ["I"]],
      ["Always on top", ["T"]],
      ["Open a video", ["⌘O"]],
      ["Settings", ["⌘,"]],
    ],
  },
];

const percent = (v: number) => `${Math.round(v * 100)}%`;

function SaveError() {
  const error = useSettingsStore((s) => s.saveError);
  return error ? (
    <p role="alert" className="mt-2 px-3 text-[11px] text-control">
      {error}
    </p>
  ) : null;
}

function DefaultPlayerRow({ open }: { open: boolean }) {
  const [isDefault, setIsDefault] = useState(false);
  const [error, setError] = useState<string>();

  useEffect(() => {
    if (!open) return;
    setError(undefined);
    isDefaultPlayer().then(setIsDefault, () => {});
  }, [open]);

  const handleClick = async () => {
    setError(undefined);
    try {
      await makeDefaultPlayer();
      setIsDefault(await isDefaultPlayer());
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <Row label="Open videos with VidP" hint={error}>
      <button
        type="button"
        disabled={isDefault}
        onClick={handleClick}
        className={`h-7 shrink-0 rounded-full px-3 text-[12px] font-medium ${EASE} enabled:bg-fill-strong enabled:hover:bg-track enabled:active:scale-95 disabled:px-0 disabled:text-control`}
      >
        {isDefault ? "Default player" : "Make default"}
      </button>
    </Row>
  );
}

export function General({ open }: { open: boolean }) {
  const { seek_step, update } = useSettingsStore();
  return (
    <>
      <Group>
        <DefaultPlayerRow open={open} />
        <Row label="Arrow keys skip" hint="Three times as far with Shift">
          <div className="flex shrink-0 rounded-full bg-fill-subtle p-0.5">
            {SEEK_STEPS.map((sec) => (
              <button
                key={sec}
                type="button"
                aria-label={`${sec} seconds`}
                aria-pressed={seek_step === sec}
                onClick={() => update({ seek_step: sec })}
                className={`h-6 min-w-9 rounded-full px-1.5 text-[12px] tabular-nums ${EASE} active:scale-95 ${
                  seek_step === sec ? "bg-fill-strong" : "text-control hover:text-control-hover"
                }`}
              >
                {sec}s
              </button>
            ))}
          </div>
        </Row>
      </Group>
      <SaveError />
    </>
  );
}

export function Trackpad() {
  const { scroll_seek, scroll_volume, scroll_speed, haptics, update } = useSettingsStore();
  return (
    <>
      <Group title="Two-finger swipes">
        <SwitchRow
          label="Seek"
          hint="Swipe sideways"
          on={scroll_seek}
          onChange={(scroll_seek) => update({ scroll_seek })}
        />
        <SwitchRow
          label="Volume"
          hint="Swipe up or down"
          on={scroll_volume}
          onChange={(scroll_volume) => update({ scroll_volume })}
        />
        <Row label="Speed">
          <Slider
            label="Swipe speed"
            value={scroll_speed}
            min={0.25}
            max={3}
            step={0.25}
            normal={1}
            format={percent}
            onChange={(scroll_speed) => update({ scroll_speed })}
          />
        </Row>
      </Group>
      <Group title="Feedback">
        <SwitchRow
          label="Taps on controls"
          hint="Feel buttons and snaps in the trackpad"
          on={haptics}
          onChange={(haptics) => update({ haptics })}
        />
      </Group>
      <SaveError />
    </>
  );
}

export function Subtitles() {
  const { sub_scale, update } = useSettingsStore();
  const hasFile = usePlayerStore((s) => s.hasFile);
  const subDelay = usePlayerStore((s) => s.subDelay);
  return (
    <>
      <Group>
        <Row label="Size">
          <Slider
            label="Subtitle size"
            value={sub_scale}
            min={0.5}
            max={3}
            step={0.1}
            normal={1}
            format={percent}
            onChange={(sub_scale) => update({ sub_scale })}
          />
        </Row>
        {hasFile ? (
          <Row label="Delay" hint="For this video only">
            <Stepper
              label="Delay"
              value={subDelay}
              min={-60}
              max={60}
              step={0.1}
              format={signedSeconds}
              onChange={(next) => {
                usePlayerStore.setState({ subDelay: next });
                void setSubDelay(next).catch(() => {});
              }}
            />
          </Row>
        ) : null}
      </Group>
      <SaveError />
    </>
  );
}

export function Shortcuts() {
  return SHORTCUTS.map(({ title, keys }) => (
    <Group key={title} title={title}>
      {keys.map(([label, caps]) => (
        <Row key={label} label={label}>
          <span className="flex shrink-0 gap-1">
            {caps.map((cap) => (
              <kbd
                key={cap}
                className="grid h-[22px] min-w-[22px] place-items-center rounded-[6px] bg-fill px-1.5 font-sans text-[11px] text-control"
              >
                {cap}
              </kbd>
            ))}
          </span>
        </Row>
      ))}
    </Group>
  ));
}
