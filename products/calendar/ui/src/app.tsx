/** The window as a whole. */

import { AnimatePresence, LayoutGroup, motion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { type CalEvent, type Task, call, frame, t } from "./api.ts";
import { Composer } from "./composer.tsx";
import { type Day, dayOf, formatDay, formatTime, longDay, monthOf, monthStart, shortDay, today, weekStart, yearOf } from "./dates.ts";
import { Carried } from "./drag.tsx";
import { EventCard } from "./event-card.tsx";
import { Icon } from "./icons.tsx";
import { eventItem, eventKey } from "./items.ts";
import { Choices, Controls, Menu, Party, Pills, Popover, Rolling, Shimmer, Tool, cx, ease, grip, soft } from "./parts.tsx";
import { Side } from "./side.tsx";
import {
  type View, draftSoon, fail, firstWeekday, get, openLink, openYu, perform, reveal, say, set, show, start, step,
  toggleSide, toggleTodo, useStore,
} from "./store.ts";
import { Todo } from "./todo.tsx";
import { AgendaView, YearView } from "./views/far.tsx";
import { DayList, MonthView } from "./views/month.tsx";
import { TimeView } from "./views/time.tsx";

const VIEWS: { value: View; label: string }[] = [
  { value: "day", label: "Day" }, { value: "week", label: "Week" }, { value: "month", label: "Month" }, { value: "year", label: "Year" }, { value: "agenda", label: "Agenda" },
];

export function App() {
  const ready = useStore((state) => state.ready);
  const view = useStore((state) => state.view);
  const side = useStore((state) => state.side);
  const todo = useStore((state) => state.todo);
  const party = useStore((state) => state.party);

  useEffect(() => {
    start();
    const own = frame();
    if (own) {
      own.open = (link) => void openLink(link);
      if (own.link) void openLink(own.link);
    }
  }, []);
  useKeys();
  useFiles();

  return (
    <LayoutGroup>
      <div className={cx("app", side && "with-side", todo && "with-todo", frame() && "framed")}>
        <AnimatePresence initial={false}>
          {side && (
            <motion.div key="side" className="side-slot" initial={{ width: 0, opacity: 0, x: -24 }} animate={{ width: 252, opacity: 1, x: 0 }} exit={{ width: 0, opacity: 0, x: -24 }} transition={soft}><Side /></motion.div>
          )}
        </AnimatePresence>
        <main className="board">
          <Bar />
          <div className="views">
            <AnimatePresence mode="popLayout" initial={false}>
              <motion.div
                key={view === "day" || view === "week" ? "time" : view} className="view"
                initial={{ opacity: 0, scale: 0.985, filter: "blur(6px)" }} animate={{ opacity: 1, scale: 1, filter: "blur(0px)" }} exit={{ opacity: 0, scale: 1.01, filter: "blur(6px)", transition: { duration: 0.16 } }} transition={{ duration: 0.34, ease }}
              >
                {view === "day" && <TimeView key="day" days={1} />}
                {view === "week" && <TimeView key="week" days={7} />}
                {view === "month" && <MonthView />}
                {view === "year" && <YearView />}
                {view === "agenda" && <AgendaView />}
              </motion.div>
            </AnimatePresence>
          </div>
          <div className="foot"><Toasts />{ready && <Composer />}</div>
        </main>
        <AnimatePresence initial={false}>
          {todo && (
            <motion.div key="todo" className="todo-slot-side" initial={{ width: 0, opacity: 0, x: 24 }} animate={{ width: 296, opacity: 1, x: 0 }} exit={{ width: 0, opacity: 0, x: 24 }} transition={soft}><Todo /></motion.div>
          )}
        </AnimatePresence>
      </div>
      <EventCard />
      <Carried />
      <Party turn={party} />
    </LayoutGroup>
  );
}

/** What the title says about the days that are shown. */
function heading(view: View, day: Day): { text: string; order: number } {
  if (view === "year") return { text: String(yearOf(day)), order: yearOf(day) * 12 };
  if (view === "day") return { text: longDay(day), order: day };
  if (view === "week") {
    const first = weekStart(day, firstWeekday());
    const [a, b] = [monthOf(first), monthOf(first + 6)];
    if (a !== b) return { text: `${formatDay(first, { month: "short" })} – ${formatDay(first + 6, { month: "short", year: "numeric" })}`, order: a + 0.5 };
  }
  return { text: formatDay(monthStart(monthOf(day)), { month: "long", year: "numeric" }), order: monthOf(day) };
}

function Bar() {
  const view = useStore((state) => state.view);
  const day = useStore((state) => state.day);
  const side = useStore((state) => state.side);
  const todo = useStore((state) => state.todo);
  const left = useStore((state) => state.tasks).filter((task) => !task.completed && !task.deleted && task.today).length;
  const { text, order } = heading(view, day);
  return (
    <header className="bar-top" {...grip}>
      <Tool icon="side" label={side ? t("Hide sidebar") : t("Show sidebar")} onClick={toggleSide} size={17} />
      <h1><Rolling text={text} order={order} /></h1>
      <div className="steps">
        <Tool icon="left" label={t("Back")} onClick={() => step(-1)} />
        <button type="button" className={cx("now-button", day === today() && "here")} onClick={() => show({ day: today() })}>{t("Today")}</button>
        <Tool icon="right" label={t("Forward")} onClick={() => step(1)} />
      </div>
      <span className="gap" />
      <Pills items={VIEWS.map(({ value, label }) => ({ value, label: t(label) }))} value={view} onChange={(view) => show({ view })} />
      <Menu className="tool view-menu" label={t("View")} items={() => VIEWS.map(({ value, label }) => ({ label: t(label), on: value === view, run: () => show({ view: value }) }))}><Icon name="calendar" size={17} /></Menu>
      <Search />
      <Tool icon="plus" label={t("New event")} onClick={draftSoon} size={17} />
      <span className="todo-button"><Tool icon="todo" label={t("Tasks")} on={todo} onClick={toggleTodo} size={17} />{!todo && left > 0 && <motion.b initial={{ scale: 0 }} animate={{ scale: 1 }}>{left}</motion.b>}</span>
      {!todo && <Controls />}
    </header>
  );
}

interface Found {
  events: CalEvent[];
  tasks: Task[];
}

/** A button that stretches into a search field. */
function Search() {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState("");
  const [found, setFound] = useState<Found | null>(null);
  const [over, setOver] = useState(0);
  const lists = useStore((state) => state.lists);
  const box = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const begin = (): void => { setOpen(true); setTimeout(() => input.current?.focus(), 30); };
    addEventListener("calendar-search", begin);
    return () => removeEventListener("calendar-search", begin);
  }, []);
  useEffect(() => {
    if (!text.trim()) return setFound(null);
    let old = false;
    const timer = setTimeout(() => void call<Found>("search", { query: text, limit: 30 }).then((found) => { if (!old) { setFound(found); setOver(0); } }, fail), 140);
    return () => { old = true; clearTimeout(timer); };
  }, [text]);

  const close = (): void => { setOpen(false); setText(""); };
  const rows = found ? [
    ...found.events.map((event) => ({ key: eventKey(event), title: event.title, color: eventItem(event, lists).color, when: whenOf(event), run: () => reveal(event, true) })),
    ...found.tasks.map((task) => ({ key: task.id, title: task.title, color: "var(--ink-3)", when: t("Task"), run: () => void openLink(`app://calendar/task?id=${task.id}`) })),
  ] : [];
  return (
    <motion.div ref={box} layout className={cx("search", open && "open")} transition={soft} style={{ borderRadius: 10 }}>
      <Tool icon="search" label={t("Search")} size={17} onClick={() => { if (open) close(); else { setOpen(true); setTimeout(() => input.current?.focus(), 30); } }} />
      {open && (
        <input
          ref={input} value={text} placeholder={t("Search")} spellCheck={false} onChange={(event) => setText(event.target.value)} onBlur={() => { if (!text) setOpen(false); }}
          onKeyDown={(event) => {
            if (event.key === "ArrowDown") setOver(Math.min(over + 1, rows.length - 1));
            else if (event.key === "ArrowUp") setOver(Math.max(over - 1, 0));
            else if (event.key === "Enter" && rows[over]) { rows[over].run(); close(); }
            else if (event.key === "Escape") { event.stopPropagation(); close(); }
            else return;
            event.preventDefault();
          }}
        />
      )}
      <AnimatePresence>
        {open && found && (
          <Popover anchor={() => box.current} end onClose={close} className="menu results">
            {!rows.length && <p className="nothing">{t("Nothing found")}</p>}
            {rows.map((row, index) => (
              <motion.button
                key={row.key} type="button" className={cx(over === index && "on")} style={{ "--c": row.color } as never} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.22, delay: Math.min(index, 8) * 0.02, ease }}
                onPointerEnter={() => setOver(index)} onClick={() => { row.run(); close(); }}
              ><b className="dot" /><span>{row.title || t("New event")}</span><time>{row.when}</time></motion.button>
            ))}
          </Popover>
        )}
      </AnimatePresence>
    </motion.div>
  );
}

