/** The card of an event. Everything on it can be changed where it stands, and the calendar shows it at once. */

import { AnimatePresence, motion } from "motion/react";
import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { type CalEvent, type Guest, call, frame, message, t } from "./api.ts";
import { type Day, at, briefTime, dayOf, formatTime, isoDay, minutesOf, parseDay, parseTime, shortDay, weekday } from "./dates.ts";
import { Icon, type IconName } from "./icons.tsx";
import { COLORS } from "./items.ts";
import { MiniMonth } from "./mini.tsx";
import { withTimes } from "./drag.tsx";
import { Avatar, type Choice, Choices, Menu, Pills, Popover, ScopeChoice, Switch, Tool, cx, ease, settleTyping, soft } from "./parts.tsx";
import { type Rule, nthName, nthOf, readRule, sayRule, weekdayName, writeRule } from "./repeat.ts";
import {
  type Card, type Scope, addEvent, changes, deleteEvent, draftEvent, fail, firstWeekday, get, openYu, repeats, respond, saveEvent, say, set, setSpace, useStore,
} from "./store.ts";
import { JoinButton } from "./views/far.tsx";

const stamp = (time: Date): string => time.toISOString().replace(".000", "");
const isWhole = (event: CalEvent): boolean => event.start.length === 10;

/** The first and last day of an event, and its clock times. */
function times(event: CalEvent): { first: Day; last: Day; from: number; to: number } {
  if (isWhole(event)) return { first: parseDay(event.start), last: parseDay(event.end) - 1, from: 540, to: 600 };
  const [start, end] = [new Date(event.start), new Date(event.end)];
  return { first: dayOf(start), last: dayOf(end), from: minutesOf(start), to: minutesOf(end) };
}

export function EventCard() {
  const card = useStore((state) => state.card);
  return <AnimatePresence>{card && <Open key={card.key} card={card} />}</AnimatePresence>;
}

