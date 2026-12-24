import { KeyRound, LockKeyhole, RefreshCw } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, NOT_NOW, onLocked } from "../lib/api";
import { useApp } from "../lib/state";
import { Button } from "./ui";

/**
 * macOS asks for the login password before it lets a new or updated app open
 * saved keys. Out of the blue that looks like a trick, so this comes first and
 * says what it's for. Nothing is read until the person presses Continue.
 */
export function KeychainNotice() {
  const { setKey, provider: current } = useApp();
  const dialog = useRef<HTMLDialogElement>(null);
  const [ask, setAsk] = useState<{ provider: string; done: () => void; stop: (why: string) => void } | null>(null);
  const [waiting, setWaiting] = useState(false);

  useEffect(() => onLocked((provider) => new Promise((done, stop) => setAsk({ provider, done, stop }))), []);
  useEffect(() => {
    if (ask) dialog.current?.showModal();
  }, [ask]);

  function close(then: () => void) {
    dialog.current?.close();
    setWaiting(false);
    setAsk(null);
    then();
  }

  async function go() {
    if (!ask) return;
    setWaiting(true);
    try {
      setKey(ask.provider, await api.unlockKeys(ask.provider));
      close(ask.done);
    } catch (e) {
      close(() => ask.stop(String(e)));
    }
  }

  if (!ask || !current) return null;
  return (
    <dialog
      ref={dialog}
      aria-labelledby="keychain-title"
      onCancel={(e) => {
        e.preventDefault(); // Escape
        if (!waiting) close(() => ask.stop(NOT_NOW));
      }}
      className="notice m-auto w-[440px] rounded-[20px] bg-white p-6 text-ink shadow-[var(--shadow-pop)]"
    >
      <span className="grid size-11 place-items-center rounded-[13px] bg-black/[0.05]">
        <LockKeyhole className="size-5" strokeWidth={1.7} />
      </span>
      <h2 id="keychain-title" className="mt-4 text-[17px] font-medium tracking-[-0.01em]">
        Your Mac is about to ask for your password
      </h2>
      <p className="mt-1.5 text-[13.5px] leading-relaxed text-ink-2">Your API keys are locked in your Mac's Keychain. macOS checks with you before a new or updated app can open them.</p>
      <ul className="mt-4 space-y-3 text-[13px] leading-snug text-ink-2">
        <li className="flex gap-3">
          <LockKeyhole className="mt-px size-4 shrink-0 text-ink-3" strokeWidth={1.8} />
          <span>
            <b className="font-medium text-ink">Saymoth never sees your password.</b> It's the one you log in to this Mac with, and it goes only to macOS.
          </span>
        </li>
        <li className="flex gap-3">
          <KeyRound className="mt-px size-4 shrink-0 text-ink-3" strokeWidth={1.8} />
          <span>It's only for the API keys you saved in Saymoth. Saymoth doesn't open anything else in your Keychain.</span>
        </li>
        <li className="flex gap-3">
          <RefreshCw className="mt-px size-4 shrink-0 text-ink-3" strokeWidth={1.8} />
          <span>You'll normally see it once after an update, not every time you open Saymoth.</span>
        </li>
      </ul>
      <div className="mt-6 flex justify-end gap-2">
        <Button variant="ghost" disabled={waiting} onClick={() => close(() => ask.stop(NOT_NOW))}>
          Not now
        </Button>
        <Button variant="primary" autoFocus disabled={waiting} onClick={go}>
          {waiting ? "Waiting for macOS…" : "Continue"}
        </Button>
      </div>
    </dialog>
  );
}
