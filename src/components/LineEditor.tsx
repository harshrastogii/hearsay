import { useEffect, useLayoutEffect, useRef, useState } from "react";

/** One transcript line as a text box, laid out exactly like the text it
 *  replaces. Leaving it any way but Escape keeps what was typed. */
export function LineEditor({ text, select, onDone, commit }: {
  text: string;
  /** What to select when it opens; the end of the line if nothing. */
  select: [number, number] | null;
  /** `next` is 1 or -1 to carry on to the line after or before. */
  onDone: (text: string | null, next: number) => void;
  /** Lets the list finish this line before opening another. */
  commit: React.RefObject<(() => void) | null>;
}) {
  const [draft, setDraft] = useState(text);
  const box = useRef<HTMLTextAreaElement>(null);
  const done = useRef(false);
  const latest = useRef({ draft, onDone });
  latest.current = { draft, onDone };

  const finish = (keep: boolean, next = 0) => {
    if (done.current) return;
    done.current = true;
    latest.current.onDone(keep ? latest.current.draft : null, next);
  };

  useLayoutEffect(() => {
    const el = box.current!;
    el.focus({ preventScroll: true });
    el.setSelectionRange(...(select ?? [text.length, text.length]));
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  useLayoutEffect(() => {
    const el = box.current!;
    el.style.height = "0";
    el.style.height = `${el.scrollHeight}px`;
  }, [draft]);

  useEffect(() => {
    commit.current = () => finish(true);
    return () => {
      commit.current = null;
      // The page was left with this line still open.
      if (!done.current && latest.current.draft !== text) finish(true);
    };
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <textarea
      ref={box}
      aria-label="Fix this line"
      value={draft}
      rows={1}
      spellCheck
      onChange={(e) => setDraft(e.target.value.replace(/\s*\n\s*/g, " "))}
      // Switching to another app isn't leaving the line.
      onBlur={(e) => document.activeElement !== e.target && finish(true)}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return;
        if (e.key === "Enter") finish(true);
        else if (e.key === "Escape") finish(false);
        else if (e.key === "Tab") finish(true, e.shiftKey ? -1 : 1);
        else return;
        e.preventDefault();
      }}
      className="-mx-2 -my-1 block w-[calc(100%+16px)] resize-none overflow-hidden rounded-[8px] bg-white px-2 py-1 text-[14px] leading-[1.65] shadow-[0_0_0_1px_rgb(0_0_0/0.25),0_0_0_4px_rgb(0_0_0/0.04)] outline-none"
    />
  );
}
