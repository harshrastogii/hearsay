import { AnimatePresence, motion } from "motion/react";
import { ArrowUpRight, Eye, EyeOff, FileJson, KeyRound, Lock, Trash2 } from "lucide-react";
import { useState } from "react";
import { ConnectionCheck } from "../components/ConnectionCheck";
import { TopBar } from "../components/Shell";
import { Badge, Button, ProviderMark, Select } from "../components/ui";
import { api, openUrl, pickJson } from "../lib/api";
import { cx } from "../lib/format";
import { providerStatus, useApp } from "../lib/state";
import { keyStore } from "../lib/platform";
import type { ProviderInfo } from "../lib/types";

export function ProvidersPage() {
  const { providers } = useApp();
  const ready = providers.filter((p) => p.available);
  const soon = providers.filter((p) => !p.available);
  return (
    <div className="mx-auto max-w-[1120px] pb-10">
      <TopBar title="Providers & keys" subtitle="Add an API key for each service, then check it works before you upload anything." />
      <div className="grid grid-cols-1 items-start gap-4 xl:grid-cols-2">
        {ready.map((p, i) => (
          <div key={p.id} className="rise" style={{ animationDelay: `${i * 60}ms` }}>
            <ProviderCard p={p} />
          </div>
        ))}
      </div>

      {soon.length > 0 && (
        <>
      <div className="mb-3 mt-10 flex items-baseline justify-between px-1">
        <h2 className="text-[15px] font-medium">Coming next</h2>
        <span className="text-[12.5px] text-ink-3">Each one is a small adapter. The rest of the app already supports them.</span>
      </div>
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        {soon.map((p, i) => (
          <div key={p.id} className="card rise flex flex-col gap-3 p-4" style={{ animationDelay: `${180 + i * 40}ms` }}>
            <ProviderMark mono={p.monogram} color={p.color} size={30} muted />
            <div>
              <div className="text-[13px] font-medium">{p.name}</div>
              <div className="mt-0.5 text-[11.5px] leading-snug text-ink-3">{p.tagline}</div>
            </div>
          </div>
        ))}
      </div>
        </>
      )}
    </div>
  );
}

function ProviderCard({ p }: { p: ProviderInfo }) {
  const { keys, checks, settingsFor, setSetting } = useApp();
  const st = providerStatus(keys, checks, p.id);
  const k = keys[p.id];
  const conn = p.settings.filter((s) => s.group === "connection");
  const settings = settingsFor(p.id);
  const last = checks[p.id];

  return (
    <section className="card flex h-full flex-col p-5">
      <header className="flex items-start gap-3.5">
        <ProviderMark mono={p.monogram} color={p.color} size={40} />
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <h3 className="text-[16px] font-medium tracking-[-0.01em]">{p.name}</h3>
          </div>
          <p className="mt-0.5 text-[12.5px] text-ink-2">{p.tagline}</p>
        </div>
        <AnimatePresence mode="popLayout" initial={false}>
          <motion.span key={st.label} initial={{ opacity: 0, scale: 0.9 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.9 }} transition={{ duration: 0.18 }}>
            <Badge tone={st.tone}>{st.label}</Badge>
          </motion.span>
        </AnimatePresence>
      </header>

      <div className="my-5 h-px bg-line" />

      <KeyField p={p} />

      {conn.map((d) => (
        <div key={d.key} className="mt-4 flex items-center justify-between gap-4">
          <div>
            <div className="text-[13px] font-medium">{d.label}</div>
            <div className="text-[11.5px] text-ink-3">{d.help}</div>
          </div>
          <Select className="w-[200px]" value={settings[d.key]} options={d.options} onChange={(v) => setSetting(p.id, d.key, v)} align="end" />
        </div>
      ))}

      <div className="mt-auto pt-5">
        <ConnectionCheck provider={p} disabled={!k?.saved} />
        {last && (
          <div className="mt-2.5 text-right text-[11.5px] text-ink-3">
            Last checked {new Date(last.at).toLocaleString([], { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })}
          </div>
        )}
      </div>
    </section>
  );
}

