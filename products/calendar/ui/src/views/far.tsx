/** Twelve months at a glance, and what is coming up one day after the other. */

import { AnimatePresence, motion } from "motion/react";
import { memo, useEffect, useMemo, useRef, useState } from "react";
import { type CalEvent, frame, t } from "../api.ts";
import {
  type Day, briefTime, dayInMonth, formatDay, longDay, monthOf, monthStart, today, weekStart, weekday, yearOf,
} from "../dates.ts";
import { Icon } from "../icons.tsx";
import type { Item } from "../items.ts";
import { Avatar, Check, Pages, Popover, cx, ease, usePager } from "../parts.tsx";
import { completeTask, firstWeekday, get, show, step, useFaded, useItems, useStore } from "../store.ts";
import { DayList } from "./month.tsx";
import { look, openItem, useNow } from "./time.tsx";

export function YearView() {
  const day = useStore((state) => state.day);
  const year = yearOf(day);
  const { offset, pages, wheel } = usePager(year, (page) => step(page - year));
  const items = useItems();
  const busy = useMemo(() => {
    const days = new Map<Day, Item[]>();
    for (const item of items) {
      for (let one = Math.max(item.first, day - 400); one <= Math.min(item.last, day + 400); one += 1) days.set(one, [...(days.get(one) ?? []), item]);
    }
    return days;
  }, [items, day]);
  return (
    <div className="year" ref={wheel}>
      <Pages offset={offset} pages={pages}>
        {(page) => <div className="months">{Array.from({ length: 12 }, (_, month) => <Small key={month} month={page * 12 + month} busy={busy} index={month} />)}</div>}
      </Pages>
    </div>
  );
}

const Small = memo(function Small({ month, busy, index }: { month: number; busy: Map<Day, Item[]>; index: number }) {
  const [open, setOpen] = useState<Day | null>(null);
  const anchor = useRef<HTMLButtonElement | null>(null);
  const first = weekStart(monthStart(month), firstWeekday());
  return (
    <motion.section initial={{ opacity: 0, y: 14, filter: "blur(4px)" }} animate={{ opacity: 1, y: 0, filter: "blur(0px)" }} transition={{ duration: 0.45, delay: index * 0.02, ease }}>
      <button type="button" className={cx("name", month === monthOf(today()) && "now")} onClick={() => show({ view: "month", day: monthStart(month) })}>
        {formatDay(monthStart(month), { month: "long" })}
      </button>
      <div className="days">
        {Array.from({ length: 7 }, (_, index) => <i key={index}>{formatDay(first + index, { weekday: "narrow" })}</i>)}
        {Array.from({ length: 42 }, (_, index) => first + index).map((day) => {
          if (monthOf(day) !== month) return <span key={day} />;
          const count = busy.get(day)?.length ?? 0;
          return (
            <button
              key={day} type="button" className={cx(day === today() && "today")} style={{ "--busy": Math.min(count, 5) } as never}
              onClick={(event) => { anchor.current = event.currentTarget; if (count) setOpen(day); else show({ view: "day", day }); }}
              onDoubleClick={() => show({ view: "day", day })}
            >{dayInMonth(day)}</button>
          );
        })}
      </div>
      <AnimatePresence>
        {open !== null && (
          <Popover anchor={() => anchor.current} sides={["right", "left", "bottom"]} onClose={() => setOpen(null)} className="day-list">
            <h3><button type="button" onClick={() => show({ view: "day", day: open })}>{longDay(open)}<Icon name="right" size={13} /></button></h3>
            <DayList items={busy.get(open) ?? []} onOpen={(item) => { setOpen(null); show({ view: "week", day: item.first }); setTimeout(() => openItem(item), 350); }} />
          </Popover>
        )}
      </AnimatePresence>
    </motion.section>
  );
});

/** `in 19 min`, when that is worth saying. */
export function until(start: Date, now: Date): string {
  const minutes = Math.ceil((start.getTime() - now.getTime()) / 6e4);
  if (minutes < 60) return t("in {count} min", { count: Math.max(minutes, 1) });
  const hours = Math.floor(minutes / 60);
  return minutes % 60 && hours < 3 ? t("in {hours} h {minutes} min", { hours, minutes: minutes % 60 }) : t("in {hours} h", { hours });
}

