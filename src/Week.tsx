import { useState, type CSSProperties } from "react";
import type { Day } from "./useWhoop";

/** WHOOP's own cut-offs for green, yellow and red. */
function zone(recovery: number | null) {
  if (recovery === null) return { name: "none", label: "Not scored yet" };
  if (recovery >= 67) return { name: "high", label: "High recovery" };
  if (recovery >= 34) return { name: "mid", label: "Medium recovery" };
  return { name: "low", label: "Low recovery" };
}

/**
 * The date a WHOOP day belongs to: the one you woke up on. Until the sleep is
 * recorded, guess eight hours after it began.
 */
function dateOf(day: Day) {
  return day.woke
    ? new Date(day.woke)
    : new Date(new Date(day.start).getTime() + 8 * 3_600_000);
}

function dayName(day: Day) {
  const date = dateOf(day);
  if (date.toDateString() === new Date().toDateString()) return "Today";
  return date.toLocaleDateString(undefined, { weekday: "long" });
}

function duration(ms: number) {
  const minutes = Math.round(ms / 60_000);
  return { hours: Math.floor(minutes / 60), minutes: minutes % 60 };
}

type StatProps = { label: string; value: string | null; unit?: string };

function Stat({ label, value, unit }: StatProps) {
  return (
    <div>
      <dt>{label}</dt>
      <dd>
        {value ?? "–"}
        {value !== null && unit && <small>{unit}</small>}
      </dd>
    </div>
  );
}

type WeekProps = { days: Day[]; error: string | null };

/** The latest day in full, with the week beside it. Pointing at a day shows it. */
export function Week({ days, error }: WeekProps) {
  const latest = days.length - 1;
  const [picked, setPicked] = useState<number | null>(null);
  const shown = Math.min(picked ?? latest, latest);
  const day = days[shown];
  const { name, label } = zone(day.recovery);
  const asleep = day.asleepMs === null ? null : duration(day.asleepMs);
  // One beat of the mark takes as long as one of your heart's, at rest.
  const beat = { "--beat": `${60 / (day.restingBpm ?? 60)}s` } as CSSProperties;

  return (
    <div className={`week ${name}`} style={beat}>
      <section className="hero">
        <p className="when">
          <i className="mark" />
          {dayName(day)}
          {error && (
            <span className="stale" role="status" title={error}>
              Not updating
            </span>
          )}
        </p>
        <p className="score">
          {day.recovery === null ? "–" : Math.round(day.recovery)}
          {day.recovery !== null && <small>%</small>}
        </p>
        <p className="zone">{label}</p>
      </section>

      <div className="days" onMouseLeave={() => setPicked(null)}>
        {days.map((each, index) => (
          <button
            key={each.start}
            className={`${zone(each.recovery).name} ${index === shown ? "shown" : ""}`}
            aria-label={`${dayName(each)}: ${
              each.recovery === null
                ? "not scored"
                : `${Math.round(each.recovery)}% recovery`
            }`}
            onMouseEnter={() => setPicked(index)}
            onFocus={() => setPicked(index)}
            onBlur={() => setPicked(null)}
          >
            <span className="track">
              <span
                className="bar"
                style={{ height: `${Math.max(each.recovery ?? 0, 4)}%` }}
              />
            </span>
            {dateOf(each).toLocaleDateString(undefined, { weekday: "narrow" })}
          </button>
        ))}
      </div>

      <dl>
        <Stat
          label="HRV"
          value={day.hrvMs === null ? null : `${Math.round(day.hrvMs)}`}
          unit="ms"
        />
        <Stat
          label="Resting HR"
          value={
            day.restingBpm === null ? null : `${Math.round(day.restingBpm)}`
          }
          unit="bpm"
        />
        <Stat
          label="Asleep"
          value={
            asleep &&
            `${asleep.hours}:${String(asleep.minutes).padStart(2, "0")}`
          }
          unit="h"
        />
        <Stat label="Strain" value={day.strain?.toFixed(1) ?? null} />
      </dl>
    </div>
  );
}