function KeyField({ p }: { p: ProviderInfo }) {
  const { keys, setKey, toast } = useApp();
  const k = keys[p.id];
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const showInput = !k?.saved || editing;

  async function doSave() {
    setBusy(true);
    setErr(null);
    try {
      setKey(p.id, await api.saveKey(p.id, draft));
      setDraft("");
      setEditing(false);
      toast(`${p.name} key saved to ${keyStore}`, "good");
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div>
      <div className="mb-2 flex items-center justify-between">
        <span className="text-[13px] font-medium">{p.id === "google" ? "API key or service account" : "API key"}</span>
        <button onClick={() => openUrl(p.keyUrl)} className="flex items-center gap-0.5 text-[12px] text-ink-3 hover:text-ink">
          Get a key <ArrowUpRight className="size-3" />
        </button>
      </div>
      <AnimatePresence mode="wait" initial={false}>
        {showInput ? (
          <motion.div key="input" initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -4 }} transition={{ duration: 0.16 }}>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (draft.trim()) doSave();
              }}
              className="flex gap-2"
            >
              <div className="flex h-9 flex-1 items-center gap-2 rounded-[11px] bg-white pl-3 pr-1.5 shadow-[0_0_0_1px_var(--color-line-strong)] focus-within:shadow-[0_0_0_1px_rgb(0_0_0/0.25),0_0_0_4px_rgb(0_0_0/0.04)]">
                <KeyRound className="size-3.5 shrink-0 text-ink-3" />
                <input
                  autoFocus={editing}
                  type={show ? "text" : "password"}
                  value={draft}
                  onChange={(e) => setDraft(e.target.value)}
                  placeholder={p.id === "google" ? "Paste an API key, or choose a JSON file below" : `Paste your ${p.name} key`}
                  spellCheck={false}
                  autoComplete="off"
                  className="h-full min-w-0 flex-1 bg-transparent font-mono text-[12.5px] outline-none placeholder:font-sans placeholder:text-ink-3"
                />
                <button type="button" aria-label={show ? "Hide key" : "Show key"} onClick={() => setShow(!show)} className="grid size-7 place-items-center rounded-[8px] text-ink-3 hover:bg-hover hover:text-ink">
                  {show ? <EyeOff className="size-3.5" /> : <Eye className="size-3.5" />}
                </button>
              </div>
              <Button type="submit" variant="primary" disabled={!draft.trim() || busy}>
                {busy ? "Saving…" : "Save"}
              </Button>
              {editing && (
                <Button type="button" variant="ghost" onClick={() => { setEditing(false); setDraft(""); setErr(null); }}>
                  Cancel
                </Button>
              )}
            </form>
            {p.id === "google" && (
              <button
                type="button"
                onClick={async () => {
                  const path = await pickJson();
                  if (!path) return;
                  setBusy(true);
                  setErr(null);
                  try {
                    setKey(p.id, await api.saveKeyFile(p.id, path));
                    setEditing(false);
                    toast(`Service account saved to ${keyStore}`, "good");
                  } catch (e) {
                    setErr(String(e));
                  } finally {
                    setBusy(false);
                  }
                }}
                className="press mt-2 flex items-center gap-1.5 rounded-[8px] px-1 py-0.5 text-[12px] text-ink-2 hover:text-ink"
              >
                <FileJson className="size-3.5" /> Use a service-account JSON file instead
              </button>
            )}
            <AnimatePresence>
              {err && (
                <motion.p initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} className="mt-2 text-[12px] text-bad">
                  {err}
                </motion.p>
              )}
            </AnimatePresence>
          </motion.div>
        ) : (
          <motion.div key="saved" initial={{ opacity: 0, y: 4 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -4 }} transition={{ duration: 0.16 }} className="flex items-center gap-2">
            <div className="flex h-9 min-w-0 flex-1 items-center gap-2.5 rounded-[11px] bg-[#f7f7f6] px-3 shadow-[inset_0_0_0_1px_var(--color-line)]">
              <Lock className="size-3.5 shrink-0 text-ink-3" />
              <span className="num min-w-0 truncate text-[12.5px] text-ink-2">{k?.hint ?? "••••••••••••"}</span>
              <span className={cx("ml-auto shrink-0 whitespace-nowrap text-[11.5px]", k?.source === "env" ? "text-warn" : "text-ink-3")}>
                {k?.source === "env" ? `From $${p.envVar}` : `In ${keyStore}`}
              </span>
            </div>
            {k?.source === "env" ? (
              <Button
                onClick={async () => {
                  try {
                    setKey(p.id, await api.importEnvKey(p.id));
                    toast(`Saved to ${keyStore}`, "good");
                  } catch (e) {
                    toast(String(e), "bad");
                  }
                }}
              >
                Save to {keyStore}
              </Button>
            ) : (
              <Button onClick={() => setEditing(true)}>Replace</Button>
            )}
            {k?.source === "keychain" && (
              <Button
                variant="ghost"
                aria-label="Remove key"
                title="Remove key"
                className="w-9 px-0"
                onClick={async () => {
                  try {
                    setKey(p.id, await api.deleteKey(p.id));
                    toast(`${p.name} key removed`);
                  } catch (e) {
                    toast(String(e), "bad");
                  }
                }}
              >
                <Trash2 className="size-3.5" />
              </Button>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
