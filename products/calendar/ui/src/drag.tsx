/** Picking something up and putting it down on another time. */

import { AnimatePresence, motion, useMotionValue, useSpring, useTransform, useVelocity } from "motion/react";
import { useEffect, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import type { CalEvent } from "./api.ts";
import { type Day, at, dayOf, isoDay, minutesOf } from "./dates.ts";
import type { Item } from "./items.ts";
import { isSpent } from "./parts.tsx";
import { changes, get, otherReminders, repeats, saveEvent, saveTask, set } from "./store.ts";

/** Where something may be put. Minutes past midnight, nothing for the whole day, or left out to keep its time. */
export interface Spot {
  day: Day;
  minutes?: number | null;
}

export interface Hold {
  item: Item;
  /** Where it would go, or nothing when it would stay. */
  spot: Spot | null;
}

let hold: Hold | null = null;
let pointer = { x: 0, y: 0 };
const listeners = new Set<() => void>();
const tell = (next: Hold | null): void => {
  hold = next;
  for (const listener of listeners) listener();
};

export const useHold = (): Hold | null => useSyncExternalStore(
  (listener) => { listeners.add(listener); return () => listeners.delete(listener); },
  () => hold,
);

type Find = (x: number, y: number) => Spot | null;
let find: Find = () => null;

/** The view that is open says what is under the pointer. */
export function useDropZone(own: Find): void {
  useEffect(() => {
    find = own;
    // The view that comes next may have said so already.
    return () => { if (find === own) find = () => null; };
  });
}

/** Whether the card that was open is still asking something, which comes first. */
export const asked = (press: React.PointerEvent): boolean => isSpent(press) && get().card !== null;

/** Starts to carry `item` once the pointer moves; without moving it was a click. */
export function lift(event: React.PointerEvent, item: Item, grab: { day?: Day; minutes?: number }, click: () => void): void {
  if (event.button !== 0) return;
  event.stopPropagation();
  if (asked(event)) return;
  const from = { x: event.clientX, y: event.clientY };
  let carrying = false;

  const spot = (): Spot | null => {
    const under = find(pointer.x, pointer.y);
    if (!under) return null;
    const day = under.day - ((grab.day ?? item.first) - item.first);
    if (typeof under.minutes !== "number") return { ...under, day };
    // Something that sat on whole days hangs from the pointer; the rest keeps the place it was held at.
    const top = item.allDay || grab.minutes === undefined ? under.minutes - 10 : under.minutes - grab.minutes;
    return { day, minutes: Math.round(top / 15) * 15 };
  };
  const move = (event: PointerEvent): void => {
    pointer = { x: event.clientX, y: event.clientY };
    if (!carrying && Math.hypot(pointer.x - from.x, pointer.y - from.y) < 5) return;
    if (!carrying) {
      carrying = true;
      document.body.classList.add("carrying");
    }
    tell({ item, spot: spot() });
  };
  const end = (put: boolean): void => {
    removeEventListener("pointermove", move);
    removeEventListener("pointerup", up);
    removeEventListener("pointercancel", cancel);
    removeEventListener("keydown", key, true);
    document.body.classList.remove("carrying");
    const to = hold?.spot;
    tell(null);
    if (put && carrying && to) drop(item, to);
    else if (put && !carrying) click();
  };
  const up = (): void => end(true);
  const cancel = (): void => end(false);
  const key = (event: KeyboardEvent): void => {
    if (event.key !== "Escape") return;
    event.stopPropagation();
    end(false);
  };
  addEventListener("pointermove", move);
  addEventListener("pointerup", up);
  addEventListener("pointercancel", cancel);
  addEventListener("keydown", key, true);
}

const stamp = (time: Date): string => time.toISOString().replace(".000", "");

/** An item as it would be at a spot. */
export function moved(item: Item, { day, minutes }: Spot): Item {
  // On another day it keeps its time, and so does what is shown above the hours for being long.
  const keeps = minutes === undefined || (minutes === null && item.allDay);
  const whole = keeps ? item.whole : minutes === null;
  const days = keeps ? item.last - item.first + 1 : 1;
  const start = whole ? at(day) : at(day, keeps ? minutesOf(item.start) : minutes!);
  const long = item.whole ? (item.task ? item.task.minutes || 30 : 60) * 6e4 : item.end.getTime() - item.start.getTime();
  const end = whole ? at(day + days) : new Date(start.getTime() + long);
  return { ...item, whole, allDay: whole || (keeps && item.allDay), start, end, first: day, last: day + days - 1 };
}

type Times = Pick<Item, "whole" | "start" | "end">;

/** An event at another time. */
export function withTimes(event: CalEvent, { whole, start, end }: Times): CalEvent {
  const say = (time: Date): string => (whole ? isoDay(dayOf(time)) : stamp(time));
  const same = whole === (event.start.length === 10);
  return { ...event, start: say(start), end: say(end), reminders: same ? event.reminders : otherReminders(event.reminders, whole) };
}

/** Gives an event another time: on its card while that is open, or else at once. One that repeats asks how much of it is meant. */
export function reschedule(item: Item, times: Times): void {
  const { card, lists } = get();
  const event = item.event!;
  if (!lists.find((list) => list.id === event.calendar)?.writable) return;
  if (card?.key === item.key) return set({ card: { ...card, event: withTimes(card.event, times) } });
  const after = withTimes(event, times);
  if (!Object.keys(changes(event, after)).length) return;
  if (repeats(event)) set({ card: { event: after, before: event, key: item.key, asks: true } });
  else void saveEvent(event, after);
}

function drop(item: Item, spot: Spot): void {
  const next = moved(item, spot);
  if (item.event) return reschedule(item, next);
  const task = item.task!;
  void saveTask(task, {
    due: next.whole ? isoDay(spot.day) : stamp(next.start),
    ...(next.whole !== item.whole && task.due && { reminders: otherReminders(task.reminders, next.whole) }),
  });
}

/** What is carried while it is over no particular time: it hangs from the pointer and swings a little. */
export function Carried() {
  const hold = useHold();
  const [x, y] = [useMotionValue(0), useMotionValue(0)];
  const [left, top] = [useSpring(x, { stiffness: 900, damping: 55 }), useSpring(y, { stiffness: 900, damping: 55 })];
  const swing = useSpring(useTransform(useVelocity(left), [-1500, 1500], [-9, 9], { clamp: true }), { stiffness: 260, damping: 18 });
  const loose = Boolean(hold && !hold.spot);
  useEffect(() => {
    if (!hold) return;
    x.set(pointer.x);
    y.set(pointer.y);
    if (!loose) { left.jump(pointer.x); top.jump(pointer.y); }
  });
  return createPortal(
    <AnimatePresence>
      {hold && loose && (
        <motion.div
          className="carried" style={{ left, top, rotate: swing, "--c": hold.item.color } as never}
          initial={{ opacity: 0, scale: 0.9 }} animate={{ opacity: 1, scale: 1.03 }} exit={{ opacity: 0, scale: 0.92 }}
        >{hold.item.title}</motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}
