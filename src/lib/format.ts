export function clock(sec: number, withHours = false): string {
  const s = Math.max(0, Math.floor(sec));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  const mm = String(m).padStart(h || withHours ? 2 : 1, "0");
  return `${h || withHours ? h + ":" : ""}${mm}:${String(r).padStart(2, "0")}`;
}

export function humanDuration(sec: number): string {
  const s = Math.round(sec);
  if (s < 60) return `${s}s`;
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  if (h) return `${h}h ${m}m`;
  return r ? `${m}m ${r}s` : `${m}m`;
}

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1048576) return `${(n / 1024).toFixed(0)} KB`;
  if (n < 1073741824) return `${(n / 1048576).toFixed(1)} MB`;
  return `${(n / 1073741824).toFixed(2)} GB`;
}

export function relDate(iso: string): string {
  const d = new Date(iso);
  const now = new Date();
  const days = Math.floor((now.setHours(0, 0, 0, 0) - new Date(d).setHours(0, 0, 0, 0)) / 86400000);
  const time = d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  if (days === 0) return `Today, ${time}`;
  if (days === 1) return `Yesterday, ${time}`;
  if (days < 7) return d.toLocaleDateString([], { weekday: "long" }) + `, ${time}`;
  return d.toLocaleDateString([], { day: "numeric", month: "short", year: days > 300 ? "numeric" : undefined });
}

export const fmtInt = (n: number) => n.toLocaleString("en-AU");

/** Pastel speaker palette, matched to the reference's source colours. */
export const SPEAKER_COLORS = ["#F2C14E", "#8FD694", "#7CCFD3", "#8FB0EA", "#C59BE6", "#F2A0B6", "#F5AE6E", "#A9B4C2"];
export const speakerColor = (sp: string | null, order: string[]) =>
  sp == null ? "#C4C4C3" : SPEAKER_COLORS[Math.max(0, order.indexOf(sp)) % SPEAKER_COLORS.length];

/** The name someone gave a speaker, or "Speaker 1". */
export const speakerLabel = (t: { names: Record<string, string> }, sp: string | null) => (sp == null ? "Unlabelled" : (t.names[sp] ?? `Speaker ${sp}`));

export function cx(...c: (string | false | null | undefined)[]) {
  return c.filter(Boolean).join(" ");
}
