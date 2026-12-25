/** What the window shows, and everything that changes it. */

import { useMemo, useSyncExternalStore } from "react";
import {
  type Account, type Answer, type CalEvent, type Change, type List, type Overview, type Settings, type Space, type Task,
  call, frame, message, t,
} from "./api.ts";
import { type Day, addMonths, isoDay, monthOf, monthStart, setClock, today, weekStart, yearOf } from "./dates.ts";
import { type Item, eventItem, eventKey, taskItem } from "./items.ts";

export type View = "day" | "week" | "month" | "year" | "agenda";
export type Scope = "this" | "following" | "all";

/** The card that is open: an event or a task, as it is and as it is being changed. */
export interface Card {
  event: CalEvent;
  /** Undefined while it is only an idea. */
  before?: CalEvent;
  /** The key of the block it belongs to, which it opens next to. */
  key: string;
  /** It was moved, and only has to be asked how much of its series that is about. */
  asks?: boolean;
}

interface Toast {
  id: number;
  text: string;
  bad?: boolean;
  /** How long it can be undone, in milliseconds. */
  fuse: number;
  undo?: () => void;
}

interface Said {
  who: "owner" | "yu";
  text: string;
}

export interface Yu {
  open: boolean;
  /** The event a question is about. */
  about: CalEvent | null;
  thinking: boolean;
  said: Said[];
  changes: Change[];
  denied: boolean;
}

interface State {
  ready: boolean;
  version: number;
  lists: List[];
  accounts: Account[];
  settings: Settings;
  signIn: Overview["sign_in"];
  events: CalEvent[];
  tasks: Task[];
  spaces: Space[];
  view: View;
  day: Day;
  side: boolean;
  todo: boolean;
  /** Only what is in this Workspace stands out. */
  space: string;
  card: Card | null;
  toast: Toast | null;
  /** What is being deleted, while that can still be undone. */
  hides: ((thing: CalEvent | Task | List) => boolean) | null;
  yu: Yu;
  /** Goes up when there is something to celebrate. */
  party: number;
  /** A calendar file that is waiting to be added. */
  file: { path?: string; ics?: string; events: CalEvent[] } | null;
}

const kept = (frame()?.layout ?? {}) as Partial<Pick<State, "view" | "side" | "todo">>;
const narrow = matchMedia("(max-width: 720px)");

let state: State = {
  ready: false,
  version: -1,
  lists: [],
  accounts: [],
  settings: { calendar: "", reminders: [10], week_start: 6, clock_24: false, timezone: "" },
  signIn: null,
  events: [],
  tasks: [],
  spaces: [],
  view: narrow.matches ? "day" : kept.view ?? "week",
  day: today(),
  side: !narrow.matches && (kept.side ?? true),
  todo: !narrow.matches && (kept.todo ?? false),
  space: "",
  card: null,
  toast: null,
  hides: null,
  yu: { open: false, about: null, thinking: false, said: [], changes: [], denied: false },
  party: 0,
  file: null,
};

const listeners = new Set<() => void>();

export const get = (): State => state;

export function set(change: Partial<State>): void {
  state = { ...state, ...change };
  for (const listener of listeners) listener();
}

const subscribe = (listener: () => void): (() => void) => {
  listeners.add(listener);
  return () => listeners.delete(listener);
};

/** Reads one thing from the state; `pick` must not make anything new. */
export const useStore = <T>(pick: (state: State) => T): T => useSyncExternalStore(subscribe, () => pick(state));

/** Sunday is 0, as in JavaScript; the system counts from Monday. */
export const firstWeekday = (): number => (state.settings.week_start + 1) % 7;

// ---- What is shown

/** The days that are read around the one in focus. */
let read: [Day, Day] = [0, 0];

function around(view: View, day: Day): [Day, Day] {
  if (view === "year") {
    const january = yearOf(day) * 12;
    return [monthStart(january) - 7, monthStart(january + 12) + 7];
  }
  return [monthStart(monthOf(day)) - 45, monthStart(monthOf(day) + 1) + 75];
}

export function show(change: { view?: View; day?: Day }): void {
  set(change);
  if (change.view) keep();
  const { view, day } = state;
  const [from, to] = view === "year" ? around(view, day) : [weekStart(monthStart(monthOf(day)), 0) - 7, day + 60];
  if (from < read[0] || to > read[1]) readEvents().catch(fail);
}

