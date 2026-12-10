import * as Menu from "@radix-ui/react-dropdown-menu";
import { Check } from "lucide-react";
import { type ReactNode, useRef } from "react";
import { setTrack, type Track, type TrackKind } from "../ipc/player";
import { setSubDelay } from "../ipc/settings";
import { abLoop, changeSpeed, screenshot, speedLabel } from "../lib/actions";
import { describeTrack } from "../lib/tracks";
import { usePlayerStore } from "../state/player";
import { useUiStore } from "../state/ui";
import { Glass } from "./Glass";
import { Stepper, type StepperProps, signedSeconds, stepped } from "./Stepper";

const ITEM =
  "flex min-h-8 items-center gap-2 rounded-[9px] px-2 outline-none transition-colors duration-100 data-highlighted:bg-fill-strong data-highlighted:text-control-hover data-[state=checked]:text-control-hover";
const HEADING = "px-2 pt-1.5 pb-1 text-[11px] font-medium text-control";

/** Picks, and keeps the menu open so audio and subtitles can both change. */
const stayOpen = (e: Event) => e.preventDefault();

function Choice({ value, label, detail }: { value: string; label: string; detail?: string }) {
  return (
    <Menu.RadioItem value={value} textValue={label} onSelect={stayOpen} className={ITEM}>
      <span className="grid size-4 shrink-0 place-items-center">
        <Menu.ItemIndicator>
          <Check className="size-3.5" strokeWidth={2.6} />
        </Menu.ItemIndicator>
      </span>
      <span className="max-w-[65%] shrink-0 truncate">{label}</span>
      {detail ? (
        <span className="ml-auto truncate pl-2 text-[11px] text-control/75 tabular-nums">
          {detail}
        </span>
      ) : null}
    </Menu.RadioItem>
  );
}

function TrackList(props: { kind: TrackKind; tracks: Track[]; title: string; off?: ReactNode }) {
  const { kind, tracks, title, off } = props;
  const selected = tracks.find((t) => t.selected);
  return (
    <Menu.RadioGroup
      value={selected ? String(selected.id) : "off"}
      onValueChange={(value) => {
        void setTrack(kind, value === "off" ? null : Number(value)).catch(() => {});
      }}
    >
      <Menu.Label className={HEADING}>{title}</Menu.Label>
      {off}
      {tracks.map((track) => (
        <Choice key={track.id} value={String(track.id)} {...describeTrack(track)} />
      ))}
    </Menu.RadioGroup>
  );
}

function DelayItem() {
  const value = usePlayerStore((s) => s.subDelay);
  const stepper: StepperProps = {
    label: "Delay",
    value,
    min: -60,
    max: 60,
    step: 0.1,
    format: signedSeconds,
    onChange: (next) => {
      usePlayerStore.setState({ subDelay: next });
      void setSubDelay(next).catch(() => {});
    },
  };
  return (
    <Menu.Item
      aria-label={`Subtitle delay ${signedSeconds(value)}, left and right arrows change it`}
      onSelect={stayOpen}
      onKeyDown={(e) => {
        if (e.key === "ArrowLeft") stepper.onChange(stepped(stepper, -1));
        if (e.key === "ArrowRight") stepper.onChange(stepped(stepper, 1));
      }}
      className={`${ITEM} min-h-9 justify-between pr-1 pl-8`}
    >
      Delay
      <Stepper {...stepper} tabIndex={-1} />
    </Menu.Item>
  );
}

function SpeedItem() {
  const value = usePlayerStore((s) => s.speed);
  const stepper: StepperProps = {
    label: "Speed",
    value,
    min: 0.25,
    max: 4,
    step: 0.25,
    format: speedLabel,
    onChange: changeSpeed,
  };
  return (
    <Menu.Item
      aria-label={`Speed ${speedLabel(value)}, left and right arrows change it`}
      onSelect={stayOpen}
      onKeyDown={(e) => {
        if (e.key === "ArrowLeft") stepper.onChange(stepped(stepper, -1));
        if (e.key === "ArrowRight") stepper.onChange(stepped(stepper, 1));
      }}
      className={`${ITEM} min-h-9 justify-between pr-1 pl-8`}
    >
      Speed
      <Stepper {...stepper} tabIndex={-1} />
    </Menu.Item>
  );
}

