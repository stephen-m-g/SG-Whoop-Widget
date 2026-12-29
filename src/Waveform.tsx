import { useEffect, useRef } from "react";

/** In CSS pixels. The size matches the recovery's in App.css. */
const SIZE = 158;
const RADIUS = 61;
/** Nothing is drawn outside these: the text is within, and the border beyond. */
const INNER = 50.5;
/** Three digits are wider. */
const INNER_AT_100 = 56;
const OUTER = 71.5;

type Look = {
  /** How far the waves reach either side of the ring. Past 10 the tips are cut off. */
  height: number;
  /** 0 for smooth waves, up to 1 for spikes. */
  jagged: number;
  speed: number;
  /** Particles in each strand. Enough of them make a solid line. */
  dots: number;
  /** How far the loose particles stray from the waves. */
  haze: number;
  /** How lively the loose particles are. */
  flow: number;
  /** How many loose particles there are. */
  loose: number;
};

/**
 * The look at some scores. Those in between are blended, apart from a step where
 * the color changes, at 67 and 34. Below 20 only the spikes grow: what's left of
 * the smooth waves stays the same size, so that the ring keeps its roundness.
 */
const LOOKS: [score: number, look: Look][] = [
  [100, { height: 2.8, jagged: 0, speed: 0.8, dots: 190, haze: 5, flow: 1, loose: 420 }],
  [80, { height: 3.2, jagged: 0, speed: 0.8, dots: 190, haze: 5, flow: 1, loose: 420 }],
  [67, { height: 5, jagged: 0, speed: 0.9, dots: 165, haze: 4, flow: 1, loose: 420 }],
  [66, { height: 7.5, jagged: 0, speed: 1.2, dots: 155, haze: 3.5, flow: 1, loose: 420 }],
  [34, { height: 10, jagged: 0.25, speed: 1.6, dots: 170, haze: 3, flow: 1, loose: 420 }],
  [33, { height: 8.5, jagged: 0.35, speed: 0.9, dots: 190, haze: 8, flow: 1.5, loose: 700 }],
  [20, { height: 9.1, jagged: 0.61, speed: 1, dots: 190, haze: 8.8, flow: 1.5, loose: 780 }],
  [0, { height: 11.6, jagged: 0.69, speed: 1, dots: 228, haze: 8.8, flow: 1.5, loose: 780 }],
];

/** Nearly flat, while there's no score yet. */
const WAITING: Look = {
  height: 1,
  jagged: 0,
  speed: 0.6,
  dots: 150,
  haze: 3,
  flow: 1,
  loose: 420,
};

function lookAt(score: number | null): Look {
  if (score === null) return WAITING;
  const next = LOOKS.findIndex(([at]) => at <= score);
  if (next <= 0) return LOOKS[Math.max(next, 0)][1];
  const [above, from] = LOOKS[next - 1];
  const [below, to] = LOOKS[next];
  const along = (above - score) / (above - below);
  const blend = (key: keyof Look) => from[key] + (to[key] - from[key]) * along;
  const jagged = blend("jagged");
  // Spikes are only sharp with a particle right at each tip.
  const step = jagged > 0.3 ? SPIKES : 1;
  return {
    height: blend("height"),
    jagged,
    speed: blend("speed"),
    dots: Math.round(blend("dots") / step) * step,
    haze: blend("haze"),
    flow: blend("flow"),
    loose: Math.round(blend("loose")),
  };
}

const TURN = 2 * Math.PI;
const STRANDS = 4;
const SPIKES = 38;

/** Always the same scatter of numbers from 0 to 1. */
function scatter(index: number, salt: number) {
  const value = Math.sin(index * 127.1 + salt * 311.7) * 43758.5453;
  return value - Math.floor(value);
}

/** From -1 to 1. Whole numbers of waves, so that the ends of the ring meet. */
function smooth(angle: number, time: number, strand: number) {
  const shift = strand * 0.8;
  const ripple =
    0.5 * Math.sin(9 * angle + 1.3 * time + shift) +
    0.3 * Math.sin(14 * angle - 1.9 * time + shift * 1.7) +
    0.2 * Math.sin(5 * angle + 0.9 * time - shift);
  // Loud in some places and quiet in others, drifting around the ring.
  const loudness = 0.68 + 0.32 * Math.sin(3 * angle - 0.6 * time);
  return Math.tanh(1.8 * ripple * loudness);
}

/**
 * From -1 to 1. Straight lines between points that move in and out, further when
 * it's more jagged. Each strand trails behind the last, as an afterglow.
 */