function Open({ card }: { card: Card }) {
  const { event, before } = card;
  const lists = useStore((state) => state.lists);
  const list = lists.find((list) => list.id === event.calendar);
  const fixed = Boolean(before) && list?.writable === false;
  const [mode, setMode] = useState<"" | "save" | "delete">(card.asks ? "save" : "");
  const [mail, setMail] = useState(true);
  const [shown, setShown] = useState<string[]>([]);
  const changed = before ? changes(before, event) : {};
  const same = Object.keys(changed).length === 0;
  const whole = isWhole(event);

  const change = (part: Partial<CalEvent>): void => {
    const { card: now } = get();
    if (!fixed && now?.key === card.key) set({ card: { ...now, event: { ...now.event, ...part } } });
  };
  const reveal = (part: string): void => setShown([...shown, part]);
  const has = (part: keyof CalEvent): boolean => shown.includes(part) || Boolean(Array.isArray(event[part]) ? event[part].length : event[part]);
  const mails = Boolean(event.guests?.some((guest) => !guest.self)) && list?.provider === "google";

  const save = (scope?: Scope): void => {
    if (!before) void addEvent(event, mails && mail);
    else if (same) set({ card: null });
    // Only a whole series can move to another calendar.
    else if ("calendar" in changed) void saveEvent(before, event, "all", mails && mail);
    else if (repeats(before) && !scope) setMode("save");
    else void saveEvent(before, event, scope, mails && mail);
  };
  const latest = useRef(save);
  latest.current = save;
  const remove = (): void => { if (repeats(before!)) setMode("delete"); else deleteEvent(before!); };
  const close = (how: "outside" | "escape"): void => {
    const empty = !before && !event.title && !event.location && !event.description && !event.guests?.length;
    if (how === "escape" || empty || card.asks || mode === "delete") set({ card: null });
    else save();
  };

  useEffect(() => {
    const press = (key: KeyboardEvent): void => {
      if ((key.key !== "Delete" && key.key !== "Backspace") || !before || fixed || (key.target as Element).closest("input, textarea")) return;
      key.preventDefault();
      remove();
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  });

  const mark = useRef<Element | null>(null);
  const anchor = (): Element | null => {
    const own = [...document.querySelectorAll(`[data-key="${CSS.escape(card.key)}"]`)].find((block) => !block.closest("[aria-hidden=true]"));
    mark.current = own ?? mark.current;
    return own ?? document.querySelector(".board");
  };

  return (
    <Popover anchor={anchor} sides={["right", "left", "bottom", "top"]} gap={10} onClose={close} className="event-card" follow={`${event.start} ${event.end} ${mode}`}>
      {mode ? (
        <ScopeChoice
          verb={mode === "save" ? t("What should change?") : t("What should be deleted?")} danger={mode === "delete"}
          // The calendar online of a listed series can't change just the rest of it, and how it repeats isn't up to one of it.
          scopes={before?.series ? ["this", "all"] : mode === "save" && "repeat" in changed ? ["following", "all"] : ["this", "following", "all"]}
          onPick={(scope) => { if (mode === "save") save(scope); else deleteEvent(before!, scope); }}
          onBack={() => { if (card.asks) set({ card: null }); else setMode(""); }}
        />
      ) : (
        <div className={cx("sheet-body", fixed && "fixed")} onKeyDown={(key) => { if (key.key === "Enter" && (key.ctrlKey || key.metaKey)) { settleTyping(); latest.current(); } }}>
          <header>
            <Look event={event} onChange={change} fixed={fixed} />
            <Growing
              className="title" value={event.title} placeholder={t("New event")} onChange={(title) => change({ title })} focus={!before} onEnter={() => save()}
            />
          </header>

          <When event={event} onChange={change} fixed={fixed} />
          {(has("repeat") || event.series) && (
            <Row icon="repeat">
              {event.series ? <span className="plain">{t("Repeats")}</span> : <Repeat event={event} onChange={change} start={times(event).first} open={shown.includes("repeat")} />}
            </Row>
          )}
          {event.join && <Row><JoinButton event={event} /></Row>}
          {has("location") && <Row icon="pin"><Growing value={event.location ?? ""} placeholder={t("Place")} onChange={(location) => change({ location })} focus={shown.includes("location")} /></Row>}
          {has("url") && event.url !== event.join && (
            <Row icon="link">
              <Growing value={event.url ?? ""} placeholder="https://" onChange={(url) => change({ url })} focus={shown.includes("url")} />
              {/^https?:/.test(event.url ?? "") && <Tool icon="arrow" label={t("Open")} size={14} onClick={() => openUrl(event.url!)} />}
            </Row>
          )}
          {has("guests") && <Row icon="people"><Guests event={event} onChange={change} open={shown.includes("guests")} provider={list?.provider} /></Row>}
          {has("description") && <Row icon="text"><Growing value={event.description ?? ""} placeholder={t("Notes")} onChange={(description) => change({ description })} focus={shown.includes("description")} lines /></Row>}
          {has("reminders") && <Row icon="bell"><Reminders event={event} onChange={change} /></Row>}
          {before && <Spaces id={event.id} task={false} />}
          {before && <Around event={event} open={shown.includes("around")} />}

          <footer>
            {!fixed && (
              <>
                {!has("location") && <Tool icon="pin" label={t("Place")} onClick={() => reveal("location")} />}
                {!has("guests") && <Tool icon="people" label={t("Guests")} onClick={() => reveal("guests")} />}
                {!has("url") && !event.join && <Tool icon="link" label={t("Link")} onClick={() => reveal("url")} />}
                {!has("description") && <Tool icon="text" label={t("Notes")} onClick={() => reveal("description")} />}
                {!has("reminders") && <Tool icon="bell" label={t("Reminder")} onClick={() => change({ reminders: [whole ? 900 : 10] })} />}
                {!has("repeat") && !event.series && <Tool icon="repeat" label={t("Repeat")} onClick={() => reveal("repeat")} />}
              </>
            )}
            {before && <AddToSpace id={event.id} task={false} className="tool" />}
            <span className="gap" />
            {before && same && (
              <>
                <Tool icon="spark" label={t("Ask Yu about this")} onClick={() => { set({ card: null }); openYu(true, before); }} />
                <Menu label={t("More")} className="tool" end items={() => more(before, fixed, () => reveal("around"), remove)}><Icon name="more" /></Menu>
              </>
            )}
            {(!before || !same) && (
              <motion.button type="button" className="primary" initial={{ opacity: 0, scale: 0.9 }} animate={{ opacity: 1, scale: 1 }} transition={soft} onClick={() => save()}>
                {before ? t("Save") : t("Add")}
              </motion.button>
            )}
          </footer>
          {mails && (!before || !same) && (
            <label className="mail">{t("Email the guests")}<Switch on={mail} onChange={setMail} label={t("Email the guests")} /></label>
          )}
        </div>
      )}
    </Popover>
  );
}

const openUrl = (url: string): void => {
  if (frame()) void frame()!.call("open", { url });
  else window.open(url, "_blank", "noopener");
};

function more(event: CalEvent, fixed: boolean, around: () => void, remove: () => void): (Choice | "line")[] {
  const { id: _, occurrence: __, series: ___, ...rest } = event;
  const letters = (event.guests ?? []).filter((guest) => !guest.self).map((guest) => guest.email);
  return [
    { label: t("Meeting note"), icon: "note", run: () => void openNote(event) },
    { label: t("Related notes and mail"), icon: "search", run: around },
    ...(letters.length ? [{ label: t("Write to the guests"), icon: "mail" as const, run: () => openUrl(`mailto:${letters.join(",")}?subject=${encodeURIComponent(event.title)}`) }] : []),
    { label: t("Duplicate"), icon: "copy", run: () => draftEvent(event.start, event.end, { ...rest, ...(fixed && { calendar: get().settings.calendar }), repeat: "", guests: [] }) },
    ...(fixed ? [] : ["line" as const, { label: t("Delete"), icon: "trash" as const, danger: true, run: remove }]),
  ];
}

async function openNote(event: CalEvent): Promise<void> {
  try {
    const { note } = await call<{ note: string }>("note", { id: event.id, occurrence: event.occurrence });
    if (frame()) await frame()!.call("launch", { app: "com.yuos.Notes", uri: `app://yuos-notes/note?id=${note}` });
    else say(t("The note is in Notes"));
  } catch (error) {
    fail(error);
  }
}

function Row({ icon, children }: { icon?: IconName; children: ReactNode }) {
  return (
    <motion.div className="line" initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} transition={{ duration: 0.24, ease }}>
      <span className="mark">{icon && <Icon name={icon} />}</span>
      <div className="what">{children}</div>
    </motion.div>
  );
}