function whenOf(event: CalEvent): string {
  const item = eventItem(event, []);
  return item.allDay ? shortDay(item.first) : `${shortDay(item.first)} ${formatTime(item.start)}`;
}

function Toasts() {
  const toast = useStore((state) => state.toast);
  return (
    <AnimatePresence mode="popLayout">
      {toast && (
        <motion.div
          key={toast.id} layout className={cx("toast", toast.bad && "bad")} role="status"
          initial={{ opacity: 0, y: 24, scale: 0.94, filter: "blur(4px)" }} animate={{ opacity: 1, y: 0, scale: 1, filter: "blur(0px)" }} exit={{ opacity: 0, y: 12, scale: 0.96, transition: { duration: 0.16 } }} transition={soft}
        >
          <span>{toast.text}</span>
          {toast.undo ? (
            <button type="button" onClick={toast.undo}>
              <svg viewBox="0 0 20 20"><circle cx="10" cy="10" r="7.5" /><motion.circle cx="10" cy="10" r="7.5" initial={{ pathLength: 1 }} animate={{ pathLength: 0 }} transition={{ duration: toast.fuse / 1000, ease: "linear" }} /></svg>
              {t("Undo")}
            </button>
          ) : <Tool icon="close" label={t("Close")} size={13} onClick={() => set({ toast: null })} />}
        </motion.div>
      )}
    </AnimatePresence>
  );
}

