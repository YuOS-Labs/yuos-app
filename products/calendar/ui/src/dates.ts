/** Days and times. A day is a number, so that weeks and months are plain arithmetic. */

/** Days since 1 January 1970, on the calendar on the wall. */
export type Day = number;

const DAY = 864e5;
const language = () => document.documentElement.lang || "en";

export const dayOf = (at: Date): Day => Date.UTC(at.getFullYear(), at.getMonth(), at.getDate()) / DAY;
export const parseDay = (iso: string): Day => Date.parse(iso.slice(0, 10)) / DAY;
export const isoDay = (day: Day): string => new Date(day * DAY).toISOString().slice(0, 10);
export const today = (): Day => dayOf(new Date());

/** The moment a clock on the wall shows `minutes` past midnight on `day`. */
export function at(day: Day, minutes = 0): Date {
  const utc = new Date(day * DAY);
  return new Date(utc.getUTCFullYear(), utc.getUTCMonth(), utc.getUTCDate(), 0, minutes);
}

export const minutesOf = (at: Date): number => at.getHours() * 60 + at.getMinutes();
export const weekday = (day: Day): number => new Date(day * DAY).getUTCDay();
export const dayInMonth = (day: Day): number => new Date(day * DAY).getUTCDate();

/** Months since January of the year 0. */
export const monthOf = (day: Day): number => {
  const utc = new Date(day * DAY);
  return utc.getUTCFullYear() * 12 + utc.getUTCMonth();
};
export const monthStart = (month: number): Day => Date.UTC(Math.floor(month / 12), month % 12, 1) / DAY;
export const yearOf = (day: Day): number => new Date(day * DAY).getUTCFullYear();

/** `first` is the day of the week that weeks begin on; 0 is Sunday. */
export const weekStart = (day: Day, first: number): Day => day - ((weekday(day) - first + 7) % 7);

/** The same day in another month, or that month's last. */
export function addMonths(day: Day, months: number): Day {
  const month = monthOf(day) + months;
  return Math.min(monthStart(month) + dayInMonth(day) - 1, monthStart(month + 1) - 1);
}

const formats = new Map<string, Intl.DateTimeFormat>();

function format(value: Date, options: Intl.DateTimeFormatOptions, utc = false): string {
  const key = JSON.stringify([language(), options, utc]);
  let known = formats.get(key);
  if (!known) {
    known = new Intl.DateTimeFormat(language(), utc ? { ...options, timeZone: "UTC" } : options);
    formats.set(key, known);
  }
  return known.format(value);
}

export const formatDay = (day: Day, options: Intl.DateTimeFormatOptions): string => format(new Date(day * DAY), options, true);

/** `Friday, 25 December`, with the year when it isn't this one. */
export const longDay = (day: Day): string => formatDay(day, {
  weekday: "long", month: "long", day: "numeric", ...(yearOf(day) === yearOf(today()) ? {} : { year: "numeric" }),
});

export const shortDay = (day: Day): string => formatDay(day, {
  weekday: "short", month: "short", day: "numeric", ...(yearOf(day) === yearOf(today()) ? {} : { year: "numeric" }),
});

let clock24 = false;
export const setClock = (on: boolean): void => { clock24 = on; };

/** `2:30 PM`, or `14:30`. */
export function formatTime(at: Date): string {
  const minutes = String(at.getMinutes()).padStart(2, "0");
  if (clock24) return `${String(at.getHours()).padStart(2, "0")}:${minutes}`;
  return format(at, { hour: "numeric", minute: "2-digit", hourCycle: "h12" });
}

const chinese = (): boolean => language().startsWith("zh");

/** `2 PM`, `下午2时` or `14:00`, for a whole hour. */
export const formatHour = (at: Date): string => (clock24 ? formatTime(at) : format(at, { hour: "numeric", hourCycle: "h12" }));

/** `2 PM`, `2:30 PM` or `14:30`: as short as it can be read. */
export const briefTime = (at: Date): string => (at.getMinutes() || chinese() ? formatTime(at) : formatHour(at));

/** `2:30 – 4 PM`, `下午2:30 – 4:00`: what both ends share is said once. */
export function timeRange(start: Date, end: Date): string {
  const [from, to] = [briefTime(start), briefTime(end)];
  if (clock24) return `${from} – ${to}`;
  if (chinese()) return `${from} – ${to.startsWith(from.slice(0, 2)) ? to.slice(2) : to}`;
  return `${to.endsWith(from.slice(-3)) ? from.slice(0, -3) : from} – ${to}`;
}

/** Reads `9`, `930`, `9:30`, `9pm`, `21.30` or `下午 3:30` as minutes past midnight. */
export function parseTime(text: string): number | null {
  const said = text.trim().toLowerCase().replace(/[：.]/g, ":");
  const found = /(\d{1,2}?)(?::?(\d{2}))?(?!\d)/.exec(said);
  if (!found) return null;
  let hour = Number(found[1]);
  const minute = Number(found[2] ?? 0);
  const late = /p|下午|晚|傍晚/.test(said);
  if (late && hour < 12) hour += 12;
  if (/a|上午|早|凌晨/.test(said) && hour === 12) hour = 0;
  return hour < 25 && minute < 60 ? Math.min(hour * 60 + minute, 1439) : null;
}
