/** A month of weeks. */

import { AnimatePresence, motion } from "motion/react";
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { t } from "../api.ts";
import { type Day, dayInMonth, formatDay, formatTime, isoDay, longDay, monthOf, monthStart, shortDay, today, weekStart, weekday } from "../dates.ts";
import { type Spot, lift, moved, useDropZone, useHold } from "../drag.tsx";
import { type Item, dayBars } from "../items.ts";
import { Check, Pages, Popover, cx, isSpent, snap, usePager } from "../parts.tsx";
import { completeTask, draftEvent, firstWeekday, show, step, useFaded, useItems, useStore } from "../store.ts";
import { look, openItem } from "./time.tsx";

const LINE = 22;

/** One step for each push of the wheel, however long it coasts. */
function useWheelSteps(onStep: (by: number) => void): React.RefObject<HTMLDivElement | null> {
  const box = useRef<HTMLDivElement>(null);
  const latest = useRef(onStep);
  latest.current = onStep;
  useEffect(() => {
    const own = box.current;
    if (!own) return;
    let sum = 0;
    let last = 0;
    let locked = 0;
    const roll = (event: WheelEvent): void => {
      if (Math.abs(event.deltaY) <= Math.abs(event.deltaX) || event.ctrlKey) return;
      const now = performance.now();
      if (now - last > 160) sum = 0;
      last = now;
      if (now < locked) return;
      sum += event.deltaY;
      if (Math.abs(sum) < 50) return;
      locked = now + 420;
      latest.current(Math.sign(sum));
      sum = 0;
    };
    own.addEventListener("wheel", roll, { passive: true });
    return () => own.removeEventListener("wheel", roll);
  }, []);
  return box;
}

const firstOf = (month: number): Day => weekStart(monthStart(month), firstWeekday());
const weeksOf = (month: number): number => Math.ceil((monthStart(month + 1) - firstOf(month)) / 7);

export function MonthView() {
  const day = useStore((state) => state.day);
  const month = monthOf(day);
  const { offset, pages, wheel } = usePager(month, (page) => step(page - month));
  const steps = useWheelSteps(step);
  const box = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState(600);
  const items = useItems();

  useLayoutEffect(() => {
    const sizes = new ResizeObserver(([entry]) => setHeight(entry.contentRect.height));
    if (box.current) sizes.observe(box.current);
    return () => sizes.disconnect();
  }, []);

  useDropZone((x, y): Spot | null => {
    const area = box.current?.getBoundingClientRect();
    if (!area || x < area.left || x >= area.right || y < area.top || y >= area.bottom) return null;
    const week = Math.floor(((y - area.top) / area.height) * weeksOf(month));
    return { day: firstOf(month) + week * 7 + Math.floor(((x - area.left) / area.width) * 7) };
  });

  return (
    <div className="month" ref={wheel}>
      <div className="weekdays">
        {Array.from({ length: 7 }, (_, index) => firstOf(month) + index).map((day) => <span key={weekday(day)}>{formatDay(day, { weekday: "short" })}</span>)}
      </div>
      <div className="month-body" ref={(own) => { box.current = own; steps.current = own; }}>
        <Pages offset={offset} pages={pages}>{(page) => <Weeks month={page} items={items} height={height} />}</Pages>
      </div>
    </div>
  );
}

const Weeks = memo(function Weeks({ month, items, height }: { month: number; items: Item[]; height: number }) {
  const weeks = weeksOf(month);
  const first = firstOf(month);
  return (
    <>
      {Array.from({ length: weeks }, (_, week) => (
        <Week key={week} first={first + week * 7} month={month} items={items} height={height / weeks} />
      ))}
    </>
  );
});