function keep(): void {
  const { view, side, todo } = state;
  if (!narrow.matches) void frame()?.call("keep", { view, side, todo });
}

export const toggleSide = (): void => { set({ side: !state.side }); keep(); };
export const toggleTodo = (): void => { set({ todo: !state.todo }); keep(); };

export function step(by: number): void {
  const { view, day } = state;
  const to = { day: day + by, week: day + by * 7, month: addMonths(day, by), year: addMonths(day, by * 12), agenda: day + by * 7 };
  show({ day: to[view] });
}

// ---- Reading

let reading = 0;

async function readEvents(): Promise<void> {
  const turn = ++reading;
  const wanted = around(state.view, state.day);
  const { events } = await call<{ events: CalEvent[] }>("list", { from: isoDay(wanted[0]), to: isoDay(wanted[1]) });
  if (turn !== reading) return;
  read = wanted;
  set({ events });
}

async function readTasks(): Promise<void> {
  const { tasks } = await call<{ tasks: Task[] }>("tasks", { view: "all" });
  set({ tasks });
}

export async function readSpaces(): Promise<void> {
  const { workspaces } = await call<{ workspaces: Space[] }>("workspaces").catch(() => ({ workspaces: [] }));
  set({ spaces: workspaces });
}

/** Brings in what changed, here or anywhere else. */
export async function refresh(force = false): Promise<void> {
  const now = await call<Overview>("lists", force || !state.ready ? {} : { version: state.version });
  if (now.unchanged) return;
  setClock(now.settings.clock_24);
  set({ lists: now.lists, accounts: now.accounts, settings: now.settings, signIn: now.sign_in });
  await Promise.all([readEvents(), readTasks()]);
  set({ ready: true, version: now.version });
}

export function start(): void {
  let date = today();
  const look = (): void => {
    if (document.visibilityState !== "visible") return;
    void refresh().catch(() => {});
    if (date === today()) return;
    // Another day has begun: everything is drawn again, and what showed the last one moves on.
    set({ events: [...state.events] });
    if (state.day === date) show({ day: today() });
    date = today();
  };
  refresh().then(readSpaces).catch(fail);
  // The Agent Web interface answers a page about a thousand times.
  setInterval(look, frame() ? 4000 : 30000);
  addEventListener("focus", () => { look(); void readSpaces(); });
  // The window finishes a deletion itself when it closes; elsewhere there is no telling whether the page comes back.
  if (!frame()) addEventListener("blur", () => { if (pending) { settle(); set({ toast: null }); } });
}

// ---- Saying what happened

let toasts = 0;

export function say(text: string, more: Partial<Toast> = {}): void {
  const toast = { id: ++toasts, text, fuse: 5000, ...more };
  set({ toast });
  setTimeout(() => { if (state.toast?.id === toast.id) set({ toast: null }); }, toast.fuse);
}

export const fail = (error: unknown): void => say(message(error), { bad: true, fuse: 7000 });

/** Calls a tool, then shows what came of it. */
export async function perform<T = any>(name: string, args: Record<string, unknown>): Promise<T | undefined> {
  try {
    const result = await call<T>(name, args);
    await refresh();
    return result;
  } catch (error) {
    fail(error);
    await refresh(true).catch(() => {});
    return undefined;
  }
}

/** What will be deleted once it can't be undone any more. */
let pending: { name: string; args: Record<string, unknown>; timer: ReturnType<typeof setTimeout> } | null = null;

function settle(): void {
  if (!pending) return;
  clearTimeout(pending.timer);
  const { name, args } = pending;
  pending = null;
  void frame()?.call("later");
  void perform(name, args).then(() => { if (!pending) set({ hides: null }); });
}

function later(title: string, hides: NonNullable<State["hides"]>, name: string, args: Record<string, unknown>): void {
  // What was deleted just before is still on its way.
  const before = pending && state.hides;
  settle();
  pending = { name, args, timer: setTimeout(settle, 5000) };
  void frame()?.call("later", { name: `calendar.${name}`, arguments: args });
  set({ hides: (thing) => hides(thing) || Boolean(before?.(thing)) });
  say(t("Deleted “{title}”", { title }), {
    undo: () => {
      if (pending) clearTimeout(pending.timer);
      pending = null;
      void frame()?.call("later");
      set({ hides: null, toast: null });
    },
  });
}

// ---- Events

