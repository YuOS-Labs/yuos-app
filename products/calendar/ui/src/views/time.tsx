/** A day or a week, hour by hour. */

import { AnimatePresence, motion } from "motion/react";
import { type PointerEvent as Press, memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { t } from "../api.ts";
import { type Day, at, dayInMonth, formatDay, formatHour, formatTime, minutesOf, timeRange, today, weekStart, weekday } from "../dates.ts";
import { type Hold, type Spot, asked, lift, moved, reschedule, useDropZone, useHold } from "../drag.tsx";
import { Icon } from "../icons.tsx";
import { type Block, type Item, dayBars, dayBlocks } from "../items.ts";
import { Check, Pages, cx, isSpent, snap, soft, usePager } from "../parts.tsx";
import { completeTask, draftEvent, firstWeekday, openEvent, set, show, useFaded, useItems, useStore } from "../store.ts";

const HOUR = 56;
const top = (minutes: number): number => (minutes / 60) * HOUR;

/** The time, again whenever it matters. */
export function useNow(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = setInterval(() => setNow(new Date()), 20_000);
    return () => clearInterval(timer);
  }, []);
  return now;
}

/** Opens what was clicked: an event has a card, a task is in its list. */
export function openItem(item: Item): void {
  if (item.event) openEvent(item.event);
  else {
    set({ todo: true });
    setTimeout(() => dispatchEvent(new CustomEvent("calendar-task", { detail: item.task!.id })), 50);
  }
}

export function look(item: Item): string {
  const { event, task } = item;
  return cx(
    item.ghost && "ghost", task && "task", task?.completed && "done",
    event?.response === "declined" && "declined", event?.response === "unanswered" && "unanswered",
    (event?.response === "tentative" || event?.status === "tentative") && "tentative",
    item.end < new Date() && !item.ghost && "past",
  );
}

export function TimeView({ days }: { days: 1 | 7 }) {
  const day = useStore((state) => state.day);
  const origin = days === 1 ? 0 : weekStart(0, firstWeekday());
  const first = days === 1 ? day : weekStart(day, firstWeekday());
  const startOf = (page: number): Day => origin + page * days;
  const { offset, pages, wheel } = usePager((first - origin) / days, (page) => show({ day: startOf(page) + (day - first) }));
  const items = useItems();
  const hold = useHold();
  const scroll = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const lane = useRef<HTMLDivElement>(null);

  // The day begins in the morning, or later when now would be out of sight.
  useLayoutEffect(() => {
    const seen = (scroll.current!.clientHeight / HOUR) * 60;
    scroll.current!.scrollTop = top(Math.max(7.5 * 60, minutesOf(new Date()) - seen + 180));
  }, []);

  const spotAt = (x: number, y: number): Spot | null => {
    const [grid, whole, box] = [body.current, lane.current, scroll.current].map((part) => part?.getBoundingClientRect());
    if (!grid || !whole || !box || x < grid.left || x >= grid.right) return null;
    const under = first + Math.floor(((x - grid.left) / grid.width) * days);
    if (y >= whole.top - 40 && y < whole.bottom) return { day: under, minutes: null };
    if (y < box.top || y > box.bottom) return null;
    return { day: under, minutes: Math.max(0, Math.min(1439, ((y - grid.top) / HOUR) * 60)) };
  };
  useDropZone(spotAt);

  // Near an edge, the hours come along.
  useEffect(() => {
    if (!hold) return;
    let frame = 0;
    let y = 0;
    const move = (event: PointerEvent): void => { y = event.clientY; };
    const roll = (): void => {
      const box = scroll.current?.getBoundingClientRect();
      if (box && y > box.top && y < box.top + 40) scroll.current!.scrollTop -= 7;
      if (box && y > box.bottom - 40) scroll.current!.scrollTop += 7;
      frame = requestAnimationFrame(roll);
    };
    addEventListener("pointermove", move);
    frame = requestAnimationFrame(roll);
    return () => { removeEventListener("pointermove", move); cancelAnimationFrame(frame); };
  }, [Boolean(hold)]);

  const lanes = useMemo(() => Math.max(0, ...dayBars(items.filter((item) => item.allDay), first, days).map((bar) => bar.lane + 1)), [items, first, days]);
  const [open, setOpen] = useState(false);
  const shown = open ? lanes : Math.min(lanes, 3);

  return (
    <div className={cx("time", days === 1 && "single")} ref={wheel}>
      {days === 1 ? <Strip day={day} items={items} /> : (
        <div className="time-head">
          <div className="corner" />
          <Pages offset={offset} pages={pages}>{(page) => <Heads first={startOf(page)} days={days} />}</Pages>
        </div>
      )}
      <motion.div className="lane" ref={lane} initial={false} animate={{ height: shown * 24 + (shown ? 8 : 5) }} transition={soft}>
        <div className="corner">
          {lanes > 3 && <button type="button" onClick={() => setOpen(!open)}><motion.span animate={{ rotate: open ? 180 : 0 }}><Icon name="down" size={12} /></motion.span></button>}
        </div>
        <Pages offset={offset} pages={pages}>{(page) => <Lane items={items} first={startOf(page)} days={days} hold={hold} limit={shown} />}</Pages>
      </motion.div>
      <div className="time-scroll" ref={scroll}>
        <div className="hours" style={{ height: HOUR * 24 }}>
          <Hours now={first <= today() && today() < first + days} />
        </div>
        <div className="grid" ref={body} style={{ height: HOUR * 24 }}>
          <Pages offset={offset} pages={pages}>{(page) => <Grid items={items} first={startOf(page)} days={days} hold={hold} find={spotAt} />}</Pages>
        </div>
      </div>
    </div>
  );
}