function spiky(angle: number, time: number, strand: number, jagged: number) {
  const usual = 0.45 + 0.17 * jagged;
  const tip = (index: number) => {
    const spike = index % SPIKES;
    const rate = 1 + 2 * scatter(spike, 1);
    const phase = rate * (time - strand * 0.6) + TURN * scatter(spike, 2);
    const reach = usual + (1 - usual) * Math.sin(phase);
    return spike % 2 ? -reach : reach;
  };
  const along = (((angle / TURN) % 1) + 1) % 1 * SPIKES;
  const index = Math.floor(along);
  const height = tip(index) + (tip(index + 1) - tip(index)) * (along - index);
  return height * (1 - strand * 0.15);
}

type WaveformProps = {
  score: number | null;
  /** Its color, by its class in App.css. */
  zone: string;
  moving: boolean;
};

/**
 * A ring of particles around the recovery. It ripples gently in the green, gets
 * wavier the lower the score, and is jagged in the red.
 */
export default function Waveform({ score, zone, moving }: WaveformProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    const context = canvas?.getContext("2d");
    if (!canvas || !context || !moving) return;
    const look = lookAt(score);
    const inner = Math.round(score ?? 0) === 100 ? INNER_AT_100 : INNER;

    // Sharp enough for when the circle swells.
    const density = devicePixelRatio * 1.1;
    canvas.width = canvas.height = Math.round(SIZE * density);
    context.scale(canvas.width / SIZE, canvas.width / SIZE);
    context.translate(SIZE / 2, SIZE / 2);
    context.fillStyle = getComputedStyle(canvas).color;

    const wave = (angle: number, time: number, strand: number) =>
      look.height *
      ((1 - look.jagged) * smooth(angle, time, strand) +
        look.jagged * spiky(angle, time, strand, look.jagged));

    // Spaces the spikes unevenly.
    const nudge = (angle: number) =>
      look.jagged * (0.07 * Math.sin(3 * angle + 1) + 0.045 * Math.sin(7 * angle));

    /** Adds a particle, which `fill` then paints with the rest. */
    const add = (angle: number, offset: number, size: number) => {
      const wanted = RADIUS + offset;
      const radius = Math.min(OUTER - size, Math.max(inner + size, wanted));
      const x = Math.cos(angle + nudge(angle)) * radius;
      const y = Math.sin(angle + nudge(angle)) * radius;
      context.moveTo(x + size, y);
      context.arc(x, y, size, 0, TURN);
    };
    const fill = (alpha: number) => {
      context.globalAlpha = alpha;
      context.fill();
      context.beginPath();
    };

    const draw = (time: number, strength: number) => {
      context.clearRect(-SIZE / 2, -SIZE / 2, SIZE, SIZE);
      context.beginPath();

      // Around spikes they're a cloud, as following them would hide it.
      const follow = score !== null && score < 34 ? 0.35 : 1;
      const swing = Math.min(0.3 * look.flow, 1);
      for (let index = 0; index < look.loose; index++) {
        const drift = (scatter(index, 3) - 0.5) * 0.12 * look.flow * time;
        const angle = TURN * scatter(index, 4) + drift;
        // Most stay close.
        const stray = (scatter(index, 5) + scatter(index, 6) - 1) * 2;
        const sway = 1 - swing + swing * Math.sin(look.flow * time + index);
        add(
          angle,
          wave(angle, time, index % STRANDS) * strength * follow +
            stray * sway * look.haze,
          0.4 + 0.5 * scatter(index, 7),
        );
        if (index === look.loose >> 1) fill(0.4);
      }
      fill(0.75);

      for (let strand = STRANDS - 1; strand >= 0; strand--) {
        const near = 1 - strand / STRANDS;
        // Every other strand sits between the dots of the last, unless that
        // would blunt the spikes.
        const between = look.jagged < 0.5 ? (strand % 2) / 2 : 0;
        for (let dot = 0; dot < look.dots; dot++) {
          const angle = ((dot + between) / look.dots) * TURN;
          add(angle, wave(angle, time, strand) * strength, 0.55 + near * 0.65);
        }
        fill(0.25 + near * 0.75);
      }
    };

    if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
      draw(0, 1);
      return;
    }

    // Starts as a plain circle, and builds up as the recovery lands.
    let began: number | undefined;
    let frame = requestAnimationFrame(function next(now) {
      began ??= now;
      const seconds = (now - began) / 1000;
      const built = Math.min(1, Math.max(0, seconds - 0.2) / 0.9);
      draw(seconds * look.speed, 1 - (1 - built) ** 3);
      frame = requestAnimationFrame(next);
    });
    return () => cancelAnimationFrame(frame);
  }, [score, zone, moving]);

  return <canvas ref={canvasRef} className="waveform" aria-hidden />;
}