/** A text field that is as tall as what is in it. */
export function Growing({ value, onChange, placeholder, className, focus, onEnter, lines }: {
  value: string; onChange: (value: string) => void; placeholder: string; className?: string; focus?: boolean; onEnter?: () => void;
  /** Enter starts a new line. */
  lines?: boolean;
}) {
  const box = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    if (!box.current) return;
    box.current.style.height = "0";
    box.current.style.height = `${box.current.scrollHeight}px`;
  }, [value]);
  useEffect(() => {
    if (!focus) return;
    const timer = setTimeout(() => box.current?.focus({ preventScroll: true }), 60);
    return () => clearTimeout(timer);
  }, []);
  return (
    <textarea
      ref={box} rows={1} value={value} placeholder={placeholder} className={cx("growing", className)} spellCheck={false}
      onChange={(event) => onChange(lines ? event.target.value : event.target.value.replaceAll("\n", " "))}
      onKeyDown={(event) => {
        if (event.key !== "Enter" || lines || event.nativeEvent.isComposing) return;
        event.preventDefault();
        if (!event.ctrlKey && !event.metaKey) onEnter?.();
      }}
    />
  );
}

/** The colour of an event, and the calendar it is in. */
function Look({ event, onChange, fixed }: { event: CalEvent; onChange: (part: Partial<CalEvent>) => void; fixed: boolean }) {
  const lists = useStore((state) => state.lists);
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const own = lists.find((list) => list.id === event.calendar);
  return (
    <>
      <button ref={button} type="button" className="look" disabled={fixed} aria-label={own?.name} title={own?.name} style={{ "--c": event.color || own?.color } as never} onClick={() => setOpen(!open)}><i /></button>
      <AnimatePresence>
        {open && (
          <Popover anchor={() => button.current} onClose={() => setOpen(false)} className="menu">
            <Palette value={event.color ?? ""} onPick={(color) => onChange({ color })} />
            <Choices onDone={() => setOpen(false)} items={lists.filter((list) => list.writable && (!event.series || list === own)).map((list) => ({
              label: list.name, color: list.color, on: list.id === event.calendar, run: () => onChange({ calendar: list.id }),
            }))} />
          </Popover>
        )}
      </AnimatePresence>
    </>
  );
}