function PlaybackItems() {
  const [a, b] = usePlayerStore((s) => s.abLoop);
  const loop = a === null ? "Set loop start" : b === null ? "Set loop end" : "Stop looping";
  return (
    <>
      <Menu.Label className={HEADING}>Playback</Menu.Label>
      <SpeedItem />
      {[
        { label: loop, key: "L", run: abLoop },
        { label: "Screenshot", key: "S", run: screenshot },
      ].map(({ label, key, run }) => (
        <Menu.Item
          key={key}
          onSelect={(e) => {
            stayOpen(e);
            run();
          }}
          className={`${ITEM} justify-between pl-8`}
        >
          {label}
          <span className="text-[11px] text-control/75">{key}</span>
        </Menu.Item>
      ))}
    </>
  );
}

const GAP = 8;

/**
 * Lines the menu up with the whole control bar rather than its button, on the
 * side with the most room: the bar can be dragged anywhere.
 */
function placement(): { side: "top" | "bottom"; sideOffset: number; alignOffset: number } {
  const panel = document.querySelector(".osc-panel");
  const bar = panel?.getBoundingClientRect();
  const button = panel?.querySelector("[data-tracks]")?.getBoundingClientRect();
  if (!bar || !button) return { side: "top", sideOffset: GAP, alignOffset: 0 };
  const above = bar.top >= window.innerHeight - bar.bottom;
  return {
    side: above ? "top" : "bottom",
    sideOffset: GAP + (above ? button.top - bar.top : bar.bottom - button.bottom),
    alignOffset: button.right - bar.right,
  };
}

/** Audio and subtitle tracks, hanging on the OSC's tracks button. */
export default function TracksMenu({ children }: { children: ReactNode }) {
  const open = useUiStore((s) => s.tracksOpen === true);
  const setOpen = useUiStore((s) => s.setTracksOpen);
  const tracks = usePlayerStore((s) => s.tracks);
  const audio = tracks.filter((t) => t.kind === "audio");
  const subs = tracks.filter((t) => t.kind === "sub");
  const byKeyboard = useRef(false);

  return (
    <Menu.Root open={open} onOpenChange={setOpen} modal={false}>
      <Menu.Trigger
        asChild
        onPointerDown={() => {
          byKeyboard.current = false;
        }}
        onKeyDown={() => {
          byKeyboard.current = true;
        }}
      >
        {children}
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Content
          {...placement()}
          align="end"
          avoidCollisions={false}
          collisionPadding={{ top: 48, right: 12, bottom: 12, left: 12 }}
          loop
          onWheel={(e) => e.stopPropagation()}
          // Keep menu keys away from the player shortcuts.
          onKeyDown={(e) => e.stopPropagation()}
          onCloseAutoFocus={(e) => {
            // A focused button would turn the next Space into a click on it.
            if (!byKeyboard.current) e.preventDefault();
          }}
          className="tracks-menu z-30 outline-none"
        >
          <Glass glassId="tracks" radius={15} visible={open} className="tracks-glass">
            <div className="tracks-scroll w-[288px] max-w-[calc(100vw-24px)] overflow-y-auto overscroll-contain p-1.5 text-[13px] text-control">
              <PlaybackItems />
              <Menu.Separator className="mx-2 my-1.5 h-px bg-fill" />
              <TrackList kind="audio" title="Audio" tracks={audio} />
              {audio.length === 0 ? (
                <p className="px-2 pb-1.5 pl-8 text-control/75">No audio</p>
              ) : null}
              <Menu.Separator className="mx-2 my-1.5 h-px bg-fill" />
              <TrackList
                kind="sub"
                title="Subtitles"
                tracks={subs}
                off={<Choice value="off" label="Off" />}
              />
              {subs.some((t) => t.selected) ? <DelayItem /> : null}
              {subs.length === 0 ? (
                <p className="px-2 pt-0.5 pb-1.5 pl-8 text-[12px] text-control/75">
                  Drop a subtitle file on the video to add it
                </p>
              ) : null}
            </div>
          </Glass>
        </Menu.Content>
      </Menu.Portal>
    </Menu.Root>
  );
}
