import { AnimatePresence, motion } from "motion/react";
import { Check, RotateCw, X } from "lucide-react";
import { useState } from "react";
import { api, NOT_NOW } from "../lib/api";
import { cx } from "../lib/format";
import { useApp } from "../lib/state";
import type { CheckResult, Progress, ProviderInfo } from "../lib/types";
import { Button, Ring, Switch, useSmooth } from "./ui";

type Phase = "idle" | "running" | "ok" | "warn" | "fail";

const STEPS = (name: string, full: boolean) =>
  [
    { id: "key", label: "API key found" },
    { id: "reach", label: `Reached ${name}` },
    { id: "auth", label: "Key accepted" },
    ...(full
      ? [
          { id: "upload", label: "Test clip sent" },
          { id: "process", label: "Test clip transcribed" },
          { id: "verify", label: "Words match" },
        ]
      : []),
  ] as const;

/**
 * "Check connection": a real, step-by-step test. Each step reports actual
 * progress from the app (key lookup → reaching the server → key accepted →
 * sending a 5-second clip → transcribing → comparing the words).
 */
export function ConnectionCheck({ provider, disabled }: { provider: ProviderInfo; disabled?: boolean }) {
  const { settingsFor, recordCheck, toast } = useApp();
  const [full, setFull] = useState(true);
  const [phase, setPhase] = useState<Phase>("idle");
  const [prog, setProg] = useState<Progress | null>(null);
  const [result, setResult] = useState<CheckResult | null>(null);
  const [error, setError] = useState<{ msg: string; stage: string } | null>(null);
  const pct = useSmooth(phase === "idle" ? 0 : (prog?.pct ?? 0));
  const steps = STEPS(provider.name, full);
  const stageIdx = steps.findIndex((s) => s.id === prog?.stage);
  const currentIdx = prog?.stage === "done" ? steps.length : stageIdx;

  async function run() {
    setPhase("running");
    setResult(null);
    setError(null);
    setProg({ pct: 1, stage: "key", label: "Looking for your API key", detail: null });
    let last: Progress | null = null;
    try {
      const r = await api.checkProvider(provider.id, settingsFor(provider.id), full, (p) => {
        last = p;
        setProg(p);
      });
      setResult(r);
      recordCheck(provider.id, r);
      setPhase(r.ok ? "ok" : "warn");
      toast(r.ok ? `${provider.name} is working` : `${provider.name}: unexpected result`, r.ok ? "good" : "bad");
    } catch (e) {
      const msg = String(e);
      if (msg === NOT_NOW) return setPhase("idle"); // says nothing about the connection
      setError({ msg, stage: (last as Progress | null)?.stage ?? "key" });
      recordCheck(provider.id, { ok: false, full, heard: null, expected: "", matchPct: null, latencyMs: 0, model: null, message: msg });
      setPhase("fail");
    }
  }

  const tone = phase === "ok" ? "good" : phase === "fail" || phase === "warn" ? "bad" : "ink";
  const failIdx = error ? Math.max(0, steps.findIndex((s) => s.id === error.stage)) : -1;

  return (
    <div>
      <div className="flex items-center justify-between gap-3">
        <label className="flex items-center gap-2.5 text-[12.5px] text-ink-2">
          <Switch checked={full} onChange={setFull} disabled={phase === "running"} />
          <span>
            Include a test transcription
            <span className="block text-[11.5px] text-ink-3">{full ? "Sends a 5-second clip (a fraction of a cent)" : "Key check only, uses no credit"}</span>
          </span>
        </label>
        <Button
          variant={phase === "idle" ? "primary" : "secondary"}
          onClick={run}
          disabled={disabled || phase === "running"}
          icon={phase !== "idle" && phase !== "running" ? <RotateCw className="size-3.5" /> : undefined}
        >
          {phase === "running" ? "Checking…" : phase === "idle" ? "Check connection" : "Check again"}
        </Button>
      </div>

      <AnimatePresence initial={false}>
        {phase !== "idle" && (
          <motion.div
            key="panel"
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: "auto", opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={{ duration: 0.32, ease: [0.32, 0.72, 0, 1] }}
            className="overflow-hidden"
          >
            <div className="mt-4 rounded-[14px] bg-[#f7f7f6] p-4 shadow-[inset_0_0_0_1px_var(--color-line)]">
              <div className="flex items-center gap-4">
                <div className="relative grid place-items-center">
                  <Ring pct={pct} size={64} stroke={5} tone={tone} />
                  <div className="absolute inset-0 grid place-items-center">
                    <AnimatePresence mode="popLayout" initial={false}>
                      {phase === "running" ? (
                        <motion.span key="pct" exit={{ opacity: 0, scale: 0.8, filter: "blur(2px)" }} className="num text-[15px] font-medium">
                          {Math.round(pct)}%
                        </motion.span>
                      ) : (
                        <motion.span
                          key="icon"
                          initial={{ opacity: 0, scale: 0.6, filter: "blur(3px)" }}
                          animate={{ opacity: 1, scale: 1, filter: "blur(0px)" }}
                          transition={{ type: "spring", duration: 0.45, bounce: 0.3 }}
                          className={cx("grid size-8 place-items-center rounded-full", phase === "ok" ? "bg-good-bg text-good" : "bg-bad-bg text-bad")}
                        >
                          {phase === "ok" ? <Check className="size-4.5" strokeWidth={2.5} /> : <X className="size-4.5" strokeWidth={2.5} />}
                        </motion.span>
                      )}
                    </AnimatePresence>
                  </div>
                </div>
                <div className="min-w-0 flex-1">
                  <AnimatePresence mode="wait" initial={false}>
                    <motion.div
                      key={phase === "running" ? prog?.label : phase}
                      initial={{ opacity: 0, y: 4, filter: "blur(2px)" }}
                      animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
                      exit={{ opacity: 0, y: -4, filter: "blur(2px)" }}
                      transition={{ duration: 0.18 }}
                    >
                      <div className="text-[15px] font-medium tracking-[-0.01em]">
                        {phase === "running" && prog?.label}
                        {phase === "ok" && (result?.full ? "Model is working" : "Connected — key accepted")}
                        {phase === "warn" && "Key works, but the result looks off"}
                        {phase === "fail" && "Connection failed"}
                      </div>
                      <div className="mt-0.5 truncate text-[12.5px] text-ink-2">
                        {phase === "running" && (prog?.detail ?? `Step ${Math.min(currentIdx + 1, steps.length)} of ${steps.length}`)}
                        {(phase === "ok" || phase === "warn") && result && (
                          <span className="num">
                            {(result.latencyMs / 1000).toFixed(1)}s round trip
                            {result.matchPct != null && ` · ${result.matchPct}% word match`}
                            {result.model && ` · ${result.model}`}
                          </span>
                        )}
                        {phase === "fail" && <span className="whitespace-normal text-bad">{error?.msg}</span>}
                      </div>
                    </motion.div>
                  </AnimatePresence>
                </div>
              </div>

              {/* step list */}
              <ol className="mt-4 grid grid-cols-2 gap-x-4 gap-y-2">
                {steps.map((s, i) => {
                  const failed = phase === "fail" && i === failIdx;
                  const done = phase === "ok" || phase === "warn" ? true : phase === "fail" ? i < failIdx : i < currentIdx;
                  const active = phase === "running" && i === currentIdx;
                  return (
                    <li key={s.id} className={cx("flex items-center gap-2 text-[12.5px] transition-colors duration-200", done ? "text-ink" : active ? "text-ink" : failed ? "text-bad" : "text-ink-3")}>
                      <span className="relative grid size-[18px] shrink-0 place-items-center">
                        <AnimatePresence mode="popLayout" initial={false}>
                          {done ? (
                            <motion.span
                              key="d"
                              initial={{ scale: 0.5, opacity: 0 }}
                              animate={{ scale: 1, opacity: 1 }}
                              transition={{ type: "spring", duration: 0.35, bounce: 0.35 }}
                              className="grid size-[18px] place-items-center rounded-full bg-good-fill text-white"
                            >
                              <Check className="size-3" strokeWidth={3} />
                            </motion.span>
                          ) : failed ? (
                            <motion.span key="f" initial={{ scale: 0.5, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} className="grid size-[18px] place-items-center rounded-full bg-bad text-white">
                              <X className="size-3" strokeWidth={3} />
                            </motion.span>
                          ) : active ? (
                            <motion.span key="a" className="size-[14px] animate-spin rounded-full border-[1.8px] border-ink/15 border-t-ink [animation-duration:700ms]" />
                          ) : (
                            <motion.span key="p" className="size-[7px] rounded-full bg-ink-4" />
                          )}
                        </AnimatePresence>
                      </span>
                      {s.label}
                    </li>
                  );
                })}
              </ol>

              {/* what it heard */}
              <AnimatePresence>
                {result?.heard && (
                  <motion.div
                    initial={{ opacity: 0, y: 6 }}
                    animate={{ opacity: 1, y: 0 }}
                    transition={{ delay: 0.15, duration: 0.3, ease: [0.23, 1, 0.32, 1] }}
                    className="mt-4 rounded-[11px] bg-white p-3 shadow-[0_0_0_1px_var(--color-line)]"
                  >
                    <div className="mb-1 text-[11px] font-medium uppercase tracking-[0.06em] text-ink-3">It heard</div>
                    <p className="selectable text-[13px] leading-relaxed">“{result.heard}”</p>
                  </motion.div>
                )}
              </AnimatePresence>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