export function Palette({ value, onPick, always }: { value: string; onPick: (color: string) => void; always?: boolean }) {
  return (
    <div className="palette">
      {COLORS.map((color) => (
        <button key={color} type="button" aria-label={color} className={cx(value === color && "on")} style={{ "--c": color } as never} onClick={() => onPick(value === color && !always ? "" : color)} />
      ))}
    </div>
  );
}

function When({ event, onChange, fixed }: { event: CalEvent; onChange: (part: Partial<CalEvent>) => void; fixed: boolean }) {
  const { first, last, from, to } = times(event);
  const whole = isWhole(event);
  const put = (next: { first?: Day; last?: Day; from?: number; to?: number }): void => {
    const [a, b, c, d] = [next.first ?? first, next.last ?? last, next.from ?? from, next.to ?? to];
    if (whole) {
      // Another first day takes the last one along.
      const end = next.first !== undefined ? a + (last - first) : Math.max(a, b);
      onChange({ start: isoDay(a), end: isoDay(end + 1) });
      return;
    }
    const long = new Date(event.end).getTime() - new Date(event.start).getTime();
    const start = at(a, c);
    let end = next.first !== undefined || next.from !== undefined ? new Date(start.getTime() + long) : at(b, d);
    if (end <= start) end = next.last !== undefined ? new Date(start.getTime() + 36e5) : at(a + 1, d);
    onChange({ start: stamp(start), end: stamp(end) });
  };
  const toggle = (on: boolean): void => {
    // One that ends at midnight isn't on the next day.
    const until = last > first && to === 0 ? last - 1 : last;
    onChange(withTimes(event, { whole: on, start: at(first, on ? 0 : 540), end: on ? at(until + 1) : at(last, 600) }));
  };
  const zone = event.timezone && !whole && event.timezone !== get().settings.timezone;
  return (
    <Row icon="clock">
      <div className="when-row">
        <DateField day={first} onPick={(day) => put({ first: day })} fixed={fixed} />
        {!whole && <TimeField minutes={from} onPick={(minutes) => put({ from: minutes })} fixed={fixed} />}
        {!whole && <span className="dash">–</span>}
        {!whole && <TimeField minutes={to} after={last === first ? from : undefined} onPick={(minutes) => put({ to: minutes })} fixed={fixed} />}
        {(last > first || whole) && <>{whole && <span className="dash">–</span>}<DateField day={last} least={first} onPick={(day) => put({ last: day })} fixed={fixed} /></>}
        <span className="gap" />
        {!fixed && <button type="button" className={cx("chip", whole && "on")} aria-pressed={whole} onClick={() => toggle(!whole)}>{t("All day")}</button>}
      </div>
      {zone && (
        <small className="zone"><Icon name="globe" size={12} />{new Intl.DateTimeFormat(document.documentElement.lang, { timeZone: event.timezone, hour: "numeric", minute: "2-digit", weekday: "short", timeZoneName: "short" }).format(new Date(event.start))}</small>
      )}
    </Row>
  );
}

