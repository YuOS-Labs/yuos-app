/** The tasks beside the calendar. Each can be carried onto a time. */

import { AnimatePresence, LayoutGroup, motion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { type Task, t } from "./api.ts";
import { formatTime, isoDay, parseDay, shortDay, today, dayOf, at, minutesOf } from "./dates.ts";
import { lift } from "./drag.tsx";
import { AddToSpace, DateField, Growing, Reminders, Spaces, TimeField, duration } from "./event-card.tsx";
import { Icon } from "./icons.tsx";
import { type Item, taskItem } from "./items.ts";
import { Check, Controls, Count, Menu, Tool, cx, ease, grip, soft } from "./parts.tsx";
import { addTask, completeTask, deleteTask, get, isToday, otherReminders, saveTask, toggleTodo, useStore } from "./store.ts";

type Group = "today" | "soon" | "someday" | "done";

/** What a task looks like while it is carried, also when it has no time yet. */
function carried(task: Task, color: string): Item {
  const now = new Date();
  return { key: `task ${task.id}`, title: task.title, color, whole: true, allDay: true, start: now, end: now, first: today(), last: today(), task };
}

const order = { high: 0, normal: 1, low: 2 };

export function Todo() {
  const tasks = useStore((state) => state.tasks);
  const hides = useStore((state) => state.hides);
  const lists = useStore((state) => state.lists);
  const spaces = useStore((state) => state.spaces);
  const space = useStore((state) => state.space);
  const [open, setOpen] = useState<string | null>(null);
  const [done, setDone] = useState(false);

  useEffect(() => {
    const show = (event: Event): void => {
      const { detail } = event as CustomEvent<string>;
      if (detail === "new") return document.querySelector<HTMLElement>(".todo-new textarea")?.focus();
      const task = get().tasks.find((task) => task.id === detail);
      // One that is part of another is shown there.
      const id = task?.parent || detail;
      setOpen(id);
      if (get().tasks.find((task) => task.id === id)?.completed) setDone(true);
      setTimeout(() => document.querySelector(`[data-task="${CSS.escape(id)}"]`)?.scrollIntoView({ block: "center", behavior: "smooth" }), 60);
    };
    addEventListener("calendar-task", show);
    return () => removeEventListener("calendar-task", show);
  }, []);

  const groups = useMemo(() => {
    const inside = space ? spaces.find((one) => one.id === space)?.tasks : undefined;
    const shown = tasks.filter((task) => !task.deleted && !task.parent && !hides?.(task) && (!inside || inside.includes(task.id)));
    const sorted = [...shown].sort((a, b) => order[a.priority] - order[b.priority] || (a.due ?? "9").localeCompare(b.due ?? "9") || a.created.localeCompare(b.created));
    const all: Record<Group, Task[]> = { today: [], soon: [], someday: [], done: [] };
    for (const task of sorted) all[task.completed ? "done" : isToday(task) ? "today" : task.due ? "soon" : "someday"].push(task);
    all.done.sort((a, b) => (b.completed_at ?? "").localeCompare(a.completed_at ?? ""));
    return all;
  }, [tasks, hides, space, spaces]);

  const finished = groups.done.filter((task) => task.completed_at && dayOf(new Date(task.completed_at)) === today()).length;
  const share = finished + groups.today.length ? finished / (finished + groups.today.length) : 0;
  const names: Record<Group, string> = { today: t("Today"), soon: t("Upcoming"), someday: t("Someday"), done: t("Done") };

  return (
    <aside className="todo">
      <header {...grip}>
        <svg className="ring" viewBox="0 0 24 24">
          <circle cx="12" cy="12" r="9" />
          <motion.circle cx="12" cy="12" r="9" initial={false} animate={{ pathLength: share }} transition={{ duration: 0.7, ease }} />
        </svg>
        <h2>{t("Tasks")}</h2>
        <Tool icon="todo" label={t("Hide tasks")} size={16} on onClick={toggleTodo} />
        <Controls />
      </header>
      <NewTask />
      <div className="todo-scroll">
        <LayoutGroup>
          {(["today", "soon", "someday", "done"] as Group[]).filter((name) => groups[name].length).map((name) => (
            <motion.section key={name} layout="position" transition={soft}>
              <button type="button" className="group" disabled={name !== "done"} onClick={() => setDone(!done)}>
                {names[name]}<small><Count value={groups[name].length} /></small>
                {name === "done" && <motion.span animate={{ rotate: done ? 0 : -90 }}><Icon name="down" size={12} /></motion.span>}
              </button>
              <AnimatePresence initial={false}>
                {(name !== "done" || done) && groups[name].slice(0, name === "done" ? 40 : undefined).map((task) => (
                  <motion.div
                    key={task.id} layout="position" className="todo-slot"
                    initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} exit={{ opacity: 0, height: 0 }} transition={{ duration: 0.26, ease }}
                  >
                    <Row task={task} all={tasks} open={open === task.id} onOpen={(on) => setOpen(on ? task.id : null)} color={lists.find((list) => list.id === task.list)?.color ?? "#8b8d98"} />
                  </motion.div>
                ))}
              </AnimatePresence>
            </motion.section>
          ))}
        </LayoutGroup>
        {!groups.today.length && !groups.soon.length && !groups.someday.length && (
          <motion.p className="empty" initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }}><Icon name="sun" size={22} />{t("Nothing left to do")}</motion.p>
        )}
      </div>
    </aside>
  );
}

