/** What the pages of Yu OS Apps are made of. */

import type { LucideIcon } from "lucide-react";
import { Check, Minus, Search as SearchIcon, Square, X } from "lucide-react";
import { AnimatePresence, MotionConfig, type Transition, motion, useMotionTemplate, useMotionValue, useSpring, useTransform } from "motion/react";
import { type CSSProperties, type ReactNode, useEffect, useId, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { createRoot } from "react-dom/client";
import "./kit.css";

// ---- The program behind the page

interface Frame {
  layout: Record<string, any>;
  files: string[];
  url: (name: string, args?: object) => string;
  call: (name: string, args?: object) => Promise<any>;
  on: (what: string, take: (value: any) => void) => void;
}

declare global {
  interface Window {
    YuOsApp: {
      ready: Promise<unknown>;
      language: string;
      localized: (text: string, values?: Record<string, unknown>) => string;
      call: (name: string, args?: object) => Promise<any>;
      /** Only in the App's own window. */
      window?: Frame;
    };
  }
}

export const t = (text: string, values?: Record<string, unknown>): string => window.YuOsApp.localized(text, values);
export const language = (): string => window.YuOsApp.language;
export const frame = (): Frame | undefined => window.YuOsApp.window;
export const call = <T = any,>(name: string, args: object = {}): Promise<T> => window.YuOsApp.call(name, args);
/** Where a picture is: one of the owner's files, or what a call gives back. */
export const fileUrl = (path: string): string => `/file${path.split("/").map(encodeURIComponent).join("/")}`;
export const callUrl = (name: string, args: object): string => frame()?.url(name, args) ?? "";
/** The picture at such a place. The pages of a window can't use `fetch`. */
export const pictureOf = (url: string): Promise<ImageBitmap> => new Promise((resolve, reject) => {
  const request = new XMLHttpRequest();
  request.open("GET", url);
  request.responseType = "blob";
  request.onerror = () => reject(new Error("The picture could not be read."));
  request.onload = () => {
    const answer = request.response as Blob;
    if (answer.type.startsWith("application/json")) void answer.text().then((text) => reject(new Error(JSON.parse(text).error)));
    else createImageBitmap(answer).then(resolve, reject);
  };
  request.send();
});
/** Keeps a few settings of the window for the next time. */
export const keep = (layout: object): void => void frame()?.call("keep", { ...frame()?.layout, ...Object.assign(frame()!.layout, layout) });
export const message = (error: unknown): string => t(error instanceof Error ? error.message : String(error));

export function store<T extends object>(initial: T) {
  let state = initial;
  const heard = new Set<() => void>();
  const listen = (hear: () => void) => { heard.add(hear); return () => { heard.delete(hear); }; };
  return {
    get: (): T => state,
    set: (next: Partial<T>): void => { state = { ...state, ...next }; heard.forEach((hear) => hear()); },
    use: <S,>(pick: (state: T) => S): S => useSyncExternalStore(listen, () => pick(state)),
  };
}

// ---- How things move

/** Quick and firm, for what follows the hand. */
export const snap: Transition = { type: "spring", stiffness: 520, damping: 38 };
/** For what comes and goes. */
export const soft: Transition = { type: "spring", stiffness: 360, damping: 32 };
export const ease = [0.22, 1, 0.36, 1] as const;

export const cx = (...names: (string | false | null | undefined)[]): string => names.filter(Boolean).join(" ");

/** Comes out of a blur, one after the other. */
export function Appear({ index = 0, className, children, style }: { index?: number; className?: string; children: ReactNode; style?: CSSProperties }) {
  return (
    <motion.div
      className={className} style={style} initial={{ opacity: 0, y: 10, filter: "blur(6px)" }} animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
      transition={{ duration: 0.42, ease, delay: Math.min(index, 16) * 0.025 }}
    >{children}</motion.div>
  );
}

/** Text that rolls to its next value, up or down. */
export function Rolling({ text, order }: { text: string; order: number }) {
  const [before, setBefore] = useState({ text, order, way: 1 });
  if (before.text !== text) setBefore({ text, order, way: order >= before.order ? 1 : -1 });
  return (
    <span className="rolling">
      <AnimatePresence mode="popLayout" initial={false} custom={before.way}>
        <motion.span
          key={text} custom={before.way}
          variants={{
            from: (way: number) => ({ y: `${way * 70}%`, opacity: 0, filter: "blur(4px)" }),
            here: { y: 0, opacity: 1, filter: "blur(0px)" },
            to: (way: number) => ({ y: `${way * -70}%`, opacity: 0, filter: "blur(4px)" }),
          }}
          initial="from" animate="here" exit="to" transition={{ duration: 0.38, ease }}
        >{text}</motion.span>
      </AnimatePresence>
    </span>
  );
}

/** A number that counts to its next value. */
export function Count({ value, show = (now) => String(Math.round(now)) }: { value: number; show?: (now: number) => string }) {
  const spring = useSpring(0, { stiffness: 140, damping: 24 });
  const shown = useTransform(spring, show);
  useEffect(() => { spring.set(value); }, [value]);
  return <motion.span className="count">{shown}</motion.span>;
}

/** Letters that light up one after the other while something is on its way. */
export const Shimmer = ({ text }: { text: string }) => <span className="shimmer">{text}</span>;

/** A light that runs around the edge. */
export const Beam = () => <span className="beam" aria-hidden />;

/** A card with a light under its edge that follows the pointer. */
export function Glow({ className, children, onClick, onContextMenu, label, on }: {
  className?: string; children: ReactNode; onClick?: () => void; onContextMenu?: (event: React.MouseEvent) => void; label?: string; on?: boolean;
}) {
  const [x, y] = [useMotionValue(-200), useMotionValue(-200)];
  const light = useMotionTemplate`radial-gradient(160px circle at ${x}px ${y}px, color-mix(in oklab, var(--ink) 34%, transparent), transparent 70%)`;
  return (
    <motion.button
      type="button" className={cx("glow", on && "on", className)} aria-label={label} onClick={onClick} onContextMenu={onContextMenu} whileTap={{ scale: 0.985 }}
      onPointerMove={(event) => { const box = event.currentTarget.getBoundingClientRect(); x.set(event.clientX - box.left); y.set(event.clientY - box.top); }}
      onPointerLeave={() => { x.set(-200); y.set(-200); }}
    >
      <motion.i style={{ background: light }} aria-hidden />
      {children}
    </motion.button>
  );
}

// ---- The window

/** Lets a bar move the window. */
const handle = "button, input, textarea, [role=slider]";
export const grip = {
  onPointerDown: (event: React.PointerEvent): void => {
    if (event.button === 0 && !(event.target as Element).closest(handle)) void frame()?.call("frame.move");
  },
  onDoubleClick: (event: React.MouseEvent): void => {
    if (!(event.target as Element).closest(handle)) void frame()?.call("frame.maximize");
  },
};

export function Controls() {
  if (!frame()) return null;
  const act = (action: string) => (): void => void frame()?.call(`frame.${action}`);
  return (
    <span className="controls">
      <Tool icon={Minus} label={t("Minimize")} onClick={act("minimize")} />
      <Tool icon={Square} label={t("Maximize")} onClick={act("maximize")} size={12} />
      <Tool icon={X} label={t("Close")} onClick={act("close")} />
    </span>
  );
}

/** The bar at the top of a window: what it shows, then what can be done, then its buttons. */
export function Bar({ title, children }: { title?: ReactNode; children?: ReactNode }) {
  return <header className="bar" {...grip}>{title && <h1>{title}</h1>}{children}<Controls /></header>;
}

export function Tool({ icon: Icon, label, onClick, on, size = 16, disabled, children }: {
  icon?: LucideIcon; label: string; onClick: (event: React.MouseEvent<HTMLButtonElement>) => void; on?: boolean; size?: number; disabled?: boolean; children?: ReactNode;
}) {
  return (
    <button type="button" className={cx("tool", on && "on")} aria-label={label} title={label} aria-pressed={on} disabled={disabled} onClick={onClick}>
      {Icon && <Icon size={size} strokeWidth={1.75} />}{children}
    </button>
  );
}

/** Tabs with one pill that slides to the chosen one. */
export function Pills<T extends string>({ items, value, onChange }: { items: { value: T; label: string }[]; value: T; onChange: (value: T) => void }) {
  const id = useId();
  return (
    <div className="pills" role="tablist">
      {items.map((item) => (
        <button key={item.value} type="button" role="tab" aria-selected={item.value === value} onClick={() => onChange(item.value)}>
          {item.value === value && <motion.i layoutId={id} transition={snap} />}
          <span>{item.label}</span>
        </button>
      ))}
    </div>
  );
}

/** A list at the side; the mark glides to the chosen one. */
export function Side<T extends string>({ items, value, onChange, children, head }: {
  items: { value: T; label: string; icon?: LucideIcon; mark?: ReactNode; count?: ReactNode }[]; value: T; onChange: (value: T) => void; children?: ReactNode; head?: ReactNode;
}) {
  const id = useId();
  return (
    <nav className="side">
      <div className="side-head" {...grip}>{head}</div>
      <div className="side-list">
        {items.map(({ value: own, label, icon: Icon, mark, count }) => (
          <button key={own} type="button" className={cx(own === value && "on")} onClick={() => onChange(own)}>
            {own === value && <motion.i layoutId={id} transition={snap} />}
            {Icon && <Icon size={15} strokeWidth={1.75} />}{mark}<span>{label}</span>{count !== undefined && <small>{count}</small>}
          </button>
        ))}
      </div>
      {children}
    </nav>
  );
}

export function Switch({ on, onChange, label }: { on: boolean; onChange: (on: boolean) => void; label: string }) {
  return (
    <button type="button" role="switch" aria-checked={on} aria-label={label} className={cx("switch", on && "on")} onClick={() => onChange(!on)}>
      <motion.i layout transition={snap} />
    </button>
  );
}

export function Slider({ value, min, max, step = 1, label, onChange }: { value: number; min: number; max: number; step?: number; label: string; onChange: (value: number) => void }) {
  return (
    <input
      type="range" className="slider" aria-label={label} title={label} min={min} max={max} step={step} value={value}
      style={{ "--at": (value - min) / (max - min) } as CSSProperties} onChange={(event) => onChange(event.target.valueAsNumber)}
    />
  );
}

export function Search({ value, onChange, label = t("Search"), autoFocus }: { value: string; onChange: (value: string) => void; label?: string; autoFocus?: boolean }) {
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const press = (event: KeyboardEvent): void => {
      if (!(event.ctrlKey || event.metaKey) || event.key !== "f") return;
      event.preventDefault();
      input.current?.select();
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, []);
  return (
    <label className="search">
      <SearchIcon size={14} strokeWidth={1.75} />
      <input
        ref={input} value={value} placeholder={label} aria-label={label} spellCheck={false} autoFocus={autoFocus} onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => { if (event.key === "Escape") { event.stopPropagation(); onChange(""); event.currentTarget.blur(); } }}
      />
      <AnimatePresence>
        {value && <motion.button type="button" aria-label={t("Clear")} initial={{ scale: 0 }} animate={{ scale: 1 }} exit={{ scale: 0 }} transition={snap} onClick={() => { onChange(""); input.current?.focus(); }}><X size={12} /></motion.button>}
      </AnimatePresence>
    </label>
  );
}