/** What a change to an event is called when it is sent. */
function argsOf(event: CalEvent): Record<string, unknown> {
  return {
    title: event.title,
    start: event.start,
    end: event.end,
    calendar: event.calendar,
    description: event.description ?? "",
    location: event.location ?? "",
    url: event.url ?? "",
    color: event.color ?? "",
    repeat: event.repeat ?? "",
    reminders: (event.reminders ?? []).join(","),
    guests: (event.guests ?? []).map((guest) => (guest.name ? `${guest.name} <${guest.email}>` : guest.email)).join(","),
  };
}

export function changes(before: CalEvent, after: CalEvent): Record<string, unknown> {
  const old = argsOf(before);
  return Object.fromEntries(Object.entries(argsOf(after)).filter(([name, value]) => old[name] !== value));
}

export const repeats = (event: CalEvent): boolean => Boolean(event.occurrence || event.series || event.repeat);

/** Reminders of something that has a time now, or none any more: those of a whole day count from midnight. */
export const otherReminders = (old: number[] | undefined, whole: boolean): number[] => (!old?.length ? [] : whole ? [900] : state.settings.reminders);

export async function addEvent(event: CalEvent, emailGuests = false): Promise<void> {
  set({ card: null, events: [...state.events, event] });
  const args = Object.fromEntries(Object.entries(argsOf(event)).filter(([name, value]) => value !== "" || name === "reminders"));
  const made = await perform<{ event: CalEvent }>("create", { ...args, email_guests: emailGuests });
  if (made && state.space) await setSpace(made.event.id, false, state.space, true);
}

/** Changes an event; how it was before can be brought back. */
export async function saveEvent(
  before: CalEvent, after: CalEvent, scope: Scope = "this", emailGuests = false, undoable = true,
): Promise<void> {
  const changed = changes(before, after);
  if (state.card?.key === eventKey(before)) set({ card: null });
  if (!Object.keys(changed).length) return;
  set({ events: state.events.map((event) => (eventKey(event) === eventKey(before) ? after : event)) });
  const { id, occurrence } = before;
  const done = await perform<{ event: CalEvent }>("update", { ...changed, id, occurrence, scope, email_guests: emailGuests });
  if (!done || !undoable) return;
  const text = "start" in changed || "end" in changed ? t("Moved “{title}”", { title: after.title || t("New event") }) : t("Saved");
  // Changing the rest of a series makes a new one of it, which can't be put back together.
  const back = scope === "following" && repeats(before) ? undefined : (): void => {
    set({ toast: null });
    void saveEvent({ ...after, ...(scope === "all" && { occurrence: done.event.occurrence }) }, before, repeats(before) ? scope : "all", false, false);
  };
  say(text, { undo: back });
}

export function deleteEvent(event: CalEvent, scope: Scope = "this"): void {
  const { id, occurrence } = event;
  set({ card: null });
  later(event.title || t("New event"), (thing) => thing.id === id && (
    !occurrence || scope === "all" || ("occurrence" in thing
      && (scope === "following" ? thing.occurrence! >= occurrence : thing.occurrence === occurrence))), "delete", { id, occurrence, scope });
}

/** Answers an invitation: the first time for a whole series, after that for one of it. */
export async function respond(event: CalEvent, response: string): Promise<void> {
  const scope = event.response === "unanswered" ? "all" : "this";
  if (await perform("respond", { id: event.id, occurrence: event.occurrence, scope, response })) say(t("Answered"));
}

// ---- Tasks

const putTask = (task: Task): void => set({ tasks: state.tasks.map((other) => (other.id === task.id ? task : other)) });

export async function saveTask(task: Task, change: Partial<Task>): Promise<void> {
  putTask({ ...task, ...change });
  const { tags, reminders, due, ...rest } = change;
  await perform("task_update", {
    ...rest,
    ...(tags && { tags: tags.join(",") }),
    ...(reminders && { reminders: reminders.join(",") }),
    ...(due !== undefined && { due: due ?? "" }),
    id: task.id,
  });
}

/** Whether a task is for today: planned for it, or due by now. */
export const isToday = (task: Task): boolean => task.today || (task.due !== null && new Date(task.due.length === 10 ? `${task.due}T00:00` : task.due) < tomorrow());

function tomorrow(): Date {
  const day = new Date();
  day.setHours(24, 0, 0, 0);
  return day;
}

export async function completeTask(task: Task, completed: boolean): Promise<void> {
  putTask({ ...task, completed, completed_at: completed ? new Date().toISOString() : null });
  const left = state.tasks.filter((other) => !other.completed && !other.deleted && isToday(other));
  if (completed && isToday(task) && !left.length) set({ party: state.party + 1 });
  await perform("task_complete", { id: task.id, completed });
}