const Heads = memo(function Heads({ first, days }: { first: Day; days: number }) {
  useNow();
  return (
    <>
      {Array.from({ length: days }, (_, index) => first + index).map((day) => (
        <button key={day} type="button" className={cx("head", day === today() && "today", day < today() && "past")} onClick={() => show({ view: "day", day })}>
          <span>{formatDay(day, { weekday: "short" })}</span>
          <b>{dayInMonth(day)}</b>
        </button>
      ))}
    </>
  );
});

/** The week around a day; the mark slides to the day that is chosen. */
function Strip({ day, items }: { day: Day; items: Item[] }) {
  const first = weekStart(day, firstWeekday());
  return (
    <div className="week-strip">
      {Array.from({ length: 7 }, (_, index) => first + index).map((one, index) => {
        const colors = [...new Set(items.filter((item) => item.first <= one && item.last >= one).map((item) => item.color))].slice(0, 4);
        return (
          <button key={index} type="button" className={cx(one === day && "chosen", one === today() && "today")} onClick={() => show({ day: one })}>
            {one === day && <motion.i layoutId="strip" className="mark" transition={snap} />}
            <span>{formatDay(one, { weekday: "short" })}</span><b>{dayInMonth(one)}</b>
            <em>{colors.map((color) => <i key={color} style={{ background: color }} />)}</em>
          </button>
        );
      })}
    </div>
  );
}

const Lane = memo(function Lane({ items, first, days, hold, limit }: { items: Item[]; first: Day; days: number; hold: Hold | null; limit: number }) {
  const faded = useFaded();
  const bars = useMemo(() => dayBars(items.filter((item) => item.allDay), first, days), [items, first, days]);
  const target = hold?.spot?.minutes === null ? moved(hold.item, hold.spot) : null;
  return (
    <div
      className="lane-days"
      onPointerDown={(event) => {
        if (event.button !== 0 || isSpent(event) || event.target !== event.currentTarget) return;
        const box = event.currentTarget.getBoundingClientRect();
        const day = first + Math.floor(((event.clientX - box.left) / box.width) * days);
        const say = (day: Day): string => new Date(day * 864e5).toISOString().slice(0, 10);
        draftEvent(say(day), say(day + 1));
      }}
    >
      <AnimatePresence initial={false}>
        {bars.filter((bar) => bar.lane < limit).map((bar) => (
          <motion.div
            key={bar.item.key} data-key={bar.item.key} className={cx("bar", look(bar.item), faded(bar.item) && "faded", hold?.item.key === bar.item.key && "lifted", bar.begins && "begins", bar.ends && "ends")}
            style={{ "--c": bar.item.color } as never}
            initial={{ opacity: 0, scale: 0.96 }} exit={{ opacity: 0, scale: 0.96 }} transition={snap}
            animate={{ opacity: 1, scale: 1, left: `${(bar.from / days) * 100}%`, width: `${(bar.length / days) * 100}%`, top: bar.lane * 24 + 2 }}
            onPointerDown={(event) => {
              const box = event.currentTarget.parentElement!.getBoundingClientRect();
              lift(event, bar.item, { day: first + Math.floor(((event.clientX - box.left) / box.width) * days) }, () => openItem(bar.item));
            }}
          >
            <div>{bar.item.task && <Check on={bar.item.task.completed} color={bar.item.color} onChange={(on) => void completeTask(bar.item.task!, on)} />}<span>{bar.item.title || t("New event")}</span></div>
          </motion.div>
        ))}
      </AnimatePresence>
      {target && target.first < first + days && target.last >= first && (
        <motion.div
          className="bar target" style={{ "--c": target.color } as never} initial={false} transition={snap}
          animate={{ left: `${((Math.max(target.first, first) - first) / days) * 100}%`, width: `${((Math.min(target.last, first + days - 1) - Math.max(target.first, first) + 1) / days) * 100}%`, top: 2 }}
        ><div><span>{target.title}</span></div></motion.div>
      )}
    </div>
  );
});