export function DateField({ day, least, onPick, fixed, children }: { day: Day; least?: Day; onPick: (day: Day) => void; fixed?: boolean; children?: ReactNode }) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  return (
    <>
      <button ref={button} type="button" className={cx("field", open && "on")} disabled={fixed} onClick={() => setOpen(!open)}>{children ?? shortDay(day)}</button>
      <AnimatePresence>
        {open && (
          <Popover anchor={() => button.current} onClose={() => setOpen(false)} className="menu date">
            <MiniMonth day={day} onPick={(picked) => { setOpen(false); onPick(Math.max(picked, least ?? picked)); }} />
          </Popover>
        )}
      </AnimatePresence>
    </>
  );
}

/** How many digits wide a text is. */
const wide = (text: string): number => [...text].reduce((sum, letter) => sum + (letter > "\u2e80" ? 1.7 : /[ :]/.test(letter) ? 0.5 : 1), 0);

/** A time to type, or to pick from the list. `after` makes the list start there, and say how long that is. */
export function TimeField({ minutes, after, onPick, fixed }: { minutes: number; after?: number; onPick: (minutes: number) => void; fixed?: boolean }) {
  const [text, setText] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const shown = (minutes: number): string => briefTime(at(0, minutes));
  const first = after === undefined ? 0 : after + 15;
  const choices = Array.from({ length: Math.ceil((1440 - (after === undefined ? 0 : 15)) / 15) }, (_, index) => first + index * 15).filter((choice) => choice < (after === undefined ? 1440 : after + 12 * 60));
  const settle = (): void => {
    const read = text === null ? null : parseTime(text);
    setText(null);
    setOpen(false);
    if (read !== null && read !== minutes) onPick(read);
  };
  useEffect(() => { if (open) list.current?.querySelector(".on")?.scrollIntoView({ block: "center" }); }, [open]);
  return (
    <>
      <input
        ref={box} className={cx("field time", open && "on")} value={text ?? shown(minutes)} disabled={fixed} spellCheck={false} style={{ width: `calc(${wide(text ?? shown(minutes))}ch + 6px)` }}
        onFocus={() => { setOpen(true); setTimeout(() => box.current?.select(), 0); }} onChange={(event) => setText(event.target.value)}
        onBlur={settle} onKeyDown={(event) => {
          if (event.key === "Enter") { event.preventDefault(); event.stopPropagation(); box.current?.blur(); }
          if (event.key === "ArrowDown" || event.key === "ArrowUp") { event.preventDefault(); onPick((minutes + (event.key === "ArrowUp" ? 15 : -15) + 1440) % 1440); setText(null); }
        }}
      />
      <AnimatePresence>
        {open && !fixed && (
          <Popover anchor={() => box.current} onClose={() => box.current?.blur()} className="menu times">
            <div ref={list}>
              {choices.map((choice) => (
                <button key={choice} type="button" className={cx(choice % 1440 === minutes && "on")} onPointerDown={(event) => { event.preventDefault(); setText(null); setOpen(false); onPick(choice % 1440); box.current?.blur(); }}>
                  {shown(choice % 1440)}{after !== undefined && <small>{duration(choice - after)}</small>}
                </button>
              ))}
            </div>
          </Popover>
        )}
      </AnimatePresence>
    </>
  );
}

export function duration(minutes: number): string {
  if (minutes < 60) return t("{count} min", { count: minutes });
  if (minutes % 30 === 0) return t("{count} h", { count: minutes / 60 });
  return t("{hours} h {minutes} min", { hours: Math.floor(minutes / 60), minutes: minutes % 60 });
}

