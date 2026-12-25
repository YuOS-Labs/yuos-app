/** Yu, at the foot of the calendar: ask about it, or say what should be in it. */

import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { type CalEvent, type Change, frame, t } from "./api.ts";
import { shortDay, timeRange, weekStart } from "./dates.ts";
import { Icon, type IconName } from "./icons.tsx";
import { eventItem } from "./items.ts";
import { Beam, Shimmer, Tool, cx, ease, soft } from "./parts.tsx";
import { accept, ask, discard, firstWeekday, forgetYu, openYu, stopYu, useStore } from "./store.ts";

export function Composer() {
  const yu = useStore((state) => state.yu);
  const [text, setText] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const talk = useRef<HTMLDivElement>(null);
  const { open, thinking, said, changes, about } = yu;
  const week = useStore((state) => state.view === "week");
  // Makes room for what it proposes.
  const first = open && week ? changes.find((change) => change.event)?.event : undefined;
  const place = first && (eventItem(first, []).first - weekStart(eventItem(first, []).first, firstWeekday()) > 2 ? "left" : "right");

  useEffect(() => { if (open) input.current?.focus({ preventScroll: true }); }, [open]);
  useEffect(() => { talk.current?.scrollTo({ top: talk.current.scrollHeight, behavior: "smooth" }); }, [said, thinking, changes]);
  useEffect(() => {
    if (!open) return;
    const press = (event: PointerEvent): void => {
      const target = event.target as Element;
      // Looking around the calendar while there are proposals on it doesn't put them away.
      if (!box.current?.contains(target) && !changes.length && !thinking && !target.closest(".popover, .toast")) openYu(false);
    };
    addEventListener("pointerdown", press);
    return () => removeEventListener("pointerdown", press);
  }, [open, changes.length, thinking]);

  const send = (prompt: string): void => {
    if (!prompt.trim() || thinking) return;
    setText("");
    void ask(prompt.trim());
  };
  const ideas = about ? [t("Move this to a better time"), t("What should I prepare?")] : [t("What’s on today?"), t("Plan my tasks for today"), t("Find a free hour this week")];

  return (
    <motion.div
      ref={box} layout className={cx("composer", open && "open", thinking && "thinking", place)} transition={soft} style={{ borderRadius: 24 }}
      onKeyDown={(event) => { if (event.key === "Escape") { event.stopPropagation(); if (thinking) stopYu(); else openYu(false); input.current?.blur(); } }}
    >
      {thinking && <Beam />}
      <AnimatePresence initial={false} mode="popLayout">
        {open && (said.length > 0 || thinking || changes.length > 0) && (
          <motion.div layout="position" className="talk" ref={talk} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.2 }}>
            {said.map((one, index) => (
              <motion.p key={index} className={one.who} initial={{ opacity: 0, y: 8, filter: "blur(4px)" }} animate={{ opacity: 1, y: 0, filter: "blur(0px)" }} transition={{ duration: 0.35, ease }}>{one.text}</motion.p>
            ))}
            {thinking && <motion.p className="yu" initial={{ opacity: 0 }} animate={{ opacity: 1 }}><Shimmer text={t("Looking at your calendar…")} /></motion.p>}
            {yu.denied && frame() && <button type="button" className="primary small" onClick={() => void frame()!.call("allow_ai")}>{t("Open Settings")}</button>}
            <AnimatePresence>
              {changes.map((change, index) => <Proposal key={`${change.tool} ${index} ${change.event?.id ?? change.before?.id ?? change.args.title}`} change={change} order={index} />)}
            </AnimatePresence>
            {changes.length > 1 && (
              <motion.div layout className="both">
                <button type="button" className="primary small" onClick={() => void accept(changes)}>{t("Accept all")}</button>
                <button type="button" className="chip" onClick={() => discard()}>{t("Discard")}</button>
              </motion.div>
            )}
          </motion.div>
        )}
        {open && !said.length && !thinking && (
          <motion.div layout="position" className="ideas" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.25, ease }}>
            {ideas.map((idea) => <button key={idea} type="button" className="chip" onClick={() => send(idea)}>{idea}</button>)}
          </motion.div>
        )}
      </AnimatePresence>
      <motion.div layout="position" className="ask">
        <span className="orb"><Icon name="spark" size={16} /></span>
        {about && open && <button type="button" className="chip off" onClick={() => openYu(true)}>{about.title || t("New event")}<Icon name="close" size={11} /></button>}
        <textarea
          ref={input} rows={1} value={text} placeholder={t("Ask Yu, or say what to add")} spellCheck={false}
          onFocus={() => { if (!open) openYu(true); }} onChange={(event) => setText(event.target.value.replaceAll("\n", " "))}
          onKeyDown={(event) => {
            if (event.key !== "Enter" || event.nativeEvent.isComposing) return;
            event.preventDefault();
            if (text.trim()) send(text);
            else if (changes.length) void accept(changes);
          }}
        />
        <AnimatePresence initial={false} mode="popLayout">
          {open && said.length > 0 && !thinking && !text && <motion.span key="new" initial={{ opacity: 0, scale: 0.7 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.7 }}><Tool icon="plus" label={t("New conversation")} onClick={forgetYu} size={15} /></motion.span>}
          {(text || thinking) && (
            <motion.button
              key="send" type="button" className="send" aria-label={thinking ? t("Stop") : t("Send")} initial={{ opacity: 0, scale: 0.5 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.5 }} transition={soft}
              onClick={() => { if (thinking) stopYu(); else send(text); }}
            ><Icon name={thinking ? "stop" : "up"} size={16} /></motion.button>
          )}
        </AnimatePresence>
      </motion.div>
    </motion.div>
  );
}

const LOOK: Record<string, IconName> = {
  create: "plus", update: "clock", delete: "trash", task_create: "todo", task_update: "todo", task_complete: "check", task_delete: "trash",
};

function when(event: CalEvent): string {
  const item = eventItem(event, []);
  return item.allDay ? shortDay(item.first) : `${shortDay(item.first)} ${timeRange(item.start, item.end)}`;
}

/** One thing Yu would do. */
function Proposal({ change, order }: { change: Change; order: number }) {
  const { tool, args, event, before } = change;
  const lists = useStore((state) => state.lists);
  const title = event?.title ?? (args.title as string | undefined) ?? before?.title ?? "";
  const color = event ? eventItem(event, lists).color : "var(--ink-3)";
  const moved = event && before?.start && (before.start !== event.start || before.end !== event.end);
  const said = event ? when(event) : before?.start && tool === "delete" ? when(before) : typeof args.due === "string" ? shortDay(Math.round(Date.parse(args.due.slice(0, 10)) / 864e5)) : "";
  return (
    <motion.div
      layout className={cx("proposal", tool.endsWith("delete") && "gone")} style={{ "--c": color } as never}
      initial={{ opacity: 0, y: 12, scale: 0.97 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, scale: 0.94, transition: { duration: 0.15 } }} transition={{ ...soft, delay: order * 0.05 }}
    >
      <Icon name={LOOK[tool] ?? "calendar"} size={15} />
      <div><strong>{title}</strong><small>{moved && <s>{when(before)}</s>}{said}{event?.location && ` · ${event.location}`}</small></div>
      <Tool icon="close" label={t("Discard")} size={14} onClick={() => discard(change)} />
      <button type="button" className="tool yes" aria-label={t("Accept")} title={t("Accept")} onClick={() => void accept([change])}><Icon name="check" /></button>
    </motion.div>
  );
}