export function deleteTask(task: Task): void {
  later(task.title, (thing) => thing.id === task.id || ("parent" in thing && thing.parent === task.id), "task_delete", { id: task.id });
}

export async function addTask(args: Record<string, unknown>): Promise<void> {
  const made = await perform<{ task: Task }>("task_create", args);
  if (made && state.space) await setSpace(made.task.id, true, state.space, true);
}

// ---- Calendars and Workspaces

export async function saveList(id: string, change: Partial<Pick<List, "name" | "color" | "visible">>): Promise<void> {
  set({ lists: state.lists.map((list) => (list.id === id ? { ...list, ...change } : list)) });
  await perform("list_save", { id: id || undefined, ...change });
}

export function deleteList({ id, name }: List): void {
  later(name, (thing) => thing.id === id || ("calendar" in thing && thing.calendar === id) || ("list" in thing && thing.list === id), "list_delete", { id });
}

export async function setSpace(id: string, task: boolean, workspace: string, linked: boolean): Promise<void> {
  const kind = task ? "tasks" : "events";
  set({
    spaces: state.spaces.map((space) => (space.id !== workspace ? space : {
      ...space, [kind]: linked ? [...space[kind], id] : space[kind].filter((other) => other !== id),
    })),
  });
  try {
    await call("workspace_set", { id, task, workspace, linked });
  } catch (error) {
    fail(error);
    await readSpaces();
  }
}

// ---- Yu

const yu = (change: Partial<Yu>): void => set({ yu: { ...state.yu, ...change } });

export const openYu = (open: boolean, about: CalEvent | null = null): void => yu({ open, about });
export const forgetYu = (): void => yu({ said: [], changes: [], denied: false, thinking: false, about: null });

let asking = 0;

export async function ask(prompt: string): Promise<void> {
  const turn = ++asking;
  const history = state.yu.said.slice(-10);
  yu({ open: true, thinking: true, denied: false, changes: [], said: [...state.yu.said, { who: "owner", text: prompt }] });
  try {
    let answer = await call<Answer>("ask", { prompt, history, view: looking() });
    while (answer.status === "thinking") {
      await new Promise((done) => setTimeout(done, 700));
      if (turn !== asking) return;
      answer = await call<Answer>("ask", { id: answer.id });
    }
    if (turn !== asking) return;
    const changes = answer.changes ?? [];
    const text = answer.error ?? answer.text ?? "";
    yu({
      thinking: false,
      denied: answer.status === "denied",
      changes,
      said: text ? [...state.yu.said, { who: "yu", text }] : state.yu.said,
    });
    const first = changes.find((change) => change.event)?.event;
    if (first) reveal(first);
  } catch (error) {
    if (turn === asking) yu({ thinking: false, said: [...state.yu.said, { who: "yu", text: message(error) }] });
  }
}

export function stopYu(): void {
  asking += 1;
  yu({ thinking: false });
}

/** What the owner is looking at, for Yu. */
function looking(): string {
  const { view, day, yu: { about } } = state;
  const shown = { day: "the day", week: "the week around", month: "the month around", year: "the year around", agenda: "the agenda from" };
  const event = about
    ? `, and asks about the event “${about.title}” (id ${about.id}${about.occurrence ? `, occurrence ${about.occurrence}` : ""}) of ${about.start}` : "";
  return `${shown[view]} ${isoDay(day)}${event}`;
}

export async function accept(accepted: Change[]): Promise<void> {
  yu({ changes: state.yu.changes.filter((change) => !accepted.includes(change)) });
  for (const [index, change] of accepted.entries()) {
    if (await perform(change.tool, change.args)) continue;
    // What wasn't done can be tried again.
    return yu({ changes: [...accepted.slice(index), ...state.yu.changes] });
  }
  if (!state.yu.changes.length) openYu(false);
  say(accepted.length === 1 ? t("Done") : t("{count} changes made", { count: accepted.length }), { fuse: 3000 });
}

export const discard = (change?: Change): void => yu({ changes: change ? state.yu.changes.filter((other) => other !== change) : [] });

// ---- Finding the way

/** Goes to an event and opens it. */
export function reveal(event: CalEvent, open = false): void {
  const item = eventItem(event, state.lists);
  show({ day: item.first, view: state.view === "year" ? "week" : state.view });
  if (open) setTimeout(() => openEvent(event), 350);
}