/** A line to type a task in. */
function NewTask() {
  const [title, setTitle] = useState("");
  const [now, setNow] = useState(true);
  const add = (): void => {
    if (!title.trim()) return;
    void addTask({ title, today: now });
    setTitle("");
  };
  return (
    <div className={cx("todo-new", title && "on")}>
      <Icon name="plus" size={15} />
      <Growing value={title} onChange={setTitle} placeholder={t("New task")} onEnter={add} />
      {title && <button type="button" className={cx("chip", now && "on")} aria-pressed={now} onClick={() => setNow(!now)}><Icon name="sun" size={12} />{t("Today")}</button>}
    </div>
  );
}

function dueText(task: Task): string {
  if (!task.due) return "";
  const whole = task.due.length === 10;
  const day = whole ? parseDay(task.due) : dayOf(new Date(task.due));
  const name = day === today() ? "" : day === today() + 1 ? t("Tomorrow") : shortDay(day);
  return [name, whole ? "" : formatTime(new Date(task.due))].filter(Boolean).join(" ");
}

function Row({ task, all, open, onOpen, color }: { task: Task; all: Task[]; open: boolean; onOpen: (open: boolean) => void; color: string }) {
  const subs = all.filter((sub) => sub.parent === task.id && !sub.deleted);
  const lists = useStore((state) => state.lists);
  const late = Boolean(task.due) && !task.completed && (task.due!.length === 10 ? parseDay(task.due!) < today() : new Date(task.due!) < new Date());
  const under = [
    dueText(task), task.minutes ? duration(task.minutes) : "",
    subs.length ? `${subs.filter((sub) => sub.completed).length}/${subs.length}` : "", task.notes.split("\n")[0],
  ].filter(Boolean);
  return (
    <div
      data-task={task.id} className={cx("todo-row", task.completed && "done", open && "open")} style={{ "--c": color } as never}
      onPointerDown={(event) => {
        if (open || (event.target as Element).closest("button, input, textarea")) return;
        lift(event, taskItem(task, lists) ?? carried(task, color), {}, () => onOpen(true));
      }}
    >
      <div className="todo-line">
        <Check on={task.completed} color={color} onChange={(on) => void completeTask(task, on)} />
        {open ? <Title task={task} onDone={() => onOpen(false)} /> : <span className="name">{task.title}</span>}
        {task.priority === "high" && <Icon name="flag" size={12} />}
        {open && <Tool icon="up" label={t("Close")} size={13} onClick={() => onOpen(false)} />}
      </div>
      {!open && !task.completed && under.length > 0 && <small className={cx("under", late && "late")}>{under.join(" · ")}</small>}
      <AnimatePresence initial={false}>
        {open && (
          <motion.div className="todo-more" initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={{ duration: 0.26, ease }}>
            <Details task={task} subs={subs} onClose={() => onOpen(false)} />
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

function Title({ task, onDone }: { task: Task; onDone: () => void }) {
  const [title, setTitle] = useState(task.title);
  const save = (): void => { if (title.trim() && title !== task.title) void saveTask(task, { title: title.trim() }); };
  return <span className="name" onBlur={save}><Growing value={title} onChange={setTitle} placeholder={t("Title")} onEnter={() => { save(); onDone(); }} /></span>;
}

function Details({ task, subs, onClose }: { task: Task; subs: Task[]; onClose: () => void }) {
  const [notes, setNotes] = useState(task.notes);
  const [sub, setSub] = useState("");
  const saveNotes = (): void => { if (notes !== task.notes) void saveTask(task, { notes }); };
  const latest = useRef(saveNotes);
  latest.current = saveNotes;
  useEffect(() => () => latest.current(), []);
  const whole = !task.due || task.due.length === 10;
  const day = task.due ? (whole ? parseDay(task.due) : dayOf(new Date(task.due))) : today();
  const put = (due: string | null): void => void saveTask(task, { due, ...(due ? {} : { reminders: [] }) });
  const timed = (day: number, minutes: number): string => at(day, minutes).toISOString().replace(".000", "");
  return (
    <>
      <div onBlur={saveNotes}><Growing value={notes} onChange={setNotes} placeholder={t("Notes")} lines /></div>
      <div className="chips">
        <button type="button" className={cx("chip", task.today && "on")} aria-pressed={task.today} onClick={() => void saveTask(task, { today: !task.today })}><Icon name="sun" size={12} />{t("Today")}</button>
        <DateField day={day} onPick={(day) => put(whole ? isoDay(day) : timed(day, minutesOf(new Date(task.due!))))}>
          <Icon name="calendar" size={12} />{task.due ? shortDay(day) : t("Date")}
        </DateField>
        {task.due && !whole && <TimeField minutes={minutesOf(new Date(task.due))} onPick={(minutes) => put(timed(day, minutes))} />}
        {task.due && whole && <button type="button" className="chip" onClick={() => void saveTask(task, { due: timed(day, 540), reminders: otherReminders(task.reminders, false) })}><Icon name="clock" size={12} />{t("Time")}</button>}
        {task.due && <button type="button" className="chip off" aria-label={t("No date")} title={t("No date")} onClick={() => put(null)}><Icon name="close" size={11} /></button>}
        <Menu label={t("How long")} className="chip" items={() => [15, 30, 45, 60, 90, 120, 180].map((minutes) => ({ label: duration(minutes), on: task.minutes === minutes, run: () => void saveTask(task, { minutes }) }))}>
          <Icon name="clock" size={12} />{task.minutes ? duration(task.minutes) : t("How long")}
        </Menu>
        <Menu label={t("Priority")} className={cx("chip", task.priority === "high" && "on")} items={() => (["high", "normal", "low"] as const).map((priority) => ({
          label: { high: t("Important"), normal: t("Normal"), low: t("Not urgent") }[priority], on: task.priority === priority, run: () => void saveTask(task, { priority }),
        }))}><Icon name="flag" size={12} /></Menu>
        <Tags task={task} />
      </div>
      {task.due && <Reminders event={{ start: task.due, reminders: task.reminders }} onChange={({ reminders }) => void saveTask(task, { reminders })} />}
      <div className="subs">
        {subs.map((sub) => (
          <div key={sub.id} className={cx(sub.completed && "done")}>
            <Check on={sub.completed} onChange={(on) => void completeTask(sub, on)} square /><span>{sub.title}</span>
            <Tool icon="close" label={t("Delete")} size={11} onClick={() => deleteTask(sub)} />
          </div>
        ))}
        <div className="add"><Icon name="plus" size={13} /><input value={sub} placeholder={t("Subtask")} spellCheck={false} onChange={(event) => setSub(event.target.value)} onKeyDown={(event) => {
          if (event.key !== "Enter" || !sub.trim() || event.nativeEvent.isComposing) return;
          void addTask({ title: sub, parent: task.id, list: task.list });
          setSub("");
        }} /></div>
      </div>
      <Spaces id={task.id} task />
      <footer>
        <ListChoice task={task} />
        <AddToSpace id={task.id} task className="tool" />
        <span className="gap" />
        <Tool icon="trash" label={t("Delete")} size={15} onClick={() => { onClose(); deleteTask(task); }} />
      </footer>
    </>
  );
}

function Tags({ task }: { task: Task }) {
  const [text, setText] = useState("");
  const add = (): void => {
    const tag = text.trim().replace(/^#/, "");
    setText("");
    if (tag && !task.tags.includes(tag)) void saveTask(task, { tags: [...task.tags, tag] });
  };
  return (
    <>
      {task.tags.map((tag) => <button key={tag} type="button" className="chip off" title={t("Remove")} onClick={() => void saveTask(task, { tags: task.tags.filter((other) => other !== tag) })}>#{tag}<Icon name="close" size={11} /></button>)}
      <input className="tag" value={text} placeholder={t("Tag")} spellCheck={false} onChange={(event) => setText(event.target.value)} onBlur={add} onKeyDown={(event) => { if (event.key === "Enter" || event.key === ",") { event.preventDefault(); add(); } }} />
    </>
  );
}

function ListChoice({ task }: { task: Task }) {
  const lists = useStore((state) => state.lists).filter((list) => list.writable);
  const own = lists.find((list) => list.id === task.list);
  if (lists.length < 2) return null;
  return (
    <Menu label={t("Calendar")} className="chip" items={() => lists.map((list) => ({ label: list.name, color: list.color, on: list === own, run: () => void saveTask(task, { list: list.id }) }))}>
      <b className="dot" style={{ background: own?.color }} />{own?.name}
    </Menu>
  );
}
