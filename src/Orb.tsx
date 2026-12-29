import { useEffect, useState, type ReactNode } from "react";
import Waveform from "./Waveform";
import type { Day } from "./useWhoop";

/** WHOOP's own cut-offs for green, yellow and red. */
function zone(recovery: number | null) {
  if (recovery === null) return "none";
  if (recovery >= 67) return "high";
  if (recovery >= 34) return "mid";
  return "low";
}

/**
 * Whose recovery it is. A WHOOP day belongs to the date you woke up on. Until
 * the sleep is recorded, guess eight hours after it began.
 */
function title(day: Day) {
  const date = day.woke
    ? new Date(day.woke)
    : new Date(new Date(day.start).getTime() + 8 * 3_600_000);
  if (date.toDateString() === new Date().toDateString()) return "recovery";
  return date.toLocaleDateString(undefined, { weekday: "long" });
}

function duration(ms: number) {
  const minutes = Math.round(ms / 60_000);
  return `${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, "0")}`;
}

type TrendProps = {
  now: number | null;
  before: number | null | undefined;
  /** The direction to be glad about. */
  better: "up" | "down";
};

/** A whole number, with a caret if it has gone up or down since the day before. */
function Trend({ now, before, better }: TrendProps) {
  if (now === null) return "–";
  const value = Math.round(now);
  const change = value - Math.round(before ?? now);
  const direction = change > 0 ? "up" : "down";
  return (
    <>
      {value}
      {change !== 0 && (
        <svg
          className={direction === better ? "caret good" : "caret bad"}
          viewBox="0 0 8 7"
          role="img"
          aria-label={direction}
        >
          <path d={change > 0 ? "M4 0 8 7H0Z" : "M4 7 0 0H8Z"} />
        </svg>
      )}
    </>
  );
}

/** Pages of the web app. Mirrors `Page` in src-tauri/src/pages.rs. */
export type Page = "dashboard" | "recovery" | "sleep" | "strain";

type CircleProps = {
  /** Where it goes, by its class in App.css. */
  place: string;
  label: string;
  value: ReactNode;
  onClick?: () => void;
  children?: ReactNode;
};

/** The outer part is moved into place, so the inner is free to swell. */
function Circle({ place, label, value, onClick, children }: CircleProps) {
  return (
    <div className={`place ${place}`}>
      <button className="circle" onClick={onClick}>
        {children}
        <strong>{value ?? "–"}</strong>
        <span>{label}</span>
      </button>
    </div>
  );
}

type RecoveryProps = {
  score: number | null;
  label: string;
  moving: boolean;
  onClick?: () => void;
};

export function Recovery({ score, label, moving, onClick }: RecoveryProps) {
  return (
    <Circle
      place={`recovery ${zone(score)}`}
      label={label}
      onClick={onClick}
      value={score === null ? null : <>{Math.round(score)}<small>%</small></>}
    >
      <Waveform score={score} zone={zone(score)} moving={moving} />
    </Circle>
  );
}

type OrbProps = {
  day: Day;
  /** The day before, if there is one. */
  before: Day | undefined;
  open: boolean;
  error: string | null;
  onOpenPage: (page: Page) => void;
};

/**
 * The latest recovery. Pointing at it brings out the rest of the day, fanned out
 * around its lower right.
 */
export default function Orb({
  day,
  before,
  open,
  error,
  onOpenPage,
}: OrbProps) {
  const [spread, setSpread] = useState(false);
  // Closing leaves no mouse movement to say it's off the orb.
  useEffect(() => {
    if (!open) setSpread(false);
  }, [open]);

  return (
    <div
      className={spread ? "pop orbs spread" : "pop orbs"}
      onMouseEnter={() => setSpread(true)}
      onMouseLeave={() => setSpread(false)}
    >
      <div className="reach" />
      <Circle
        place="moon hrv"
        onClick={() => onOpenPage("recovery")}
        label="HRV"
        value={<Trend now={day.hrvMs} before={before?.hrvMs} better="up" />}
      />
      <Circle
        place="moon sleep"
        onClick={() => onOpenPage("sleep")}
        label="sleep"
        value={day.asleepMs === null ? null : duration(day.asleepMs)}
      />
      <Circle
        place="moon strain"
        onClick={() => onOpenPage("strain")}
        label="strain"
        value={day.strain?.toFixed(1)}
      />
      <Circle
        place="moon calories"
        onClick={() => onOpenPage("strain")}
        label="calories"
        value={
          day.calories === null
            ? null
            : Math.round(day.calories).toLocaleString()
        }
      />
      <Circle
        place="moon rhr"
        onClick={() => onOpenPage("recovery")}
        label="RHR"
        value={
          <Trend
            now={day.restingBpm}
            before={before?.restingBpm}
            better="down"
          />
        }
      />
      <Recovery
        score={day.recovery}
        label={error ? "not updating" : title(day)}
        moving={open}
        onClick={() => onOpenPage("dashboard")}
      />
    </div>
  );
}
