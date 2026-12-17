import { AnimatePresence, motion } from "motion/react";
import { AlertTriangle, Bookmark, Info, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { useApp } from "../lib/state";
import type { ProviderInfo, SettingDef, Settings, Value } from "../lib/types";
import { Button, ProviderMark, Select, Switch, TermsInput } from "./ui";

/** Provider-specific caveats, shown inline under the controls. */
function warnings(p: ProviderInfo, s: Settings): string[] {
  const w: string[] = [];
  const terms = (s.keyterms as string[] | undefined)?.length ?? 0;
  if (p.id === "deepgram") {
    if (terms && s.model !== "nova-3") w.push("Custom words only work with Nova-3.");
    if (s.model === "whisper" && s.diarize) w.push("Whisper on Deepgram doesn't label speakers.");
    if (s.language === "multi" && s.model !== "nova-3") w.push("Multilingual needs Nova-3.");
  }
  if (p.id === "speechmatics" && s.language === "auto" && (s.operating_point === "melia-1" || s.operating_point === "oak-1"))
    w.push("Melia 1 and Oak 1 don't support auto-detect; they switch languages on their own.");
  if (p.id === "assemblyai" && (s.keyterms as string[] | undefined)?.some((t) => t.split(/\s+/).length > 6))
    w.push("Each custom word or phrase can be at most 6 words.");
  if (p.id === "gladia" && s.model === "solaria-3" && !["en", "fr", "de", "es", "it"].includes(String(s.language)))
    w.push("Solaria-3 needs one fixed language: English, French, German, Spanish or Italian.");
  if (p.id === "elevenlabs" && (s.keyterms as string[] | undefined)?.some((t) => t.split(/\s+/).length > 5 || t.length > 50))
    w.push("Each custom word or phrase can be at most 5 words and 50 characters.");
  if (p.id === "azure" && s.model === "llm" && !AZURE_LLM_REGIONS.includes(String(s.region ?? "eastus")))
    w.push("Enhanced (LLM) is only offered in East US, West US, West US 2, North Europe, West Europe, Central India and Southeast Asia.");
  if (p.id === "google" && (s.keyterms as string[] | undefined)?.some((t) => t.length > 100))
    w.push("Custom words over 100 characters are skipped.");
  return w;
}

const AZURE_LLM_REGIONS = ["centralindia", "eastus", "northeurope", "southeastasia", "westeurope", "westus", "westus2"];

/** Neutral notes about what a provider can't do. */
function notes(p: ProviderInfo): string[] {
  if (p.id === "groq")
    return [
      "Whisper doesn't label speakers.",
      "Files over 25 MB are compressed with ffmpeg first, and very long recordings are sent in 30-minute parts.",
    ];
  if (p.id === "google")
    return [
      "Audio is converted with ffmpeg and sent in 25-minute parts. Speakers are numbered per part (2·1 is speaker 1 in part 2).",
    ];
  if (p.id === "azure") return ["Recordings over 2 hours are sent in 100-minute parts."];
  return [];
}

function Control({ d, value, onChange }: { d: SettingDef; value: Value; onChange: (v: Value) => void }) {
  if (d.kind === "toggle")
    return (
      <label className="flex items-start justify-between gap-4 py-1">
        <span>
          <span className="block text-[13px] font-[450]">{d.label}</span>
          <span className="block text-[11.5px] leading-snug text-ink-3">{d.help}</span>
        </span>
        <span className="pt-0.5">
          <Switch checked={Boolean(value)} onChange={onChange} />
        </span>
      </label>
    );
  return (
    <div className="py-1">
      <div className="mb-1.5 flex items-baseline justify-between gap-3">
        <span className="text-[13px] font-[450]">{d.label}</span>
      </div>
      {d.kind === "select" ? (
        <Select value={value} options={d.options} onChange={onChange} />
      ) : (
        <TermsInput value={(value as string[]) ?? []} onChange={onChange} placeholder="Type a word and press Enter" />
      )}
      <p className="mt-1.5 text-[11.5px] leading-snug text-ink-3">{d.help}</p>
    </div>
  );
}

export function SettingsPanel({ useCache, setUseCache }: { useCache: boolean; setUseCache: (v: boolean) => void }) {
  const { provider, settingsFor, setSetting, presets, savePreset, deletePreset, replaceSettings, setProviderId, toast } = useApp();
  const [naming, setNaming] = useState(false);
  const [name, setName] = useState("");
  if (!provider) return null;
  const s = settingsFor(provider.id);
  const groups: { id: SettingDef["group"]; title: string }[] = [
    { id: "common", title: "Basics" },
    { id: "provider", title: `${provider.name} options` },
    { id: "connection", title: "Connection" },
  ];
  const warns = warnings(provider, s);

  return (
    <aside className="card flex flex-col p-5">
      <div className="flex items-center gap-3">
        <ProviderMark mono={provider.monogram} color={provider.color} size={30} />
        <div className="min-w-0">
          <div className="text-[14px] font-medium">Settings</div>
          <div className="truncate text-[11.5px] text-ink-3">{provider.flow}</div>
        </div>
      </div>

      <AnimatePresence mode="wait" initial={false}>
        <motion.div
          key={provider.id}
          initial={{ opacity: 0, x: 8, filter: "blur(2px)" }}
          animate={{ opacity: 1, x: 0, filter: "blur(0px)" }}
          exit={{ opacity: 0, x: -8, filter: "blur(2px)" }}
          transition={{ duration: 0.2, ease: [0.23, 1, 0.32, 1] }}
        >
          {groups.map((g) => {
            const defs = provider.settings.filter((d) => d.group === g.id);
            if (!defs.length) return null;
            return (
              <section key={g.id} className="mt-5">
                <h4 className="mb-1.5 text-[11px] font-medium uppercase tracking-[0.07em] text-ink-3">{g.title}</h4>
                <div className="flex flex-col gap-2.5">
                  {defs.map((d) => (
                    <Control key={d.key} d={d} value={s[d.key]} onChange={(v) => setSetting(provider.id, d.key, v)} />
                  ))}
                </div>
              </section>
            );
          })}

          {notes(provider).map((n) => (
            <div key={n} className="mt-3 flex gap-2 rounded-[10px] bg-black/[0.035] px-3 py-2 text-[12px] leading-snug text-ink-2">
              <Info className="mt-px size-3.5 shrink-0 text-ink-3" /> {n}
            </div>
          ))}

          <AnimatePresence initial={false}>
            {warns.map((w) => (
              <motion.div
                key={w}
                initial={{ opacity: 0, height: 0 }}
                animate={{ opacity: 1, height: "auto" }}
                exit={{ opacity: 0, height: 0 }}
                transition={{ duration: 0.2 }}
                className="overflow-hidden"
              >
                <div className="mt-3 flex gap-2 rounded-[10px] bg-warn-bg px-3 py-2 text-[12px] leading-snug text-warn">
                  <AlertTriangle className="mt-px size-3.5 shrink-0" /> {w}
                </div>
              </motion.div>
            ))}
          </AnimatePresence>
        </motion.div>
      </AnimatePresence>

      <div className="my-5 h-px bg-line" />

      <label className="flex items-start justify-between gap-4">
        <span>
          <span className="block text-[13px] font-[450]">Reuse earlier results</span>
          <span className="block text-[11.5px] leading-snug text-ink-3">Same file and settings load from History, so no credit is used.</span>
        </span>
        <Switch checked={useCache} onChange={setUseCache} />
      </label>

      <div className="my-5 h-px bg-line" />

      <h4 className="mb-2 text-[11px] font-medium uppercase tracking-[0.07em] text-ink-3">Presets</h4>
      <div className="flex flex-col gap-1">
        <AnimatePresence initial={false}>
          {presets.map((p) => (
            <motion.div
              key={p.name}
              layout
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: "auto" }}
              exit={{ opacity: 0, height: 0 }}
              className="group flex items-center gap-2 overflow-hidden"
            >
              <button
                onClick={() => {
                  setProviderId(p.provider);
                  replaceSettings(p.provider, p.settings);
                  toast(`Loaded “${p.name}”`, "good");
                }}
                className="flex h-8 flex-1 items-center gap-2 rounded-[9px] px-2 text-left text-[13px] hover:bg-hover"
              >
                <Bookmark className="size-3.5 text-ink-3" />
                <span className="truncate">{p.name}</span>
              </button>
              <button
                aria-label={`Delete preset ${p.name}`}
                onClick={() => deletePreset(p.name)}
                className="grid size-7 place-items-center rounded-[8px] text-ink-3 opacity-0 transition-opacity hover:bg-hover hover:text-bad group-hover:opacity-100"
              >
                <Trash2 className="size-3.5" />
              </button>
            </motion.div>
          ))}
        </AnimatePresence>
        {naming ? (
          <form
            className="flex gap-1.5"
            onSubmit={(e) => {
              e.preventDefault();
              if (!name.trim()) return;
              savePreset({ name: name.trim(), provider: provider.id, settings: s });
              toast(`Saved preset “${name.trim()}”`, "good");
              setName("");
              setNaming(false);
            }}
          >
            <input
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              onKeyDown={(e) => e.key === "Escape" && setNaming(false)}
              placeholder="e.g. Landcare meetings"
              className="h-8 min-w-0 flex-1 rounded-[9px] bg-white px-2.5 text-[13px] shadow-[0_0_0_1px_var(--color-line-strong)] outline-none placeholder:text-ink-3 focus:shadow-[0_0_0_1px_rgb(0_0_0/0.25)]"
            />
            <Button size="sm" variant="primary" type="submit">
              Save
            </Button>
          </form>
        ) : (
          <button onClick={() => setNaming(true)} className="flex h-8 items-center gap-2 rounded-[9px] px-2 text-[13px] text-ink-2 hover:bg-hover hover:text-ink">
            <Plus className="size-3.5" /> Save current settings
          </button>
        )}
      </div>
    </aside>
  );
}
