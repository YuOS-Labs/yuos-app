/** Logs: the last day as bars, and what was written down below them. */

import { Bar, Empty, Pills, Search, Shimmer, Side, Tool, call, cx, ease, fail, frame, language, menuAt, say, snap, soft, start, t } from "@yuos/ui";
import { ArrowDownToLine, Copy, Filter, ScrollText, Sparkles, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import "./style.css";

interface Entry {
  id: string;
  at: number;
  level: number;
  source: string;
  unit: string;
  pid: string;
  message: string;
  kernel: boolean;
}

interface Day {
  from: number;
  step: number;
  /** Errors and warnings of each half hour. */
  parts: [number, number][];
  sources: [string, number][];
}

/** The same line, written again and again. */
interface Group extends Entry {
  times: number;
}

type Level = "3" | "4" | "7";
const LEVELS: { value: Level; label: string }[] = [{ value: "3", label: "Errors" }, { value: "4", label: "Warnings" }, { value: "7", label: "Everything" }];
const toneOf = (level: number): string => (level <= 3 ? "bad" : level === 4 ? "odd" : "");
const clock = (at: number, seconds = true): string => new Intl.DateTimeFormat(language(), { hour: "2-digit", minute: "2-digit", second: seconds ? "2-digit" : undefined, hourCycle: "h23" }).format(at);
const dayOf = (at: number): string => new Intl.DateTimeFormat(language(), { month: "long", day: "numeric", weekday: "long" }).format(at);

function groupsOf(entries: Entry[]): Group[] {
  const groups: Group[] = [];
  for (const entry of entries) {
    const last = groups[groups.length - 1];
    if (last && last.message === entry.message && last.source === entry.source) last.times += 1;
    else groups.push({ ...entry, times: 1 });
  }
  return groups;
}

function App() {
  const [level, setLevel] = useState<Level>("4");
  const [find, setFind] = useState("");
  const [source, setSource] = useState("");
  const [part, setPart] = useState<number | null>(null);
  const [day, setDay] = useState<Day | null>(null);
  const [entries, setEntries] = useState<Entry[] | null>(null);
  const [live, setLive] = useState(true);
  const [open, setOpen] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const word = useDeferredValue(find.trim());

  const between = day && part !== null ? { from: day.from + part * day.step, to: day.from + (part + 1) * day.step } : {};
  useEffect(() => { void call<Day>("day").then(setDay, fail); void call("follow"); }, []);
  useEffect(() => {
    let old = false;
    const timer = setTimeout(() => void call<Entry[]>("read", { level: Number(level), find: word, source, ...between }).then((entries) => { if (!old) { setEntries(entries); setOpen(""); list.current?.scrollTo(0, 0); } }, (error) => { if (!old) { setEntries([]); fail(error); } }), word ? 220 : 0);
    return () => { old = true; clearTimeout(timer); };
  }, [level, word, source, part]);
  useEffect(() => {
    frame()?.on("lines", (lines: Entry[]) => {
      if (!live || part !== null) return;
      const fits = lines.filter((line) => line.level <= Number(level) && (!source || line.source === source) && (!word || line.message.toLowerCase().includes(word.toLowerCase())));
      if (fits.length) setEntries((entries) => [...fits.reverse(), ...(entries ?? [])].slice(0, 1500));
    });
  }, [live, level, source, word, part]);

  const groups = useMemo(() => groupsOf(entries ?? []), [entries]);
  return (
    <div className="app">
      <Side
        head={t("Logs")} value={source} onChange={setSource}
        items={[{ value: "", label: t("All sources"), icon: ScrollText }, ...(day?.sources ?? []).map(([name, count]) => ({ value: name, label: name, mark: <span className="mark">{name.match(/[a-z\d]/i)?.[0].toUpperCase()}</span>, count }))]}
      />
      <main className="board">
        <Bar>
          <Search value={find} onChange={setFind} />
          <span className="gap" />
          <Pills items={LEVELS.map(({ value, label }) => ({ value, label: t(label) }))} value={level} onChange={setLevel} />
          <Tool icon={ArrowDownToLine} label={t("Show new lines")} on={live} onClick={() => setLive(!live)} />
        </Bar>
        {day && <Bars day={day} part={part} onPart={setPart} />}
        <div className="lines scroll" ref={list}>
          {!entries ? <Empty icon={ScrollText} title=""><Shimmer text={t("One moment…")} /></Empty> : !groups.length ? <Empty icon={ScrollText} title={word || source || part !== null ? t("Nothing found") : t("All is well")} /> : groups.map((group, index) => {
            const newDay = index === 0 || dayOf(groups[index - 1].at) !== dayOf(group.at);
            return (
              <div key={group.id} className="line-box">
                {newDay && <h3>{dayOf(group.at)}</h3>}
                <Line group={group} open={open === group.id} onOpen={() => setOpen(open === group.id ? "" : group.id)} onSource={() => setSource(group.source)} />
              </div>
            );
          })}
        </div>
      </main>
    </div>
  );
}

function Bars({ day, part, onPart }: { day: Day; part: number | null; onPart: (part: number | null) => void }) {
  const [over, setOver] = useState<number | null>(null);
  const most = Math.max(6, ...day.parts.map(([bad, odd]) => bad + odd));
  const at = over ?? part;
  const [bad, odd] = at === null ? day.parts.reduce(([a, b], [c, d]) => [a + c, b + d], [0, 0]) : day.parts[at];
  // Seldom is there more than a few; the root keeps those from vanishing beside a burst.
  const tall = (count: number): number => Math.sqrt(count / most) * 100;
  return (
    <div className="day">
      <p>
        <b>{at === null ? t("Last 24 hours") : `${clock(day.from + at * day.step, false)} – ${clock(day.from + (at + 1) * day.step, false)}`}</b>
        <span className="bad"><i />{t("{count} errors", { count: bad })}</span><span className="odd"><i />{t("{count} warnings", { count: odd })}</span>
        <AnimatePresence>{part !== null && <motion.button type="button" className="chip" initial={{ scale: 0.7, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} exit={{ scale: 0.7, opacity: 0 }} transition={snap} onClick={() => onPart(null)}><X size={12} />{t("All day")}</motion.button>}</AnimatePresence>
      </p>
      <div className="bars" onPointerLeave={() => setOver(null)}>
        {day.parts.map(([bad, odd], index) => (
          <button key={index} type="button" aria-label={clock(day.from + index * day.step, false)} className={cx(at !== null && at !== index && "dim")} onPointerEnter={() => setOver(index)} onClick={() => onPart(part === index ? null : index)}>
            <motion.span initial={{ height: 0 }} animate={{ height: `${Math.max(3, tall(bad + odd))}%` }} transition={{ ...soft, delay: index * 0.008 }}>
              {odd > 0 && <i className="odd" style={{ flex: odd }} />}{bad > 0 && <i className="bad" style={{ flex: bad }} />}
            </motion.span>
          </button>
        ))}
      </div>
    </div>
  );
}

function Line({ group, open, onOpen, onSource }: { group: Group; open: boolean; onOpen: () => void; onSource: () => void }) {
  const copy = (): void => void navigator.clipboard.writeText(`${new Date(group.at).toISOString()} ${group.source}[${group.pid}]: ${group.message}`).then(() => say(t("Copied")));
  const ask = (): void => void frame()?.call("yu", { about: `In Logs, the owner asks about this line that ${group.source} (${group.unit}) wrote ${group.times} times, last at ${new Date(group.at).toISOString()}: ${group.message.slice(0, 1500)}. Explain in plain words what it means, whether it matters, and what to do about it.` }).catch(fail);
  return (
    <div className={cx("line", toneOf(group.level), open && "open")} onContextMenu={(event) => menuAt(event, [{ label: t("Ask Yu"), icon: Sparkles, run: ask }, { label: t("Copy"), icon: Copy, run: copy }, { label: t("Only from {name}", { name: group.source }), icon: Filter, run: onSource }])}>
      <button type="button" aria-expanded={open} onClick={onOpen}>
        <i /><time>{clock(group.at)}</time><b>{group.source}</b><span>{group.message.split("\n")[0]}</span>{group.times > 1 && <em>{group.times}</em>}
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <motion.div className="whole" initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={{ duration: 0.26, ease }}>
            <pre>{group.message}</pre>
            <footer>
              <button type="button" className="primary" onClick={ask}><Sparkles size={13} />{t("Ask Yu")}</button><button type="button" className="chip" onClick={copy}><Copy size={13} />{t("Copy")}</button>
              <span className="gap" /><small>{[group.unit, group.pid].filter(Boolean).join(" · ")}</small>
            </footer>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

start(App);
