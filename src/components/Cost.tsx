import * as Popover from "@radix-ui/react-popover";
import { AnimatePresence, motion } from "motion/react";
import { ArrowUpRight, Info } from "lucide-react";
import { openUrl } from "../lib/api";
import { CHECKED, estimate, money, perHour, rateFor } from "../lib/cost";
import { humanDuration } from "../lib/format";
import type { ProviderInfo, Settings } from "../lib/types";

/** What the files about to be transcribed should cost, and how that was worked out. */
export function Cost({ provider: p, settings, lengths, useCache }: { provider: ProviderInfo; settings: Settings; /** Seconds, or null when a length isn't known. */ lengths: (number | null)[]; useCache: boolean }) {
  const rate = rateFor(p.id, settings);
  if (!rate) return null;
  const known = lengths.filter((l): l is number => l !== null);
  const missing = lengths.length - known.length;
  const hour = `${rate.atMost ? "Up to" : "About"} ${money(perHour(rate), rate.currency)} an hour`;
  const total = known.length ? estimate(rate, known) : hour;
  const model = p.settings.find((d) => ["model", "model_id", "speech_model", "operating_point"].includes(d.key));
  const modelName = model?.options.find((o) => o.value === settings[model.key])?.label ?? p.name;

  return (
    <Popover.Root>
      <Popover.Trigger aria-label={`Cost: ${total}. How it's worked out`} className="press group -mx-1.5 flex w-fit items-center gap-1.5 rounded-[8px] px-1.5 py-0.5 text-[14px] font-medium text-ink hover:bg-hover data-[state=open]:bg-hover">
        <AnimatePresence mode="popLayout" initial={false}>
          <motion.span key={total} initial={{ opacity: 0, filter: "blur(2px)" }} animate={{ opacity: 1, filter: "blur(0px)" }} exit={{ opacity: 0, filter: "blur(2px)" }} transition={{ duration: 0.16 }} className="tabular-nums whitespace-nowrap">
            {total}
          </motion.span>
        </AnimatePresence>
        <Info className="size-3.5 text-ink-3 group-hover:text-ink" />
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content align="start" side="top" sideOffset={8} collisionPadding={12} className="pop z-50 w-[310px] rounded-[16px] bg-white p-4 text-[13px] shadow-[var(--shadow-pop)]">
          <div className="font-medium">Cost estimate</div>
          <dl className="mt-3 flex flex-col gap-1.5">
            {rate.parts.map((x) => (
              <Line key={x.label ?? "model"} k={x.label ?? modelName} v={`${money(x.hour, rate.currency)} an hour`} />
            ))}
            {known.length > 0 && <Line k={lengths.length > 1 ? `${known.length} file${known.length === 1 ? "" : "s"}` : "Length"} v={humanDuration(known.reduce((a, b) => a + b, 0))} />}
            <div className="my-1 h-px bg-line" />
            <Line k="Total" v={total} strong />
          </dl>
          {missing > 0 && <p className="mt-2.5 text-[12px] leading-snug text-warn">{lengths.length === 1 ? "The length of this file isn't known, so this is the price for each hour." : `Doesn't include ${missing} file${missing === 1 ? "" : "s"} whose length isn't known.`}</p>}
          <p className="mt-2.5 text-[12px] leading-snug text-ink-3">
            {p.name}'s public price on {CHECKED}, before tax. {rate.note ? `${rate.note} ` : ""}
            {p.name} charges your account directly, so your free credit or plan can make it less.
            {useCache && " Files already in History with the same settings cost nothing."}
          </p>
          <button onClick={() => void openUrl(rate.url)} className="mt-3 flex items-center gap-0.5 text-[12px] text-ink-2 hover:text-ink">
            Check today's prices <ArrowUpRight className="size-3" />
          </button>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

function Line({ k, v, strong }: { k: string; v: string; strong?: boolean }) {
  return (
    <div className="flex items-baseline justify-between gap-4">
      <dt className={strong ? "font-medium" : "text-ink-2"}>{k}</dt>
      <dd className={strong ? "font-medium tabular-nums" : "tabular-nums"}>{v}</dd>
    </div>
  );
}
