import { AnimatePresence, motion } from "motion/react";
import { ArrowDown, RotateCw, Sparkles } from "lucide-react";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { bytes, cx } from "../lib/format";
import { useApp } from "../lib/state";
import { appVersion, checkForUpdate, restart, type AvailableUpdate } from "../lib/updates";

type Phase = "idle" | "checking" | "downloading" | "installing" | "restarting" | "error";

const EASE = [0.23, 1, 0.32, 1] as const;
const SIX_HOURS = 6 * 60 * 60 * 1000;

/**
 * Sidebar footer: the current version with "Check for updates", and a card
 * that slides in when a new version is out, then shows real download
 * progress, installs it and restarts the app.
 */
export function Updates({ collapsed, onExpand }: { collapsed: boolean; onExpand: () => void }) {
  const { toast } = useApp();
  const [current, setCurrent] = useState("");
  const [update, setUpdate] = useState<AvailableUpdate | null>(null);
  const [phase, setPhase] = useState<Phase>("idle");
  const [progress, setProgress] = useState<{ got: number; total: number | null }>({ got: 0, total: null });
  const [dismissed, setDismissed] = useState<string | null>(null);
  const busy = useRef(false);

  const check = useCallback(
    async (manual: boolean) => {
      if (busy.current) return;
      busy.current = true;
      if (manual) setPhase("checking");
      try {
        const u = await checkForUpdate();
        setUpdate(u);
        if (manual) {
          setDismissed(null);
          if (!u) toast(`You're on the latest version`, "good");
        }
      } catch {
        if (manual) toast("Couldn't check for updates. Are you online?", "bad");
      } finally {
        busy.current = false;
        setPhase((p) => (p === "checking" ? "idle" : p));
      }
    },
    [toast],
  );

  useEffect(() => {
    appVersion().then(setCurrent);
    const first = setTimeout(() => check(false), 4000);
    const again = setInterval(() => check(false), SIX_HOURS);
    return () => {
      clearTimeout(first);
      clearInterval(again);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function install() {
    if (!update) return;
    busy.current = true;
    setPhase("downloading");
    setProgress({ got: 0, total: null });
    try {
      await update.install((got, total) => {
        setProgress({ got, total });
        if (total && got >= total) setPhase("installing");
      });
      setPhase("restarting");
      await restart();
    } catch {
      setPhase("error");
    } finally {
      busy.current = false;
    }
  }

  const show = update && dismissed !== update.version;
  const pct = progress.total ? Math.min(1, progress.got / progress.total) : 0;

  return (
    <>
      <AnimatePresence initial={false}>
        {show && collapsed && (
          <motion.button
            key="dot"
            onClick={onExpand}
            title={`Hearsay ${update.version} is available`}
            initial={{ opacity: 0, scale: 0.9 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.9 }}
            transition={{ duration: 0.2, ease: EASE }}
            className="press relative mx-auto mb-2 grid size-9 place-items-center rounded-[10px] bg-ink text-white"
          >
            <ArrowDown className="size-4" strokeWidth={2} />
            <span className="absolute -right-0.5 -top-0.5 size-2.5 rounded-full border-2 border-white bg-good" />
          </motion.button>
        )}
        {show && !collapsed && (
          <motion.div
            key="card"
            initial={{ opacity: 0, y: 10, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 6, scale: 0.98 }}
            transition={{ duration: 0.32, ease: EASE }}
            className="mb-2 overflow-hidden rounded-[12px] bg-ink p-3 text-white shadow-[0_8px_24px_-8px_rgb(0_0_0/0.35)]"
          >
            <div className="flex items-center gap-1.5 text-[12.5px] font-medium">
              <Sparkles className="size-3.5 text-good-fill" strokeWidth={2} />
              Hearsay {update.version} is ready
            </div>
            <div className="mt-0.5 text-[11.5px] leading-snug text-white/55">
              {update.notes ? firstLine(update.notes) : `You have ${update.current}.`}
            </div>

            <AnimatePresence mode="wait" initial={false}>
              {phase === "idle" || phase === "checking" ? (
                <Swap k="ask">
                  <div className="mt-2.5 flex gap-1.5">
                    <button onClick={install} className="press h-7 flex-1 rounded-[8px] bg-white text-[12px] font-medium text-ink hover:bg-white/90">
                      Update now
                    </button>
                    <button onClick={() => setDismissed(update.version)} className="press h-7 rounded-[8px] px-2.5 text-[12px] text-white/60 hover:bg-white/10 hover:text-white">
                      Later
                    </button>
                  </div>
                </Swap>
              ) : phase === "error" ? (
                <Swap k="error">
                  <div className="mt-2.5 flex items-center justify-between gap-2">
                    <span className="text-[11.5px] text-[#ffb4b0]">The update didn't finish.</span>
                    <button onClick={install} className="press flex h-7 items-center gap-1 rounded-[8px] bg-white/10 px-2.5 text-[12px] hover:bg-white/15">
                      <RotateCw className="size-3" /> Try again
                    </button>
                  </div>
                </Swap>
              ) : (
                <Swap k="progress">
                  <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-white/15">
                    <motion.div
                      className={cx("h-full origin-left rounded-full bg-white", phase !== "downloading" && "sheen")}
                      initial={{ scaleX: 0 }}
                      animate={{ scaleX: phase === "downloading" ? pct : 1 }}
                      transition={{ duration: 0.25, ease: EASE }}
                    />
                  </div>
                  <div className="num mt-1.5 flex justify-between text-[11px] text-white/55">
                    <span>{phase === "downloading" ? "Downloading" : phase === "installing" ? "Installing" : "Restarting"}</span>
                    <span>
                      {phase === "downloading" && progress.total
                        ? `${bytes(progress.got)} of ${bytes(progress.total)}`
                        : phase === "downloading"
                          ? bytes(progress.got)
                          : ""}
                    </span>
                  </div>
                </Swap>
              )}
            </AnimatePresence>
          </motion.div>
        )}
      </AnimatePresence>

      {!collapsed && current && (
        <button
          onClick={() => check(true)}
          disabled={phase !== "idle" && phase !== "error"}
          className="mt-0.5 flex w-full items-center justify-between rounded-[8px] px-3 py-1 text-[11.5px] text-ink-3 transition-colors duration-150 hover:text-ink-2 disabled:hover:text-ink-3"
        >
          <span className="num">Hearsay {current}</span>
          <span>{phase === "checking" ? "Checking…" : "Check for updates"}</span>
        </button>
      )}
    </>
  );
}

function Swap({ k, children }: { k: string; children: ReactNode }) {
  return (
    <motion.div
      key={k}
      initial={{ opacity: 0, filter: "blur(2px)" }}
      animate={{ opacity: 1, filter: "blur(0px)" }}
      exit={{ opacity: 0, filter: "blur(2px)" }}
      transition={{ duration: 0.16 }}
    >
      {children}
    </motion.div>
  );
}

function firstLine(notes: string) {
  const line = notes.split("\n").map((l) => l.replace(/^[#*\-\s]+/, "").trim()).find(Boolean) ?? "";
  return line.length > 90 ? line.slice(0, 88) + "…" : line;
}