function Repeat({ event, onChange, start, open: begin }: { event: CalEvent; onChange: (part: Partial<CalEvent>) => void; start: Day; open: boolean }) {
  const [open, setOpen] = useState(begin && !event.repeat);
  const button = useRef<HTMLButtonElement>(null);
  const rule = event.repeat ? readRule(event.repeat) : null;
  const write = (next: Rule | null): void => onChange({ repeat: next ? writeRule(next, !isWhole(event)) : "" });
  const base: Rule = { freq: "WEEKLY", interval: 1, days: [], nth: null, until: null, count: null };
  const choose = (freq: Rule["freq"] | "NEVER"): void => write(freq === "NEVER" ? null : { ...base, freq, interval: 1, until: rule?.until ?? null, count: rule?.count ?? null, days: freq === "WEEKLY" ? [weekday(start)] : [] });
  const unit = rule?.interval === 1
    ? { DAILY: t("day"), WEEKLY: t("week"), MONTHLY: t("month"), YEARLY: t("year") }
    : { DAILY: t("days"), WEEKLY: t("weeks"), MONTHLY: t("months"), YEARLY: t("years") };
  return (
    <>
      <button ref={button} type="button" className={cx("field", open && "on")} onClick={() => setOpen(!open)}>{event.repeat ? sayRule(event.repeat, start) : t("Never")}</button>
      <AnimatePresence>
        {open && (
          <Popover anchor={() => button.current} onClose={() => setOpen(false)} className="menu repeat">
            <Pills small value={rule?.freq ?? "NEVER"} onChange={choose} items={[
              { value: "NEVER", label: t("Never") }, { value: "DAILY", label: t("Day") }, { value: "WEEKLY", label: t("Week") }, { value: "MONTHLY", label: t("Month") }, { value: "YEARLY", label: t("Year") },
            ]} />
            {rule && (
              <motion.div className="repeat-more" initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} transition={{ duration: 0.22, ease }}>
                <div className="stepper">
                  <span>{t("Every")}</span>
                  <Tool icon="min" label={t("Decrease")} size={13} disabled={rule.interval < 2} onClick={() => write({ ...rule, interval: rule.interval - 1 })} />
                  <b>{rule.interval}</b>
                  <Tool icon="plus" label={t("Increase")} size={13} onClick={() => write({ ...rule, interval: rule.interval + 1 })} />
                  <span>{unit[rule.freq]}</span>
                </div>
                {rule.freq === "WEEKLY" && (
                  <div className="weekdays-row">
                    {Array.from({ length: 7 }, (_, index) => (index + firstWeekday()) % 7).map((day) => {
                      const on = rule.days.includes(day);
                      return (
                        <button key={day} type="button" className={cx(on && "on")} aria-pressed={on} onClick={() => {
                          const days = on ? rule.days.filter((other) => other !== day) : [...rule.days, day];
                          if (days.length) write({ ...rule, days });
                        }}>{weekdayName(day, "narrow")}</button>
                      );
                    })}
                  </div>
                )}
                {rule.freq === "MONTHLY" && (
                  <Pills small value={rule.nth ? "nth" : "day"} onChange={(value) => write({ ...rule, ...(value === "nth" ? { nth: nthOf(start), days: [weekday(start)] } : { nth: null, days: [] }) })} items={[
                    { value: "day", label: t("day {day}", { day: new Date(start * 864e5).getUTCDate() }) },
                    { value: "nth", label: t("the {nth} {day}", { nth: nthName(rule.nth ?? nthOf(start)), day: weekdayName(weekday(start), "long") }) },
                  ]} />
                )}
                <div className="until">
                  <Pills small value={rule.count ? "count" : rule.until ? "until" : "ever"} onChange={(value) => write({ ...rule, count: value === "count" ? 10 : null, until: value === "until" ? isoDay(start + 90) : null })} items={[
                    { value: "ever", label: t("For ever") }, { value: "until", label: t("Until") }, { value: "count", label: t("Times") },
                  ]} />
                  {rule.until && <DateField day={parseDay(rule.until)} least={start} onPick={(day) => write({ ...rule, until: isoDay(day) })} />}
                  {rule.count && <input className="field number" type="number" min={1} max={999} value={rule.count} onChange={(event) => write({ ...rule, count: Math.max(1, Number(event.target.value) || 1) })} />}
                </div>
              </motion.div>
            )}
          </Popover>
        )}
      </AnimatePresence>
    </>
  );
}