/** What there is to see when there is nothing. */
export function Empty({ icon: Icon, title, children }: { icon: LucideIcon; title: string; children?: ReactNode }) {
  return <Appear className="empty"><Icon size={34} strokeWidth={1.25} /><p>{title}</p>{children}</Appear>;
}

// ---- Things that float

type Anchor = () => Element | { x: number; y: number } | null;

/** A panel beside what it belongs to, wherever there is room. */
export function Popover({ anchor, onClose, className, children, end }: {
  anchor: Anchor; onClose: () => void; className?: string; children: ReactNode; end?: boolean;
}) {
  const panel = useRef<HTMLDivElement>(null);
  const [spot, setSpot] = useState<{ left: number; top: number; origin: string } | null>(null);
  const close = useRef(onClose);
  close.current = onClose;

  useLayoutEffect(() => {
    const [own, from] = [panel.current, anchor()];
    if (!own || !from) return;
    const box = from instanceof Element ? from.getBoundingClientRect() : new DOMRect(from.x, from.y, 0, 0);
    const gap = from instanceof Element ? 6 : 0;
    const below = box.bottom + gap + own.offsetHeight < innerHeight - 8;
    const left = Math.max(8, Math.min(end ? box.right - own.offsetWidth : box.left, innerWidth - own.offsetWidth - 8));
    const top = Math.max(8, below ? box.bottom + gap : box.top - gap - own.offsetHeight);
    setSpot({ left, top, origin: `${box.left + box.width / 2 - left}px ${below ? "0" : "100%"}` });
  }, []);

  useEffect(() => {
    const press = (event: PointerEvent): void => {
      const from = anchor();
      const target = event.target as Element;
      if (!panel.current?.contains(target) && !(from instanceof Element && from.contains(target))) close.current();
    };
    const key = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      close.current();
    };
    addEventListener("pointerdown", press, true);
    addEventListener("keydown", key, true);
    return () => { removeEventListener("pointerdown", press, true); removeEventListener("keydown", key, true); };
  }, []);

  return createPortal(
    <motion.div
      ref={panel} className={cx("popover", className)} role="dialog"
      style={{ left: spot?.left ?? 0, top: spot?.top ?? 0, transformOrigin: spot?.origin, visibility: spot ? "visible" : "hidden" }}
      initial={{ opacity: 0, scale: 0.94 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.98, transition: { duration: 0.12 } }} transition={soft}
    >{children}</motion.div>,
    document.body,
  );
}

