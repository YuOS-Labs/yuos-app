/** How an event repeats: its rule, taken apart, put together, and in words. */

import { t } from "./api.ts";
import { type Day, dayInMonth, dayOf, formatDay, isoDay, monthOf, monthStart, parseDay, shortDay, weekday } from "./dates.ts";

export interface Rule {
  freq: "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY";
  interval: number;
  /** Weekdays from 0, Sunday. */
  days: number[];
  /** On which one of those in the month; -1 is the last. */
  nth: number | null;
  /** The last day it may be on, as `2026-12-25`. */
  until: string | null;
  count: number | null;
}

const NAMES = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];

/** The day a series ends on; with a time that is given in UTC. */
function lastDay(until: string): string {
  const [, year, month, day, time] = /^(\d{4})(\d\d)(\d\d)(?:T(\d\d\d\d))?/.exec(until) ?? [];
  if (!time) return `${year}-${month}-${day}`;
  return isoDay(dayOf(new Date(Date.UTC(+year, +month - 1, +day, +time.slice(0, 2), +time.slice(2)))));
}

/** Takes a rule apart, unless there is more to it than can be said and changed here. */
export function readRule(text: string): Rule | null {
  const parts = new Map(text.split(";").map((part) => part.split("=") as [string, string]));
  const { FREQ: freq, INTERVAL, BYDAY, UNTIL, COUNT, WKST: _, BYMONTH: month = "", BYMONTHDAY: date = "", ...rest } = Object.fromEntries(parts);
  if (freq !== "DAILY" && freq !== "WEEKLY" && freq !== "MONTHLY" && freq !== "YEARLY") return null;
  const days = (BYDAY ?? "").split(",").filter(Boolean);
  const nths = new Set(days.map((day) => Number(day.slice(0, -2))));
  const [nth] = nths;
  const plain = freq === "WEEKLY" ? !nth : !days.length || (freq === "MONTHLY" && nths.size === 1 && nth !== 0);
  if (!plain || Object.keys(rest).length || /[,-]/.test(month + date)) return null;
  return {
    freq,
    interval: Number(INTERVAL ?? 1),
    days: days.map((day) => NAMES.indexOf(day.slice(-2))),
    nth: nth || null,
    until: UNTIL ? lastDay(UNTIL) : null,
    count: Number(COUNT) || null,
  };
}

/** `timed` events end their series at the end of that day, on the clock of this computer. */
export function writeRule(rule: Rule, timed: boolean): string {
  const parts = [`FREQ=${rule.freq}`];
  if (rule.interval > 1) parts.push(`INTERVAL=${rule.interval}`);
  if (rule.days.length) parts.push(`BYDAY=${[...rule.days].sort().map((day) => `${rule.nth ?? ""}${NAMES[day]}`).join(",")}`);
  if (rule.count) parts.push(`COUNT=${rule.count}`);
  else if (rule.until) {
    const end = new Date(`${rule.until}T23:59:59`).toISOString().replace(/[-:]|\.\d+/g, "");
    parts.push(`UNTIL=${timed ? end : rule.until.replaceAll("-", "")}`);
  }
  return parts.join(";");
}

/** Which Friday of the month a day is: 1 to 4, or -1 for the last. */
export function nthOf(day: Day): number {
  const nth = Math.ceil(dayInMonth(day) / 7);
  return nth > 4 || day + 7 >= monthStart(monthOf(day) + 1) ? -1 : nth;
}

export const weekdayName = (day: number, width: "short" | "long" | "narrow" = "short"): string => formatDay(3 + day, { weekday: width });

export const nthName = (nth: number): string => t({ 1: "first", 2: "second", 3: "third", 4: "fourth" }[nth] ?? "last");

export function sayRule(text: string, start: Day): string {
  const rule = readRule(text);
  if (!rule) return t("Repeats");
  const { interval: count, days, nth } = rule;
  const date = formatDay(start, { month: "long", day: "numeric" });
  const names = [...days].sort((a, b) => ((a + 6) % 7) - ((b + 6) % 7)).map((day) => weekdayName(day)).join(t(", "));
  const said = {
    DAILY: () => (count > 1 ? t("Every {count} days", { count }) : t("Every day")),
    WEEKLY: () => {
      if (days.length === 5 && !days.includes(0) && !days.includes(6) && count === 1) return t("Every weekday");
      const on = names || weekdayName(weekday(start));
      return count > 1 ? t("Every {count} weeks on {days}", { count, days: on }) : t("Every week on {days}", { days: on });
    },
    MONTHLY: () => {
      const on = nth && days.length
        ? t("the {nth} {day}", { nth: nthName(nth), day: days.length > 1 ? names : weekdayName(days[0], "long") })
        : t("day {day}", { day: dayInMonth(start) });
      return count > 1 ? t("Every {count} months on {day}", { count, day: on }) : t("Every month on {day}", { day: on });
    },
    YEARLY: () => (count > 1 ? t("Every {count} years on {date}", { count, date }) : t("Every year on {date}", { date })),
  }[rule.freq]();
  if (rule.count) return `${said}${t(", {count} times", { count: rule.count })}`;
  return rule.until ? `${said}${t(", until {date}", { date: shortDay(parseDay(rule.until)) })}` : said;
}
