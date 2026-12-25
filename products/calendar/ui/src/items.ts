/** What goes where: events and tasks as things on days, side by side when they overlap. */

import type { CalEvent, List, Task } from "./api.ts";
import { type Day, at, dayOf, minutesOf, parseDay, today } from "./dates.ts";

export const COLORS = [
  "#4c7dff", "#0091ff", "#12a594", "#30a46c", "#f5a623", "#f76b15", "#e5484d", "#f26d78", "#a855f7", "#8b8df2", "#8b8d98",
];

/** An event or a task that has a place in time. */
export interface Item {
  key: string;
  title: string;
  color: string;
  /** On days, without a time. */
  whole: boolean;
  /** Shown above the hours: on whole days, or longer than one. */
  allDay: boolean;
  start: Date;
  end: Date;
  first: Day;
  last: Day;
  event?: CalEvent;
  task?: Task;
  /** Proposed by Yu, or not saved yet. */
  ghost?: boolean;
}

const DAY = 864e5;

export const eventKey = (event: CalEvent): string => `${event.id} ${event.occurrence ?? ""}`;

export function eventItem(event: CalEvent, lists: List[]): Item {
  const whole = event.start.length === 10;
  const start = whole ? at(parseDay(event.start)) : new Date(event.start);
  const end = whole ? at(parseDay(event.end)) : new Date(event.end);
  const first = dayOf(start);
  return {
    key: eventKey(event),
    title: event.title,
    color: event.color || lists.find((list) => list.id === event.calendar)?.color || COLORS[0],
    whole,
    allDay: whole || end.getTime() - start.getTime() >= DAY,
    start,
    end,
    first,
    // One that ends at midnight isn't on the next day.
    last: Math.max(first, dayOf(new Date(end.getTime() - 1))),
    event,
  };
}

/** A task shows on the day it is due, and one that is overdue shows today. */
export function taskItem(task: Task, lists: List[]): Item | null {
  if (!task.due || task.deleted) return null;
  const whole = task.due.length === 10;
  const due = whole ? at(parseDay(task.due)) : new Date(task.due);
  const day = whole && !task.completed ? Math.max(dayOf(due), today()) : dayOf(due);
  return {
    key: `task ${task.id}`,
    title: task.title,
    color: lists.find((list) => list.id === task.list)?.color ?? COLORS[10],
    whole,
    allDay: whole,
    start: whole ? at(day) : due,
    end: whole ? at(day + 1) : new Date(due.getTime() + (task.minutes || 30) * 6e4),
    first: day,
    last: day,
    task,
  };
}

/** A piece of an item on one day, in minutes past midnight, with its share of the width. */
export interface Block {
  item: Item;
  from: number;
  to: number;
  column: number;
  columns: number;
  /** How many columns it is wide. */
  span: number;
  begins: boolean;
  ends: boolean;
}

/** Lays out what happens on one day: overlapping blocks share the width, and take what is free beside them. */
export function dayBlocks(items: Item[], day: Day): Block[] {
  const blocks: Block[] = items
    .filter((item) => !item.allDay && item.first <= day && item.last >= day)
    .map((item) => {
      const begins = item.first === day;
      const ends = item.last === day;
      const from = begins ? minutesOf(item.start) : 0;
      const to = dayOf(item.end) === day ? minutesOf(item.end) : 1440;
      return { item, from, to: Math.max(to, from + 15), column: 0, columns: 1, span: 1, begins, ends };
    })
    .sort((a, b) => a.from - b.from || b.to - a.to || (a.item.key < b.item.key ? -1 : 1));

  let group: Block[] = [];
  let ending = 0;
  const settle = (): void => {
    const columns = Math.max(0, ...group.map((block) => block.column)) + 1;
    for (const block of group) {
      block.columns = columns;
      while (block.column + block.span < columns && !group.some((other) =>
        other.column === block.column + block.span && other.from < block.to && other.to > block.from)) block.span += 1;
    }
    group = [];
  };
  for (const block of blocks) {
    if (block.from >= ending) settle();
    const taken = new Set(group.filter((other) => other.to > block.from).map((other) => other.column));
    while (taken.has(block.column)) block.column += 1;
    group.push(block);
    ending = Math.max(ending, block.to);
  }
  settle();
  return blocks;
}

/** A bar over one or more days. */
export interface Bar {
  item: Item;
  /** Days from the first one shown. */
  from: number;
  length: number;
  lane: number;
  begins: boolean;
  ends: boolean;
}

/** Puts bars in lanes, long ones on top, so that none cover each other. */
export function dayBars(items: Item[], first: Day, days: number): Bar[] {
  const bars = items
    .filter((item) => item.first < first + days && item.last >= first)
    .map((item) => {
      const from = Math.max(item.first, first) - first;
      const to = Math.min(item.last, first + days - 1) - first;
      return { item, from, length: to - from + 1, lane: 0, begins: item.first >= first, ends: item.last < first + days };
    })
    .sort((a, b) =>
      Number(b.item.last > b.item.first) - Number(a.item.last > a.item.first)
      || Number(b.item.allDay) - Number(a.item.allDay)
      || a.item.start.getTime() - b.item.start.getTime()
      || (a.item.key < b.item.key ? -1 : 1));
  const lanes: boolean[][] = [];
  for (const bar of bars) {
    const days = Array.from({ length: bar.length }, (_, index) => bar.from + index);
    while (days.some((day) => lanes[bar.lane]?.[day])) bar.lane += 1;
    for (const day of days) (lanes[bar.lane] ??= [])[day] = true;
  }
  return bars;
}