export interface Choice {
  label: string;
  icon?: LucideIcon;
  on?: boolean;
  danger?: boolean;
  hint?: string;
  run: () => void;
}

/** A list of choices; the highlight glides between them. */
function Choices({ items, onDone }: { items: (Choice | "line")[]; onDone: () => void }) {
  const [over, setOver] = useState(-1);
  const id = useId();
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => { list.current?.focus({ preventScroll: true }); }, []);
  const move = (by: number): void => {
    let next = over < 0 && by < 0 ? 0 : over;
    do next = (next + by + items.length) % items.length; while (items[next] === "line");
    setOver(next);
  };
  const run = (item?: Choice | "line"): void => {
    if (!item || item === "line") return;
    onDone();
    item.run();
  };
  return (
    <div
      ref={list} className="choices" role="menu" tabIndex={-1} onPointerLeave={() => setOver(-1)}
      onKeyDown={(event) => {
        if (event.key === "ArrowDown") move(1);
        else if (event.key === "ArrowUp") move(-1);
        else if (event.key === "Enter") run(items[over]);
        else return;
        event.preventDefault();
        event.stopPropagation();
      }}
    >
      {items.map((item, index) => (item === "line" ? <hr key={index} /> : (
        <button key={index} type="button" role="menuitem" className={cx(item.danger && "danger")} onPointerEnter={() => setOver(index)} onClick={() => run(item)}>
          {over === index && <motion.i layoutId={id} transition={{ type: "spring", stiffness: 700, damping: 46 }} />}
          {item.icon && <item.icon size={15} strokeWidth={1.75} />}
          <span>{item.label}</span>
          {item.hint && <kbd>{item.hint}</kbd>}
          {item.on && <Check size={14} />}
        </button>
      )))}
    </div>
  );
}