/** A stretch of time being drawn, or an end of an event being pulled. */
interface Pull {
  day: Day;
  from: number;
  to: number;
  item?: Item;
}

const Grid = memo(function Grid({ items, first, days, hold, find }: {
  items: Item[]; first: Day; days: number; hold: Hold | null; find: (x: number, y: number) => Spot | null;
}) {
  const faded = useFaded();
  const now = useNow();
  const [pull, setPull] = useState<Pull | null>(null);
  const columns = useMemo(() => Array.from({ length: days }, (_, index) => {
    const day = first + index;
    return { day, blocks: dayBlocks(items, day) };
  }), [items, first, days]);

  /** Follows the pointer in quarters of an hour until it is let go. */
  const follow = (begin: Pull, change: (minutes: number) => Pull, done: (last: Pull, drawn: boolean) => void): void => {
    let last = begin;
    let drawn = false;
    const move = (event: PointerEvent): void => {
      const minutes = find(event.clientX, event.clientY)?.minutes;
      if (typeof minutes !== "number") return;
      const next = change(Math.round(minutes / 15) * 15);
      if (next.from === last.from && next.to === last.to) return;
      drawn = true;
      last = next;
      setPull(next);
    };
    const end = (keep: boolean): void => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      removeEventListener("keydown", key, true);
      setPull(null);
      if (keep) done(last, drawn);
    };
    const up = (): void => end(true);
    const key = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      end(false);
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    addEventListener("keydown", key, true);
  };

  const draw = (event: Press, day: Day): void => {
    if (event.button !== 0 || isSpent(event) || (event.target as Element).closest(".block")) return;
    const minutes = find(event.clientX, event.clientY)?.minutes;
    if (typeof minutes !== "number") return;
    const from = Math.floor(minutes / 30) * 30;
    follow({ day, from, to: from + 60 }, (now) => (now >= from ? { day, from, to: Math.max(now, from + 15) } : { day, from: now, to: from }), (last) => {
      draftEvent(at(day, last.from), at(day, last.to));
    });
  };

  const resize = (event: Press, block: Block, edge: "from" | "to"): void => {
    if (event.button !== 0) return;
    event.stopPropagation();
    if (asked(event)) return;
    const { item } = block;
    const day = edge === "from" ? item.first : item.last;
    const from = item.first === day ? minutesOf(item.start) : 0;
    const to = item.last === day ? minutesOf(item.end) || 1440 : 1440;
    follow({ day, from, to, item }, (now) => (edge === "from"
      ? { day, item, from: Math.min(now, to - 15), to } : { day, item, from, to: Math.max(now, from + 15) }), (last, drawn) => {
      if (!drawn) return openItem(item);
      const start = edge === "from" ? at(day, last.from) : item.start;
      const end = edge === "to" ? at(day, last.to) : item.end;
      reschedule(item, { whole: false, start, end });
    });
  };

  const target = typeof hold?.spot?.minutes === "number" ? moved(hold.item, hold.spot) : null;
  const drawn = pull && !pull.item ? pull : null;

  return (
    <>
      {columns.map(({ day, blocks }, index) => (
        <div key={day} className={cx("column", day === today() && "today", [0, 6].includes(weekday(day)) && "weekend")} onPointerDown={(event) => draw(event, day)}>
          <AnimatePresence initial={false}>
            {blocks.map((block) => (
              <Placed
                key={block.item.key} block={pull?.item?.key === block.item.key && pull.day === day ? { ...block, from: pull.from, to: pull.to } : block}
                faded={faded(block.item)} lifted={hold?.item.key === block.item.key} pulled={pull?.item?.key === block.item.key}
                onLift={(event) => {
                  const spot = find(event.clientX, event.clientY);
                  lift(event, block.item, { day, minutes: (spot?.minutes ?? 0) - (block.begins ? block.from : block.from - (day - block.item.first) * 1440) }, () => openItem(block.item));
                }}
                onResize={(event, edge) => resize(event, block, edge)}
              />
            ))}
          </AnimatePresence>
          {day === today() && <motion.i className="now-line" animate={{ top: top(minutesOf(now)) }} initial={false} transition={{ duration: 0.6 }} />}
          {drawn?.day === day && index >= 0 && (
            <motion.div className="block target" style={{ "--c": "var(--ink)" } as never} initial={{ opacity: 0, scale: 0.97 }} animate={{ opacity: 1, scale: 1, top: top(drawn.from), height: top(drawn.to - drawn.from) - 2 }} transition={snap}>
              <div className="face"><span className="when">{timeRange(at(day, drawn.from), at(day, drawn.to))}</span></div>
            </motion.div>
          )}
        </div>
      ))}
      {target && target.first >= first && target.first < first + days && (
        <motion.div
          className="block target raised" style={{ "--c": target.color, width: `calc(${100 / days}% - 4px)` } as never} transition={snap}
          initial={false} animate={{ left: `${((target.first - first) / days) * 100}%`, top: top(minutesOf(target.start)), height: Math.max(top((target.end.getTime() - target.start.getTime()) / 6e4) - 2, 20), scale: 1.02 }}
        >
          <div className="face"><strong>{target.title || t("New event")}</strong><span className="when">{timeRange(target.start, target.end)}</span></div>
        </motion.div>
      )}
    </>
  );
});