function useKeys(): void {
  useEffect(() => {
    const press = (event: KeyboardEvent): void => {
      const target = event.target as HTMLElement;
      const typing = target.closest("input, textarea") !== null;
      const control = event.ctrlKey || event.metaKey;
      const { toast } = get();
      if (control && event.key === "k") openYu(!get().yu.open);
      else if (control && event.key === "f") dispatchEvent(new Event("calendar-search"));
      else if (control && event.key === "n") draftSoon();
      else if (typing) return;
      else if (control && event.key === "z" && toast?.undo) toast.undo();
      else if (control || event.altKey) return;
      else if (event.key === "ArrowLeft" || event.key === "k") step(-1);
      else if (event.key === "ArrowRight" || event.key === "j") step(1);
      else if (event.key === "t") show({ day: today() });
      else if (event.key === "n" || event.key === "c") draftSoon();
      else if (event.key === "q") toggleTodo();
      else if (event.key === "/") openYu(true);
      else {
        const view = VIEWS.find(({ value }) => value[0] === event.key);
        if (!view) return;
        show({ view: view.value });
      }
      event.preventDefault();
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, []);
}

/** Calendar files that are opened with Calendar, picked, or dropped on it. */
function useFiles(): void {
  useEffect(() => {
    const add = (args: { path?: string; ics?: string }): void => {
      call<{ events: CalEvent[] }>("import", { ...args, look: true }).then(({ events }) => set({ file: { ...args, events } }), fail);
    };
    const picked = (event: Event): void => add({ path: (event as CustomEvent<string>).detail });
    const over = (event: DragEvent): void => { if (event.dataTransfer?.types.includes("Files")) event.preventDefault(); };
    const drop = (event: DragEvent): void => {
      const file = event.dataTransfer?.files[0];
      if (!file) return;
      event.preventDefault();
      void file.text().then((ics) => add({ ics }), fail);
    };
    addEventListener("calendar-file", picked);
    addEventListener("dragover", over);
    addEventListener("drop", drop);
    return () => {
      removeEventListener("calendar-file", picked);
      removeEventListener("dragover", over);
      removeEventListener("drop", drop);
    };
  }, []);
}

/** What is in a calendar file, and where it should go. */
export function FileSheet() {
  const file = useStore((state) => state.file);
  const all = useStore((state) => state.lists);
  const lists = useMemo(() => all.filter((list) => list.provider === "local"), [all]);
  const [to, setTo] = useState("");
  const [busy, setBusy] = useState(false);
  const chosen = lists.find((list) => list.id === to) ?? lists.find((list) => list.id === get().settings.calendar) ?? lists[0];
  const items = useMemo(() => file?.events.map((event) => eventItem(event, all)) ?? [], [file, all]);
  const add = async (): Promise<void> => {
    if (!file) return;
    setBusy(true);
    const { path, ics } = file;
    const done = await perform<{ events: CalEvent[] }>("import", { path, ics, calendar: chosen.id });
    setBusy(false);
    set({ file: null });
    if (!done) return;
    say(done.events.length === 1 ? t("Added 1 event") : t("Added {count} events", { count: done.events.length }), { fuse: 3500 });
    if (done.events[0]) show({ day: dayOf(eventItem(done.events[0], []).start) });
  };
  return (
    <AnimatePresence>
      {file && (
        <motion.div
          className="veil" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}
          onPointerDown={(event) => { if (event.target === event.currentTarget) set({ file: null }); }}
          onKeyDown={(event) => { event.stopPropagation(); if (event.key === "Escape") set({ file: null }); }}
        >
          <motion.div className="file-sheet" initial={{ opacity: 0, y: 24, scale: 0.96 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 12, scale: 0.98 }} transition={soft}>
            <h2>{items.length === 1 ? items[0].title || t("New event") : t("{count} events", { count: items.length })}</h2>
            {items.length === 1 && <p>{[whenOf(file.events[0]), file.events[0].location].filter(Boolean).join(" · ")}</p>}
            {items.length > 1 && <div className="file-rows"><DayList items={items} dated onOpen={() => {}} /></div>}
            {lists.length > 1 && <Choices onDone={() => {}} items={lists.map((list) => ({ label: list.name, color: list.color, on: list === chosen, run: () => setTo(list.id) }))} />}
            <footer>
              <button type="button" className="chip" autoFocus={!items.length} onClick={() => set({ file: null })}>{t("Cancel")}</button>
              <button type="button" className="primary" autoFocus disabled={busy || !items.length} onClick={() => void add()}>{busy ? <Shimmer text={t("One moment…")} /> : t("Add")}</button>
            </footer>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