export function JoinButton({ event, small }: { event: CalEvent; small?: boolean }) {
  if (!event.join) return null;
  const open = (): void => {
    if (frame()) void frame()!.call("open", { url: event.join });
    else window.open(event.join, "_blank", "noopener");
  };
  return (
    <button type="button" className={cx("primary join", small && "small")} onClick={(click) => { click.stopPropagation(); open(); }} onPointerDown={(press) => press.stopPropagation()}>
      <Icon name="video" size={small ? 14 : 16} />{t("Join")}<Icon name="arrow" size={small ? 12 : 14} />
    </button>
  );
}

const SHOWN = 60;

export function AgendaView() {
  const day = useStore((state) => state.day);
  const lists = useStore((state) => state.lists);
  const items = useItems();
  const faded = useFaded();
  const now = useNow();
  const steps = useRef<HTMLDivElement>(null);
  const days = useMemo(() => Array.from({ length: SHOWN }, (_, index) => day + index)
    .map((day) => ({ day, items: items.filter((item) => item.first <= day && item.last >= day).sort((a, b) => Number(b.allDay) - Number(a.allDay) || a.start.getTime() - b.start.getTime()) }))
    .filter(({ day, items }) => items.length || day === today()), [items, day]);
  const next = items.filter((item) => !item.allDay && item.event && item.end > now).sort((a, b) => a.start.getTime() - b.start.getTime())[0];
  useEffect(() => { steps.current?.scrollTo({ top: 0 }); }, [day]);

  return (
    <div className="agenda" ref={steps}>
      {days.map(({ day, items }, order) => (
        <motion.section
          key={day} className={cx(day === today() && "today", [0, 6].includes(weekday(day)) && "weekend")}
          initial={{ opacity: 0, y: 12, filter: "blur(4px)" }} animate={{ opacity: 1, y: 0, filter: "blur(0px)" }} transition={{ duration: 0.4, delay: Math.min(order, 8) * 0.035, ease }}
        >
          <button type="button" className="date" onClick={() => show({ view: "day", day })}>
            <b>{dayInMonth(day)}</b>
            <span>{day === today() ? t("Today") : day === today() + 1 ? t("Tomorrow") : formatDay(day, { weekday: "long" })}<small>{formatDay(day, { month: "short" })}</small></span>
          </button>
          <div className="cards">
            {!items.length && <p>{t("Nothing planned")}</p>}
            {items.map((item) => {
              const { event, task } = item;
              const soon = item === next && item.start.getTime() - now.getTime() < 12 * 36e5;
              const place = [event?.location, lists.find((list) => list.id === (event?.calendar ?? task?.list))?.name].filter(Boolean).join(" · ");
              return (
                <motion.div
                  key={item.key} layout="position" role="button" tabIndex={0} data-key={item.key} className={cx("row", look(item), faded(item) && "faded")} style={{ "--c": item.color } as never}
                  onClick={() => openItem(item)} onKeyDown={(event) => { if (event.key === "Enter") openItem(item); }} whileTap={{ scale: 0.99 }}
                >
                  <time>{item.allDay ? <em>{t("All day")}</em> : <>{briefTime(item.start)}<small>{briefTime(item.end)}</small></>}</time>
                  {task ? <Check on={task.completed} color={item.color} onChange={(on) => void completeTask(task, on)} /> : <b className="bead" />}
                  <div><strong>{item.title || t("New event")}</strong><small>{place}</small></div>
                  {event?.guests && <span className="faces">{event.guests.slice(0, 4).map((guest) => <Avatar key={guest.email} guest={guest} size={22} />)}</span>}
                  {soon && <span className="soon">{item.start > now ? until(item.start, now) : t("Now")}</span>}
                  {soon && event && <JoinButton event={event} small />}
                </motion.div>
              );
            })}
          </div>
        </motion.section>
      ))}
      {!days.length && <p className="empty">{t("Nothing planned")}</p>}
      <button type="button" className="later" onClick={() => show({ day: get().day + SHOWN })}>{t("Show later days")}</button>
    </div>
  );
}