function Week({ first, month, items, height }: { first: Day; month: number; items: Item[]; height: number }) {
  const faded = useFaded();
  const hold = useHold();
  const open = useStore((state) => state.card?.key);
  const [more, setMore] = useState<Day | null>(null);
  const cells = useRef<(HTMLDivElement | null)[]>([]);
  const closes = useRef(false);
  const bars = useMemo(() => dayBars(items, first, 7), [items, first]);
  const room = Math.max(1, Math.floor((height - 32) / LINE));
  const counts = Array.from({ length: 7 }, (_, day) => bars.filter((bar) => bar.from <= day && bar.from + bar.length > day));
  // Where not everything fits, the last line says how much more there is.
  const limit = counts.map((all) => (all.some((bar) => bar.lane >= room) ? room - 1 : room));
  const target = hold?.spot ? moved(hold.item, hold.spot) : null;

  return (
    <div className="week" style={{ height }}>
      {counts.map((all, index) => {
        const day = first + index;
        const hidden = all.filter((bar) => bar.lane >= limit[index]).length;
        return (
          <div
            key={day} ref={(own) => { cells.current[index] = own; }}
            className={cx("cell", day === today() && "today", monthOf(day) !== month && "other", target && target.first <= day && target.last >= day && "target")}
            style={{ "--c": hold?.item.color } as never}
            onPointerDown={(event) => { closes.current = isSpent(event); }}
            onClick={(event) => { if (!closes.current && !(event.target as Element).closest("button")) draftEvent(isoDay(day), isoDay(day + 1)); }}
          >
            <button type="button" className="number" onClick={() => show({ view: "day", day })}>
              {dayInMonth(day) === 1 ? formatDay(day, { month: "short", day: "numeric" }) : dayInMonth(day)}
            </button>
            {hidden > 0 && <button type="button" className="more" style={{ top: 28 + limit[index] * LINE }} onClick={() => setMore(day)}>{t("{count} more", { count: hidden })}</button>}
          </div>
        );
      })}
      <AnimatePresence initial={false}>
        {bars.filter((bar) => limit.slice(bar.from, bar.from + bar.length).every((lines) => bar.lane < lines)).map((bar) => {
          const { item } = bar;
          const plain = !item.allDay && item.first === item.last;
          return (
            <motion.div
              key={item.key} data-key={item.key}
              className={cx(plain ? "entry" : "bar", look(item), faded(item) && "faded", hold?.item.key === item.key && "lifted", open === item.key && "open", bar.begins && "begins", bar.ends && "ends")}
              style={{ "--c": item.color } as never}
              initial={{ opacity: 0, scale: 0.96, left: `${(bar.from / 7) * 100}%`, width: `${(bar.length / 7) * 100}%`, top: 28 + bar.lane * LINE }} exit={{ opacity: 0, scale: 0.96 }} transition={snap}
              animate={{ opacity: 1, scale: 1, left: `${(bar.from / 7) * 100}%`, width: `${(bar.length / 7) * 100}%`, top: 28 + bar.lane * LINE }}
              onPointerDown={(event) => {
                const box = event.currentTarget.parentElement!.getBoundingClientRect();
                lift(event, item, { day: first + Math.floor(((event.clientX - box.left) / box.width) * 7) }, () => openItem(item));
              }}
              onClick={(event) => event.stopPropagation()}
            >
              <div>
                {item.task ? <Check on={item.task.completed} color={item.color} onChange={(on) => void completeTask(item.task!, on)} /> : plain && <b className="dot" />}
                <span>{item.title || t("New event")}</span>
                {plain && <time>{formatTime(item.start)}</time>}
              </div>
            </motion.div>
          );
        })}
      </AnimatePresence>
      <AnimatePresence>
        {more !== null && (
          <Popover anchor={() => cells.current[more - first]} sides={["right", "left"]} onClose={() => setMore(null)} className="day-list">
            <h3>{longDay(more)}</h3>
            <DayList items={items.filter((item) => item.first <= more && item.last >= more)} onOpen={(item) => { setMore(null); openItem(item); }} />
          </Popover>
        )}
      </AnimatePresence>
    </div>
  );
}

/** What there is on one day, one under the other. */
export function DayList({ items, onOpen, dated }: { items: Item[]; onOpen: (item: Item) => void; dated?: boolean }) {
  const sorted = [...items].sort((a, b) => (dated ? 0 : Number(b.allDay) - Number(a.allDay)) || a.start.getTime() - b.start.getTime());
  return (
    <div className="rows">
      {sorted.map((item) => (
        <button key={item.key} type="button" className={look(item)} style={{ "--c": item.color } as never} onClick={() => onOpen(item)}>
          <b className="dot" /><span>{item.title || t("New event")}</span><time>{dated ? `${shortDay(item.first)} ` : ""}{item.allDay ? (dated ? "" : t("All day")) : formatTime(item.start)}</time>
        </button>
      ))}
    </div>
  );
}
