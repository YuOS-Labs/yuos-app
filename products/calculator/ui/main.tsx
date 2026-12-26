/** Calculator: a tape of what was worked out, a line to write on, and keys. */

import { Appear, Controls, Menu, Pills, call, cx, ease, frame, grip, keep, language, menuAt, message, say, snap, soft, start, t } from "@yuos/ui";
import { ArrowDownUp, ChevronDown, Copy, Delete, Pencil, Trash2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import "./style.css";

interface Entry {
  id: number;
  expression: string;
  result: string;
}

type Mode = "basic" | "scientific" | "convert";

const MODES: { value: Mode; label: string }[] = [{ value: "basic", label: "Basic" }, { value: "scientific", label: "Scientific" }, { value: "convert", label: "Convert" }];

const work = (expression: string): Promise<{ result: string; exact: boolean }> => call("calculator.calculate", { expression });

/** Thousands are set apart, in the number only. */
const spaced = (result: string): string => result.replace(/^-?\d{4,}/, (whole) => whole.replace(/\B(?=(\d{3})+$)/g, ","));

/** The digits of a result, each of which rolls in when it changes. */
function Digits({ text }: { text: string }) {
  return (
    <span className="digits">
      <AnimatePresence mode="popLayout" initial={false}>
        {[...text].map((digit, index) => (
          <motion.span
            key={`${text.length - index}${digit}`} layout="position" initial={{ y: "55%", opacity: 0, filter: "blur(3px)" }} animate={{ y: 0, opacity: 1, filter: "blur(0px)" }}
            exit={{ y: "-55%", opacity: 0, filter: "blur(3px)" }} transition={{ duration: 0.26, ease }}
          >{digit === " " ? "\u00a0" : digit}</motion.span>
        ))}
      </AnimatePresence>
    </span>
  );
}

const BASIC = ["AC", "()", "%", "÷", "7", "8", "9", "×", "4", "5", "6", "−", "1", "2", "3", "+", "0", ".", "⌫", "="];
const MORE = ["sin", "cos", "tan", "ln", "log", "√", "x²", "xʸ", "π", "e", "!", "1/x"];
const WRITES: Record<string, string> = { sin: "sin(", cos: "cos(", tan: "tan(", ln: "ln(", log: "log(", "√": "√(", "x²": "^2", "xʸ": "^", "1/x": "^-1" };
const TYPED: Record<string, string> = { "/": "÷", "*": "×", "-": "−", Enter: "=", Backspace: "⌫", Escape: "AC" };

function Key({ name, pressed, onPress }: { name: string; pressed: boolean; onPress: (name: string) => void }) {
  const kind = name === "=" ? "equals" : "÷×−+".includes(name) ? "way" : /^[\d.]$/.test(name) ? "digit" : "other";
  return (
    <motion.button
      type="button" className={cx("key", kind)} aria-label={name} tabIndex={-1} animate={{ scale: pressed ? 0.9 : 1 }} whileTap={{ scale: 0.9 }} transition={snap}
      onPointerDown={(event) => event.preventDefault()} onClick={() => onPress(name)}
    >{name === "⌫" ? <Delete size={19} strokeWidth={1.6} /> : name}</motion.button>
  );
}

function App() {
  const [mode, setMode] = useState<Mode>(frame()?.layout.mode ?? "basic");
  const change = (mode: Mode): void => { setMode(mode); keep({ mode }); };
  return (
    <div className="app">
      <main className="board">
        <header className="bar" {...grip}>
          <Pills items={MODES.map(({ value, label }) => ({ value, label: t(label) }))} value={mode} onChange={change} />
          <span className="gap" /><Controls />
        </header>
        {mode === "convert" ? <Convert /> : <Sums more={mode === "scientific"} />}
      </main>
    </div>
  );
}

function Sums({ more }: { more: boolean }) {
  const [entries, setEntries] = useState<Entry[]>([]);
  const [line, setLine] = useState("");
  const [preview, setPreview] = useState("");
  const [trouble, setTrouble] = useState("");
  /** The line is a result: a digit starts anew, a sign goes on from it. */
  const [done, setDone] = useState(false);
  const [pressed, setPressed] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const tape = useRef<HTMLDivElement>(null);

  useEffect(() => { void call<{ entries: Entry[] }>("calculator.history").then(({ entries }) => setEntries(entries), () => {}); }, []);
  useEffect(() => { tape.current?.scrollTo({ top: tape.current.scrollHeight, behavior: "smooth" }); }, [entries, more]);
  useEffect(() => {
    setTrouble("");
    if (done || !/\d/.test(line)) return setPreview("");
    let old = false;
    const timer = setTimeout(() => void work(line).then(({ result }) => { if (!old) setPreview(result === line ? "" : result); }, () => { if (!old) setPreview(""); }), 50);
    return () => { old = true; clearTimeout(timer); };
  }, [line, done]);

  const save = (next: Entry[]): void => {
    setEntries(next);
    if (frame()) void call("history.keep", { entries: next });
  };

  const settle = async (): Promise<void> => {
    if (!line.trim() || done) return;
    try {
      const { result } = await work(line);
      save([...entries, { id: Date.now(), expression: line, result }]);
      setLine(result);
      setDone(true);
    } catch (error) {
      setTrouble(message(error));
    }
  };

  const write = (text: string): void => {
    const own = input.current;
    const [from, to] = done ? [line.length, line.length] : [own?.selectionStart ?? line.length, own?.selectionEnd ?? line.length];
    const goesOn = !done || /^[÷×−+%^!]/.test(text);
    setLine(goesOn ? line.slice(0, from) + text + line.slice(to) : text);
    setDone(false);
    const at = goesOn ? from + text.length : text.length;
    requestAnimationFrame(() => own?.setSelectionRange(at, at));
  };

  const press = (name: string): void => {
    if (name === "=") return void settle();
    if (name === "AC") { setLine(""); setDone(false); return; }
    if (name === "⌫") {
      const own = input.current;
      const to = own?.selectionEnd ?? line.length;
      const from = own && own.selectionStart !== own.selectionEnd ? own.selectionStart! : Math.max(0, to - 1);
      setLine(done ? "" : line.slice(0, from) + line.slice(to));
      setDone(false);
      requestAnimationFrame(() => own?.setSelectionRange(from, from));
      return;
    }
    if (name === "()") {
      const open = line.split("(").length > line.split(")").length;
      return write(open && /[\d)πe%!]$/.test(line) ? ")" : "(");
    }
    write(WRITES[name] ?? name);
  };

  useEffect(() => {
    const down = (event: KeyboardEvent): void => {
      if (event.ctrlKey || event.metaKey || event.altKey) return;
      input.current?.focus();
      const name = TYPED[event.key] ?? event.key;
      if (!BASIC.includes(name) && !(done && /^[a-z(]$/i.test(name))) return;
      setPressed(name);
      setTimeout(() => setPressed(""), 110);
      event.preventDefault();
      press(name);
    };
    addEventListener("keydown", down);
    return () => removeEventListener("keydown", down);
  });

  const copy = (text: string): void => void navigator.clipboard.writeText(text).then(() => say(t("Copied")));
  const shown = done ? spaced(line) : line;

  return (
    <>
      <div className="tape scroll" ref={tape} onContextMenu={(event) => { if (entries.length) menuAt(event, [{ label: t("Clear all"), icon: Trash2, danger: true, run: () => save([]) }]); }}>
        <AnimatePresence initial={false}>
          {entries.map((entry) => (
            <motion.button
              key={entry.id} layout type="button" initial={{ opacity: 0, y: 34, scale: 1.12 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, scale: 0.9 }} transition={soft}
              onClick={() => write(entry.result)}
              onContextMenu={(event) => menuAt(event, [
                { label: t("Copy"), icon: Copy, run: () => copy(entry.result) },
                { label: t("Edit"), icon: Pencil, run: () => { setLine(entry.expression); setDone(false); } },
                "line",
                { label: t("Delete"), icon: Trash2, danger: true, run: () => save(entries.filter(({ id }) => id !== entry.id)) },
              ])}
            ><small>{entry.expression}</small><b>{spaced(entry.result)}</b></motion.button>
          ))}
        </AnimatePresence>
      </div>
      <div className="line" onContextMenu={(event) => menuAt(event, [{ label: t("Copy"), icon: Copy, run: () => copy(preview || line) }])}>
        <div className="writing" style={{ fontSize: Math.max(20, Math.min(46, 560 / Math.max(shown.length, 12))) }}>
          {done && <Digits text={shown} />}
          <input
            ref={input} className={cx(done && "done")} value={done ? "" : line} placeholder={done ? "" : "0"} autoFocus spellCheck={false} aria-label={t("Sum")}
            onChange={(event) => { setLine(event.target.value.replace(/\*/g, "×").replace(/\//g, "÷")); setDone(false); }}
          />
        </div>
        <div className={cx("preview", trouble && "trouble")}>{trouble || <Digits text={spaced(preview)} />}</div>
      </div>
      <div className="keys">
        <AnimatePresence initial={false}>
          {more && (
            <motion.div className="more" initial={{ height: 0, opacity: 0 }} animate={{ height: 88, opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={soft}>
              {MORE.map((name) => <Key key={name} name={name} pressed={pressed === name} onPress={press} />)}
            </motion.div>
          )}
        </AnimatePresence>
        <div className="basic">{BASIC.map((name) => <Key key={name} name={name} pressed={pressed === name} onPress={press} />)}</div>
      </div>
    </>
  );
}

/** What can be turned into what: the word the engine knows, and the word people read. */
const KINDS: Record<string, [string, string][]> = {
  Currency: [["USD", "US dollar"], ["CNY", "Chinese yuan"], ["EUR", "Euro"], ["JPY", "Japanese yen"], ["GBP", "British pound"], ["HKD", "Hong Kong dollar"], ["KRW", "South Korean won"], ["CAD", "Canadian dollar"], ["AUD", "Australian dollar"], ["SGD", "Singapore dollar"], ["CHF", "Swiss franc"], ["INR", "Indian rupee"], ["THB", "Thai baht"]],
  Length: [["m", "Metres"], ["km", "Kilometres"], ["cm", "Centimetres"], ["mm", "Millimetres"], ["inch", "Inches"], ["feet", "Feet"], ["yard", "Yards"], ["mile", "Miles"], ["(500 m)", "Chinese li"]],
  Weight: [["kg", "Kilograms"], ["g", "Grams"], ["(500 g)", "Chinese jin"], ["lb", "Pounds"], ["oz", "Ounces"], ["tonne", "Tonnes"]],
  Temperature: [["celsius", "Celsius"], ["fahrenheit", "Fahrenheit"], ["kelvin", "Kelvin"]],
  Area: [["m^2", "Square metres"], ["km^2", "Square kilometres"], ["feet^2", "Square feet"], ["acre", "Acres"], ["hectare", "Hectares"], ["(2000/3 m^2)", "Chinese mu"]],
  Volume: [["litre", "Litres"], ["ml", "Millilitres"], ["m^3", "Cubic metres"], ["gallon", "US gallons"], ["cup", "US cups"], ["floz", "US fluid ounces"]],
  Speed: [["km/h", "Kilometres per hour"], ["m/s", "Metres per second"], ["mph", "Miles per hour"], ["knot", "Knots"]],
  Data: [["MB", "Megabytes"], ["GB", "Gigabytes"], ["TB", "Terabytes"], ["KB", "Kilobytes"], ["MiB", "Mebibytes"], ["GiB", "Gibibytes"], ["Mbit", "Megabits"]],
  Time: [["minute", "Minutes"], ["second", "Seconds"], ["hour", "Hours"], ["day", "Days"], ["week", "Weeks"], ["year", "Years"]],
};

/** One of a unit; one of our own, like the jin, is a number of another. */
const one = (unit: string): string => (unit.startsWith("(") ? unit : `(1 ${unit})`);

interface Units {
  kind: string;
  from: number;
  to: number;
}

function Convert() {
  const [{ kind, from, to }, setUnits] = useState<Units>(frame()?.layout.convert ?? { kind: "Currency", from: 0, to: 1 });
  const [amount, setAmount] = useState("1");
  const [result, setResult] = useState("");
  const [turned, setTurned] = useState(0);
  const units = KINDS[kind];

  const choose = (next: Units): void => { setUnits(next); keep({ convert: next }); };
  useEffect(() => {
    if (!/\d/.test(amount)) return setResult("");
    let old = false;
    const [a, b] = [units[from][0], units[to][0]];
    void work(kind === "Temperature" ? `${amount} ${a} to ${b}` : `(${amount}) * ${one(a)} / ${one(b)} to 1`).then(({ result }) => {
      const value = Number.parseFloat(result);
      const digits = kind === "Currency" ? { maximumFractionDigits: Math.abs(value) < 1 ? 4 : 2 } : { maximumSignificantDigits: 8 };
      if (!old) setResult(value.toLocaleString(language(), digits));
    }, (error) => { if (!old) { setResult(""); say(message(error)); } });
    return () => { old = true; };
  }, [amount, kind, from, to]);

  const pick = (at: number, set: (at: number) => void) => () => units.map(([, name], index) => ({ label: t(name), on: index === at, run: () => set(index) }));
  const copy = (): void => void navigator.clipboard.writeText(result).then(() => say(t("Copied")));

  return (
    <div className="convert">
      <div className="kinds">
        {Object.keys(KINDS).map((name) => <button key={name} type="button" className={cx("chip", name === kind && "on")} onClick={() => choose({ kind: name, from: 0, to: 1 })}>{t(name)}</button>)}
      </div>
      <Appear key={kind} className="pair">
        <div className="amount">
          <Menu className="unit" label={t("From")} items={pick(from, (index) => choose({ kind, from: index, to: index === to ? from : to }))}>{t(units[from][1])}<ChevronDown size={14} /></Menu>
          <input value={amount} autoFocus inputMode="decimal" aria-label={t("From")} onChange={(event) => setAmount(event.target.value.replace(/[^\d.\-+*/()]/g, ""))} />
        </div>
        <motion.button
          type="button" className="swap" aria-label={t("Swap")} title={t("Swap")} animate={{ rotate: turned * 180 }} whileTap={{ scale: 0.88 }} transition={soft}
          onClick={() => { choose({ kind, from: to, to: from }); setTurned(turned + 1); }}
        ><ArrowDownUp size={16} strokeWidth={1.75} /></motion.button>
        <div className="amount to" onContextMenu={(event) => menuAt(event, [{ label: t("Copy"), icon: Copy, run: copy }])}>
          <Menu className="unit" label={t("To")} items={pick(to, (index) => choose({ kind, from: index === from ? to : from, to: index }))}>{t(units[to][1])}<ChevronDown size={14} /></Menu>
          <output><Digits text={result} /></output>
        </div>
      </Appear>
    </div>
  );
}

start(App);
