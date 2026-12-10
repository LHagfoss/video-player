export function SpeakerGlyph({ muted, volume }: { muted: boolean; volume: number }) {
  const level = muted || volume <= 0 ? 0 : volume < 50 ? 1 : 2;
  return (
    <svg viewBox="0 0 24 24" className="size-[17px] fill-current" aria-hidden="true">
      <path d="M3 9.5v5a1 1 0 0 0 1 1h3.2l4.1 3.4a.8.8 0 0 0 1.3-.62V5.72a.8.8 0 0 0-1.3-.62L7.2 8.5H4a1 1 0 0 0-1 1Z" />
      {level >= 1 ? (
        <path
          d="M15.4 9.1a4.2 4.2 0 0 1 0 5.8"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
        />
      ) : null}
      {level >= 2 ? (
        <path
          d="M18.2 6.6a7.6 7.6 0 0 1 0 10.8"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
        />
      ) : null}
      {level === 0 ? (
        <path
          d="M16 9.5l5 5m0-5l-5 5"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
        />
      ) : null}
    </svg>
  );
}

export function RewindGlyph() {
  return (
    <svg viewBox="0 0 28 24" className="size-[22px] fill-current" aria-hidden="true">
      <path d="M13.6 5.2a1 1 0 0 0-1.52-.85l-9.6 6.8a1 1 0 0 0 0 1.7l9.6 6.8a1 1 0 0 0 1.52-.85V5.2Z" />
      <path d="M25.6 5.2a1 1 0 0 0-1.52-.85l-9.6 6.8a1 1 0 0 0 0 1.7l9.6 6.8a1 1 0 0 0 1.52-.85V5.2Z" />
    </svg>
  );
}

export function ForwardGlyph() {
  return (
    <svg viewBox="0 0 28 24" className="size-[22px] fill-current" aria-hidden="true">
      <path d="M2.4 5.2a1 1 0 0 1 1.52-.85l9.6 6.8a1 1 0 0 1 0 1.7l-9.6 6.8a1 1 0 0 1-1.52-.85V5.2Z" />
      <path d="M14.4 5.2a1 1 0 0 1 1.52-.85l9.6 6.8a1 1 0 0 1 0 1.7l-9.6 6.8a1 1 0 0 1-1.52-.85V5.2Z" />
    </svg>
  );
}

/** Both glyphs stay mounted, so the swap animates both ways. */
export function PlayPauseGlyph({ paused }: { paused: boolean }) {
  return (
    <span className="play-pause grid size-[27px]" data-paused={paused}>
      <svg viewBox="0 0 28 28" className="fill-current" aria-hidden="true">
        <path
          transform="translate(-1 0)"
          d="M8.5 5.4a1.3 1.3 0 0 1 1.98-1.1l13.2 8.6a1.3 1.3 0 0 1 0 2.2l-13.2 8.6a1.3 1.3 0 0 1-1.98-1.1V5.4Z"
        />
      </svg>
      <svg viewBox="0 0 28 28" className="fill-current" aria-hidden="true">
        <rect x="6.5" y="4.5" width="5.5" height="19" rx="1.6" />
        <rect x="16" y="4.5" width="5.5" height="19" rx="1.6" />
      </svg>
    </span>
  );
}
