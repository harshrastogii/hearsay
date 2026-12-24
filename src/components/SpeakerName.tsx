import { Pencil } from "lucide-react";
import { useRef, useState } from "react";
import { cx, speakerColor, speakerLabel } from "../lib/format";
import type { Transcript } from "../lib/types";

/** The transcript with speakers who share a name counted as one person, for
 *  when the provider heard one person as two. */
export function byPerson(t: Transcript): Transcript {
  const first = new Map<string, string>();
  const person = new Map<string, string>();
  for (const sp of t.speakers) {
    const name = speakerLabel(t, sp);
    if (!first.has(name)) first.set(name, sp);
    person.set(sp, first.get(name)!);
  }
  if (first.size === t.speakers.length) return t;
  const one = <T extends { speaker: string | null }>(x: T): T => (x.speaker == null ? x : { ...x, speaker: person.get(x.speaker) ?? x.speaker });
  return { ...t, speakers: [...first.values()], segments: t.segments.map(one), words: t.words.map(one) };
}

/** A speaker's name. Click it to change it, everywhere at once. */
export function SpeakerName({ t, sp, onRename, className }: { t: Transcript; sp: string; onRename: (sp: string, name: string) => void; className?: string }) {
  const [draft, setDraft] = useState<string | null>(null);
  const done = useRef(false);
  const label = speakerLabel(t, sp);
  const finish = (save: boolean) => {
    if (done.current) return;
    done.current = true;
    const name = (draft ?? "").trim();
    if (save && name !== (t.names[sp] ?? "")) onRename(sp, name);
    setDraft(null);
  };
  return (
    <div data-name className={cx("flex min-w-0 items-center gap-1.5", className)} onClick={(e) => e.stopPropagation()}>
      <span className="size-2 shrink-0 rounded-full" style={{ background: speakerColor(sp, t.speakers) }} />
      {draft === null ? (
        <button
          title={`Change the name “${label}”`}
          onClick={() => {
            done.current = false;
            setDraft(t.names[sp] ?? "");
          }}
          className="group/name -mx-1 flex min-w-0 items-center gap-1 rounded-[6px] px-1 text-left hover:bg-black/[0.05]"
        >
          <span className="truncate">{label}</span>
          <Pencil className="size-3 shrink-0 text-ink-3 opacity-0 transition-opacity group-hover/name:opacity-100 group-focus-visible/name:opacity-100" />
        </button>
      ) : (
        <input
          autoFocus
          aria-label={`Name for ${label}`}
          placeholder={`Speaker ${sp}`}
          value={draft}
          maxLength={60}
          onFocus={(e) => e.target.select()}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={(e) => document.activeElement !== e.target && finish(true)}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing) return;
            if (e.key === "Enter") finish(true);
            if (e.key === "Escape") finish(false);
          }}
          className="-mx-1 w-full min-w-0 rounded-[6px] bg-white px-1 text-ink shadow-[0_0_0_1px_rgb(0_0_0/0.25),0_0_0_3px_rgb(0_0_0/0.04)] outline-none placeholder:text-ink-3"
        />
      )}
    </div>
  );
}