function Placed({ block, faded, lifted, pulled, onLift, onResize }: {
  block: Block; faded: boolean; lifted: boolean; pulled: boolean;
  onLift: (event: Press) => void; onResize: (event: Press, edge: "from" | "to") => void;
}) {
  const { item, from, to, column, columns, span, begins, ends } = block;
  const open = useStore((state) => state.card?.key === item.key);
  const height = Math.max(top(to - from) - 2, 18);
  const size = height < 34 ? "tiny" : height < 46 ? "short" : "";
  const left = (column / columns) * 100;
  const width = (span / columns) * 100;
  return (
    <motion.div
      data-key={item.key} className={cx("block", size, look(item), faded && "faded", lifted && "lifted", (open || pulled) && "open", begins && "begins", ends && "ends")}
      style={{ "--c": item.color, zIndex: open ? 5 : column + 1 } as never}
      initial={{ opacity: 0, scale: 0.94, left: `${left}%`, width: `calc(${width}% - 3px)`, top: top(from), height }}
      animate={{ opacity: 1, scale: 1, left: `${left}%`, width: `calc(${width}% - 3px)`, top: top(from), height }}
      exit={{ opacity: 0, scale: 0.94, transition: { duration: 0.14 } }} transition={pulled ? { type: "spring", stiffness: 1200, damping: 70 } : snap}
      onPointerDown={onLift}
    >
      <div className="face">
        <strong style={{ WebkitLineClamp: size ? 1 : Math.max(1, Math.floor((height - 24) / 15.4)) }}>
          {item.task && <Check on={item.task.completed} color={item.color} onChange={(on) => void completeTask(item.task!, on)} />}
          {item.title || t("New event")}
        </strong>
        <span className="when">{size ? formatTime(item.start) : timeRange(item.start, item.end)}</span>
        {!size && height > 62 && item.event?.location && <span className="where">{item.event.location}</span>}
      </div>
      {begins && !item.task && <i className="edge from" onPointerDown={(event) => onResize(event, "from")} />}
      {ends && !item.task && <i className="edge to" onPointerDown={(event) => onResize(event, "to")} />}
    </motion.div>
  );
}

/** The hours in the margin, and on the line that says now, the time. */
function Hours({ now: shown }: { now: boolean }) {
  const now = useNow();
  const minutes = minutesOf(now);
  return (
    <>
      {Array.from({ length: 23 }, (_, index) => (index + 1) * 60).map((hour) => (
        <span key={hour} style={{ top: top(hour), opacity: shown && Math.abs(hour - minutes) < 18 ? 0 : 1 }}>{formatHour(at(0, hour))}</span>
      ))}
      <AnimatePresence>
        {shown && (
          <motion.b className="now-tag" initial={{ opacity: 0, x: 6 }} animate={{ opacity: 1, x: 0, top: top(minutes) }} exit={{ opacity: 0, x: 6 }} transition={soft}>
            {formatTime(now)}
          </motion.b>
        )}
      </AnimatePresence>
    </>
  );
}
