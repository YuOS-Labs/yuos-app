/** A small month to pick days from. */

import { AnimatePresence, motion } from "motion/react";
import { useEffect, useId, useState } from "react";
import { t } from "./api.ts";
import { type Day, dayInMonth, formatDay, longDay, monthOf, monthStart, today, weekStart } from "./dates.ts";
import { Rolling, Tool, cx, ease, snap } from "./parts.tsx";
import { firstWeekday } from "./store.ts";

export function MiniMonth({ day, onPick, week, busy }: {
  day: Day;
  onPick: (day: Day) => void;
  /** Marks the whole week of the day. */
  week?: boolean;
  busy?: Set<Day>;
}) {
  const [month, setMonth] = useState(monthOf(day));
  const [way, setWay] = useState(1);
  const [over, setOver] = useState<Day | null>(null);
  const id = useId();
  useEffect(() => { turn(monthOf(day)); }, [day]);
  const turn = (to: number): void => {
    setWay(to >= month ? 1 : -1);
    setMonth(to);
  };
  const first = weekStart(monthStart(month), firstWeekday());
  const marked = weekStart(day, firstWeekday());
  return (
    <div className="mini">
      <header>
        <button type="button" onClick={() => { turn(monthOf(today())); onPick(today()); }}>
          <Rolling text={formatDay(monthStart(month), { month: "long", year: "numeric" })} order={month} />
        </button>
        <Tool icon="left" label={t("Previous month")} onClick={() => turn(month - 1)} size={14} />
        <Tool icon="right" label={t("Next month")} onClick={() => turn(month + 1)} size={14} />
      </header>
      <div className="mini-names">{Array.from({ length: 7 }, (_, index) => <i key={index}>{formatDay(first + index, { weekday: "narrow" })}</i>)}</div>
      <div className="mini-days" onPointerLeave={() => setOver(null)}>
        <AnimatePresence mode="popLayout" initial={false} custom={way}>
          <motion.div
            key={month} custom={way} transition={{ duration: 0.34, ease }}
            variants={{
              from: (way: number) => ({ x: way * 28, opacity: 0, filter: "blur(4px)" }),
              here: { x: 0, opacity: 1, filter: "blur(0px)" },
              to: (way: number) => ({ x: way * -28, opacity: 0, filter: "blur(4px)" }),
            }}
            initial="from" animate="here" exit="to"
          >
            {Array.from({ length: 42 }, (_, index) => first + index).map((one) => (
              <button
                key={one} type="button" aria-label={longDay(one)} onPointerEnter={() => setOver(one)} onClick={() => onPick(one)}
                className={cx(one === today() && "today", one === day && "chosen", monthOf(one) !== month && "other", week && one >= marked && one < marked + 7 && "marked", busy?.has(one) && "busy")}
              >
                {over === one && one !== day && <motion.i layoutId={`${id}over`} className="halo" transition={{ type: "spring", stiffness: 700, damping: 45 }} />}
                {one === day && <motion.i layoutId={`${id}day`} className="disc" transition={snap} />}
                <span>{dayInMonth(one)}</span>
              </button>
            ))}
          </motion.div>
        </AnimatePresence>
      </div>
    </div>
  );
}