export function openEvent(event: CalEvent): void {
  if (state.card?.key !== eventKey(event)) set({ card: { event, before: event, key: eventKey(event) } });
}

/** Starts a new event; it is there once its card is done with. */
export function draftEvent(start: Date | string, end: Date | string, more: Partial<CalEvent> = {}): void {
  const say = (time: Date | string): string => (typeof time === "string" ? time : time.toISOString().replace(".000", ""));
  const event: CalEvent = {
    id: "new", title: "", calendar: state.settings.calendar, start: say(start), end: say(end),
    reminders: typeof start === "string" ? [] : state.settings.reminders, ...more,
  };
  set({ card: { event, key: eventKey(event) } });
}

/** An hour from the next half hour, today, or in the morning of another day. */
export function draftSoon(): void {
  const { day, view } = state;
  const here = view === "week" ? weekStart(day, firstWeekday()) <= today() && today() < weekStart(day, firstWeekday()) + 7 : day === today();
  const start = new Date();
  start.setMinutes(start.getMinutes() < 30 ? 30 : 60, 0, 0);
  if (!here || start.getDate() !== new Date().getDate()) {
    const other = new Date(`${isoDay(here ? today() + 1 : day)}T09:00`);
    start.setTime(other.getTime());
  }
  if (view === "year" || view === "agenda") show({ view: "week", day });
  draftEvent(start, new Date(start.getTime() + 36e5));
}

export async function openLink(link: string): Promise<void> {
  const [, kind, query] = /^(?:yuos-)?app:\/\/calendar\/([\w-]+)\??(.*)$/.exec(link) ?? [];
  const id = new URLSearchParams(query).get("id") ?? "";
  if (kind === "local-event") {
    const found = await call<{ event: CalEvent }>("local_event", { id }).catch(fail);
    if (found) reveal(found.event, true);
  } else if (kind === "task" || kind === "tasks" || kind === "new-task") {
    set({ todo: true });
    setTimeout(() => dispatchEvent(new CustomEvent("calendar-task", { detail: kind === "task" ? id : "new" })), 50);
  } else if (kind === "new-event") {
    show({ day: today() });
    draftSoon();
  } else if (kind === "agenda") {
    show({ view: "agenda", day: today() });
  } else if (/^(webcal|https?):/.test(link)) {
    dispatchEvent(new CustomEvent("calendar-follow", { detail: link }));
  } else if (link) {
    dispatchEvent(new CustomEvent("calendar-file", { detail: link.startsWith("file://") ? decodeURIComponent(link.slice(7)) : link }));
  }
}

/** Everything there is to show, with what is being changed as it would become. */
export function useItems(): Item[] {
  const events = useStore((state) => state.events);
  const tasks = useStore((state) => state.tasks);
  const lists = useStore((state) => state.lists);
  const card = useStore((state) => state.card);
  const hides = useStore((state) => state.hides);
  const changes = useStore((state) => state.yu.changes);
  return useMemo(() => {
    const shown = new Set(lists.filter((list) => list.visible).map((list) => list.id));
    const gone = new Set(changes.filter((change) => change.before && change.tool !== "task_update").map((change) => eventKey(change.before!)));
    const items = events
      .filter((event) => shown.has(event.calendar) && !hides?.(event) && eventKey(event) !== card?.key && !gone.has(eventKey(event)))
      .map((event) => eventItem(event, lists));
    if (card) items.push({ ...eventItem(card.event, lists), key: card.key, ghost: !card.before });
    for (const change of changes) {
      if (change.event) items.push({ ...eventItem(change.event, lists), key: `yu ${change.event.id} ${change.event.start}`, ghost: true });
    }
    for (const task of tasks) {
      const item = hides?.(task) ? null : taskItem(task, lists);
      if (item && shown.has(task.list)) items.push(item);
    }
    return items;
  }, [events, tasks, lists, card, hides, changes]);
}

/** Whether something is outside the Workspace that is singled out. */
export function useFaded(): (item: Item) => boolean {
  const space = useStore((state) => state.space);
  const spaces = useStore((state) => state.spaces);
  return useMemo(() => {
    const chosen = spaces.find((other) => other.id === space);
    return (item) => Boolean(chosen) && !(item.event ? chosen!.events.includes(item.event.id) : chosen!.tasks.includes(item.task!.id));
  }, [space, spaces]);
}
