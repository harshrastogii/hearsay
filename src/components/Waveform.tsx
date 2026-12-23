import { useEffect, useRef } from "react";
import type { Levels } from "../lib/recorder";

const BAR = 3;
const GAP = 3;
const EVERY = 80; // ms between bars

/** Speech is mostly quiet samples; this lifts it so it reads as a shape. */
const shape = (v: number) => Math.min(1, Math.pow(v, 0.55) * 1.05);

function useCanvas(draw: (g: CanvasRenderingContext2D, w: number, h: number) => void, live: boolean, deps: unknown[]) {
  const ref = useRef<HTMLCanvasElement>(null);
  const fn = useRef(draw);
  fn.current = draw;
  useEffect(() => {
    const c = ref.current!;
    const g = c.getContext("2d")!;
    let raf = 0;
    const paint = () => {
      const r = window.devicePixelRatio || 1;
      const { clientWidth: w, clientHeight: h } = c;
      if (c.width !== Math.round(w * r) || c.height !== Math.round(h * r)) {
        c.width = Math.round(w * r);
        c.height = Math.round(h * r);
      }
      g.setTransform(r, 0, 0, r, 0, 0);
      g.clearRect(0, 0, w, h);
      fn.current(g, w, h);
      if (live) raf = requestAnimationFrame(paint);
    };
    paint();
    const ro = new ResizeObserver(() => !live && paint());
    ro.observe(c);
    return () => {
      cancelAnimationFrame(raf);
      ro.disconnect();
    };
  }, [live, ...deps]); // eslint-disable-line react-hooks/exhaustive-deps
  return ref;
}

function bar(g: CanvasRenderingContext2D, x: number, h: number, v: number) {
  const tall = Math.max(BAR, shape(v) * h);
  g.beginPath();
  g.roundRect(x, (h - tall) / 2, BAR, tall, BAR / 2);
  g.fill();
}

/** Scrolls left as you speak. The newest sound is at the right edge. */
export function LiveWave({ levels, active }: { levels: Levels; active: boolean }) {
  const ref = useCanvas(
    (g, w, h) => {
      const pitch = BAR + GAP;
      const slide = Math.min(1, (performance.now() - levels.at) / EVERY) * pitch;
      const n = Math.ceil(w / pitch) + 1;
      for (let i = 0; i < n; i++) {
        const v = levels.bars[levels.bars.length - 1 - i];
        g.fillStyle = v === undefined ? "rgb(0 0 0 / 0.1)" : active ? "#161616" : "#9a9a99";
        bar(g, w - i * pitch - (v === undefined && !levels.bars.length ? BAR : slide), h, v ?? 0);
      }
    },
    active,
    [levels],
  );
  return <canvas ref={ref} aria-hidden className="h-28 w-full [mask-image:linear-gradient(90deg,transparent,black_18%)]" />;
}

/** A finished recording. Click or use the arrow keys to move through it. */
export function SeekWave({ peaks, at, duration, onSeek }: { peaks: number[] | null; at: number; duration: number; onSeek: (sec: number) => void }) {
  const pct = duration > 0 ? at / duration : 0;
  const ref = useCanvas(
    (g, w, h) => {
      const pitch = BAR + GAP;
      const n = Math.floor((w + GAP) / pitch);
      const top = Math.max(0.05, ...(peaks ?? []));
      for (let i = 0; i < n; i++) {
        let v = 0;
        if (peaks?.length) {
          const a = Math.floor((i * peaks.length) / n);
          const b = Math.max(a + 1, Math.floor(((i + 1) * peaks.length) / n));
          for (let k = a; k < b; k++) v = Math.max(v, peaks[k]);
        }
        g.fillStyle = (i + 0.5) / n <= pct ? "#161616" : "#c9c9c8";
        bar(g, i * pitch, h, (v / top) * 0.9);
      }
    },
    false,
    [peaks, pct],
  );
  const drag = useRef(false);
  const seek = (e: React.PointerEvent) => {
    const r = e.currentTarget.getBoundingClientRect();
    onSeek(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * duration);
  };
  return (
    <div
      role="slider"
      tabIndex={0}
      aria-label="Position in recording"
      aria-valuemin={0}
      aria-valuemax={Math.round(duration)}
      aria-valuenow={Math.round(at)}
      onKeyDown={(e) => {
        const by = e.key === "ArrowRight" ? 5 : e.key === "ArrowLeft" ? -5 : 0;
        if (!by) return;
        e.preventDefault();
        onSeek(Math.min(duration, Math.max(0, at + by)));
      }}
      onPointerDown={(e) => {
        drag.current = true;
        e.currentTarget.setPointerCapture(e.pointerId);
        seek(e);
      }}
      onPointerMove={(e) => drag.current && seek(e)}
      onPointerUp={() => (drag.current = false)}
      onPointerCancel={() => (drag.current = false)}
      className="rounded-[10px]"
    >
      <canvas ref={ref} aria-hidden className="block h-24 w-full" />
    </div>
  );
}