/** A button that opens a menu. */
export function Menu({ items, children, className = "tool", label, end }: {
  items: () => (Choice | "line")[]; children: ReactNode; className?: string; label: string; end?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  return (
    <>
      <button ref={button} type="button" className={cx(className, open && "on")} aria-label={label} title={label} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>{children}</button>
      <AnimatePresence>
        {open && <Popover anchor={() => button.current} end={end} onClose={() => setOpen(false)} className="menu"><Choices items={items()} onDone={() => setOpen(false)} /></Popover>}
      </AnimatePresence>
    </>
  );
}

const floating = store<{
  menu: { at: { x: number; y: number }; items: (Choice | "line")[] } | null;
  toast: { id: number; text: string; undo?: () => void } | null;
  sheet: ReactNode;
}>({ menu: null, toast: null, sheet: null });

/** The menu of a right click. */
export const menuAt = (event: React.MouseEvent, items: (Choice | "line")[]): void => {
  event.preventDefault();
  event.stopPropagation();
  floating.set({ menu: { at: { x: event.clientX, y: event.clientY }, items } });
};

let toasts = 0;
let fading: ReturnType<typeof setTimeout>;
export function say(text: string, undo?: () => void): void {
  clearTimeout(fading);
  floating.set({ toast: { id: ++toasts, text, undo } });
  fading = setTimeout(() => floating.set({ toast: null }), undo ? 6000 : 3200);
}
export const fail = (error: unknown): void => say(message(error));

export const openSheet = (sheet: ReactNode): void => floating.set({ sheet });
export const closeSheet = (): void => floating.set({ sheet: null });

/** Asks before something that can't be undone. */
export function confirm({ title, text, action, run, danger = true }: { title: string; text?: string; action: string; run: () => void; danger?: boolean }): void {
  openSheet(
    <>
      <h2>{title}</h2>
      {text && <p>{text}</p>}
      <footer>
        <button type="button" className="chip" onClick={closeSheet}>{t("Cancel")}</button>
        <button type="button" className={cx("primary", danger && "danger")} autoFocus onClick={() => { closeSheet(); run(); }}>{action}</button>
      </footer>
    </>,
  );
}

function Floating() {
  const { menu, toast, sheet } = floating.use((state) => state);
  const close = (): void => floating.set({ menu: null });
  return (
    <>
      <AnimatePresence>
        {menu && <Popover key={`${menu.at.x},${menu.at.y}`} anchor={() => menu.at} onClose={close} className="menu"><Choices items={menu.items} onDone={close} /></Popover>}
      </AnimatePresence>
      <AnimatePresence>
        {sheet && (
          <motion.div
            className="veil" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}
            onPointerDown={(event) => { if (event.target === event.currentTarget) closeSheet(); }}
            onKeyDown={(event) => { event.stopPropagation(); if (event.key === "Escape") closeSheet(); }}
          >
            <motion.div className="sheet" role="dialog" initial={{ opacity: 0, y: 24, scale: 0.96 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 12, scale: 0.98 }} transition={soft}>{sheet}</motion.div>
          </motion.div>
        )}
      </AnimatePresence>
      <div className="toasts">
        <AnimatePresence mode="popLayout">
          {toast && (
            <motion.div
              key={toast.id} layout className="toast" role="status" initial={{ opacity: 0, y: 24, scale: 0.94, filter: "blur(4px)" }}
              animate={{ opacity: 1, y: 0, scale: 1, filter: "blur(0px)" }} exit={{ opacity: 0, y: 12, scale: 0.96, transition: { duration: 0.16 } }} transition={soft}
            >
              <span>{toast.text}</span>
              {toast.undo && <button type="button" onClick={() => { toast.undo?.(); floating.set({ toast: null }); }}>{t("Undo")}</button>}
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </>
  );
}

/** Puts the App in the page, once the program behind it is there. */
export function start(App: () => ReactNode): void {
  void window.YuOsApp.ready.then(() => {
    createRoot(document.getElementById("root")!).render(<MotionConfig reducedMotion="user"><App /><Floating /></MotionConfig>);
  });
}

/** Sizes as people read them. */
export function bytes(size: number): string {
  const step = size < 1000 ? 0 : Math.min(Math.floor(Math.log10(size) / 3), 5);
  const value = size / 1000 ** step;
  return `${value.toFixed(step && value < 100 ? 1 : 0)} ${["B", "KB", "MB", "GB", "TB", "PB"][step]}`;
}