function reminderText(minutes: number, whole: boolean): string {
  if (whole) {
    const days = Math.ceil(minutes / 1440);
    const time = formatTime(at(0, (((-minutes % 1440) + 1440) % 1440)));
    if (days <= 0) return t("On the day, {time}", { time });
    return days === 1 ? t("The day before, {time}", { time }) : t("{count} days before, {time}", { count: days, time });
  }
  if (minutes === 0) return t("At the start");
  if (minutes < 60) return t("{count} min before", { count: minutes });
  if (minutes < 1440) return t("{count} h before", { count: Math.round(minutes / 6) / 10 });
  return minutes < 2880 ? t("The day before") : t("{count} days before", { count: Math.round(minutes / 1440) });
}

export function Reminders({ event, onChange }: { event: Pick<CalEvent, "reminders" | "start">; onChange: (part: { reminders: number[] }) => void }) {
  const whole = event.start.length === 10;
  const own = event.reminders ?? [];
  const usual = whole ? [-540, 900, 2340, 9540] : [0, 5, 10, 15, 30, 60, 120, 1440];
  return (
    <div className="chips">
      {own.map((minutes) => (
        <button key={minutes} type="button" className="chip off" title={t("Remove")} onClick={() => onChange({ reminders: own.filter((other) => other !== minutes) })}>
          {reminderText(minutes, whole)}<Icon name="close" size={11} />
        </button>
      ))}
      <Menu label={t("Reminder")} className="chip add" items={() => usual.filter((minutes) => !own.includes(minutes)).map((minutes) => ({
        label: reminderText(minutes, whole), run: () => onChange({ reminders: [...own, minutes].sort((a, b) => a - b) }),
      }))}><Icon name="plus" size={12} /></Menu>
    </div>
  );
}

function Guests({ event, onChange, open, provider }: { event: CalEvent; onChange: (part: Partial<CalEvent>) => void; open: boolean; provider?: string }) {
  const [text, setText] = useState("");
  const [all, setAll] = useState(open);
  const guests = event.guests ?? [];
  const me = guests.find((guest) => guest.self);
  const yes = guests.filter((guest) => guest.response === "accepted").length;
  const add = (): void => {
    const found = [...text.matchAll(/(?:"?([^"<,;]*?)"?\s*<)?([^\s<>,;]+@[^\s<>,;]+)>?/g)].map(([, name, email]): Guest => ({ email, name: name?.trim() || undefined, response: "" }));
    setText("");
    if (found.length) onChange({ guests: [...guests, ...found.filter((one) => !guests.some((guest) => guest.email.toLowerCase() === one.email.toLowerCase()))] });
  };
  return (
    <div className="guests">
      {guests.length > 0 && (
        <button type="button" className="faces" aria-expanded={all} onClick={() => setAll(!all)}>
          {guests.slice(0, 7).map((guest, index) => (
            <motion.span key={guest.email} initial={{ opacity: 0, x: -8 }} animate={{ opacity: 1, x: 0 }} transition={{ ...soft, delay: index * 0.03 }}><Avatar guest={guest} /></motion.span>
          ))}
          <small>{t("{yes} of {count} coming", { yes, count: guests.length })}</small>
        </button>
      )}
      <AnimatePresence initial={false}>
        {all && (
          <motion.div initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={{ duration: 0.24, ease }} className="people">
            {guests.map((guest) => (
              <div key={guest.email}>
                <Avatar guest={guest} size={22} /><span>{guest.name || guest.email}{guest.name && <small>{guest.email}</small>}</span>
                {!guest.organizer && !guest.self && <Tool icon="close" label={t("Remove")} size={12} onClick={() => onChange({ guests: guests.filter((other) => other !== guest) })} />}
              </div>
            ))}
            <input
              className="invite" value={text} placeholder={t("Email address")} autoFocus={open} spellCheck={false} onChange={(event) => setText(event.target.value)} onBlur={add}
              onKeyDown={(event) => { if (event.key === "Enter" || event.key === ",") { event.preventDefault(); event.stopPropagation(); add(); } }}
            />
          </motion.div>
        )}
      </AnimatePresence>
      {me && !me.organizer && provider && (
        <Pills small value={event.response === "unanswered" ? undefined : event.response} onChange={(response) => {
          set({ card: null });
          void respond(event, response);
        }} items={[{ value: "accepted", label: t("Yes") }, { value: "tentative", label: t("Maybe") }, { value: "declined", label: t("No") }]} />
      )}
    </div>
  );
}

/** The Workspaces it is in. */
export function Spaces({ id, task }: { id: string; task: boolean }) {
  const own = useStore((state) => state.spaces).filter((space) => (task ? space.tasks : space.events).includes(id));
  if (!own.length) return null;
  return (
    <Row icon="space">
      <div className="chips">
        {own.map((space) => (
          <button key={space.id} type="button" className="chip off" title={t("Remove")} onClick={() => void setSpace(id, task, space.id, false)}>{space.name}<Icon name="close" size={11} /></button>
        ))}
      </div>
    </Row>
  );
}

export function AddToSpace({ id, task, className }: { id: string; task: boolean; className: string }) {
  const spaces = useStore((state) => state.spaces).filter((space) => !(task ? space.tasks : space.events).includes(id));
  if (!spaces.length) return null;
  return (
    <Menu label={t("Add to a Workspace")} className={className} items={() => spaces.map((space) => ({ label: space.name, icon: "space", run: () => void setSpace(id, task, space.id, true) }))}>
      <Icon name="space" size={task ? 14 : 16} />
    </Menu>
  );
}

interface Around {
  notes: { id: string; title: string; snippet: string }[];
  mails: { id: string; subject: string; from: string; object: string }[];
}

/** Notes and mail about it, once someone asks for them. */
function Around({ event, open }: { event: CalEvent; open: boolean }) {
  const [found, setFound] = useState<Around | string | null>(null);
  useEffect(() => {
    if (open) call<Around>("related", { id: event.id }).then(setFound, (error) => setFound(message(error)));
  }, [open]);
  const note = event.links?.find((link) => link.startsWith("app://yuos-notes/"));
  const launch = (app: string, uri: string): void => void frame()?.call("launch", { app, uri }).catch(fail);
  const nothing = found && typeof found !== "string" && !found.notes.length && !found.mails.length;
  return (
    <>
      {note && <Row icon="note"><button type="button" className="field" onClick={() => void openNote(event)}>{t("Meeting note")}</button></Row>}
      {open && (
        <Row icon="search">
          {!found && <span className="shimmer">{t("Looking in Notes and Mail…")}</span>}
          {typeof found === "string" && <span className="plain">{found}</span>}
          {nothing && <span className="plain">{t("Nothing found")}</span>}
          {found && typeof found !== "string" && (
            <div className="around">
              {found.notes.map((note) => <button key={note.id} type="button" disabled={!frame()} onClick={() => launch("com.yuos.Notes", `app://yuos-notes/note?id=${note.id}`)}><Icon name="note" size={14} /><span>{note.title || note.snippet}</span></button>)}
              {found.mails.map((mail) => <button key={mail.id} type="button" disabled={!frame()} onClick={() => launch("com.yuos.Mail", mail.object)}><Icon name="mail" size={14} /><span>{mail.subject}<small>{mail.from}</small></span></button>)}
            </div>
          )}
        </Row>
      )}
    </>
  );
}
