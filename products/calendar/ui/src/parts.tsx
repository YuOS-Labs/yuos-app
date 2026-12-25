/** The small pieces everything is made of. */

import {
  AnimatePresence, type MotionValue, type Transition, animate, motion, useMotionValue, useReducedMotion, useSpring, useTransform,
} from "motion/react";
import { type ReactNode, type RefObject, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { createPortal, flushSync } from "react-dom";
import { type Guest, frame, t } from "./api.ts";
import { Icon, type IconName } from "./icons.tsx";

/** Quick and firm, for what follows the hand. */
export const snap: Transition = { type: "spring", stiffness: 520, damping: 38 };
/** For what comes and goes. */
export const soft: Transition = { type: "spring", stiffness: 360, damping: 32 };
export const ease = [0.22, 1, 0.36, 1] as const;

export const cx = (...names: (string | false | null | undefined)[]): string => names.filter(Boolean).join(" ");

export function Tool({ icon, label, onClick, on, size, disabled }: {
  icon: IconName; label: string; onClick: () => void; on?: boolean; size?: number; disabled?: boolean;
}) {
  return (
    <button type="button" className={cx("tool", on && "on")} aria-label={label} title={label} aria-pressed={on} disabled={disabled} onClick={onClick}>
      <Icon name={icon} size={size} />
    </button>
  );
}

/** The buttons of the window, which are at its top right whatever is there. */
export function Controls() {
  const own = frame();
  if (!own) return null;
  const act = (action: string): void => void own.call(`frame.${action}`);
  return (
    <motion.span layoutId="controls" className="controls" transition={soft}>
      <Tool icon="min" label={t("Minimize")} onClick={() => act("minimize")} />
      <Tool icon="max" label={t("Maximize")} onClick={() => act("maximize")} />
      <Tool icon="close" label={t("Close")} onClick={() => act("close")} />
    </motion.span>
  );
}

/** Lets a bar move the window. */
export const grip = {
  onPointerDown: (event: React.PointerEvent): void => {
    if (event.button === 0 && !(event.target as Element).closest("button, input, textarea")) void frame()?.call("frame.move");
  },
  onDoubleClick: (event: React.MouseEvent): void => {
    if (!(event.target as Element).closest("button, input, textarea")) void frame()?.call("frame.maximize");
  },
};

/** Tabs with one pill that slides to the chosen one. */
export function Pills<T extends string>({ items, value, onChange, small }: {
  items: { value: T; label: string }[]; value: T | undefined; onChange: (value: T) => void; small?: boolean;
}) {
  const id = useId();
  return (
    <div className={cx("pills", small && "small")} role="tablist">
      {items.map((item) => (
        <button key={item.value} type="button" role="tab" aria-selected={item.value === value} onClick={() => onChange(item.value)}>
          {item.value === value && <motion.i layoutId={id} className="pill" transition={snap} />}
          <span>{item.label}</span>
        </button>
      ))}
    </div>
  );
}

/** A round tick that draws itself. */
export function Check({ on, color, onChange, square }: {
  on: boolean; color?: string; onChange: (on: boolean) => void; square?: boolean;
}) {
  return (
    <button
      type="button" role="checkbox" aria-checked={on} className={cx("check", on && "on", square && "square")}
      style={color ? { "--c": color } as React.CSSProperties : undefined}
      onClick={(event) => { event.stopPropagation(); onChange(!on); }}
      onPointerDown={(event) => event.stopPropagation()}
    >
      <svg viewBox="0 0 20 20">
        <motion.path
          d="M5.500 10.400l3 3 6-6.600" initial={false} animate={{ pathLength: on ? 1 : 0, opacity: on ? 1 : 0 }}
          transition={{ duration: 0.22, ease }}
        />
      </svg>
      {on && <motion.i className="burst" initial={{ scale: 0.6, opacity: 0.5 }} animate={{ scale: 1.9, opacity: 0 }} transition={{ duration: 0.45, ease }} />}
    </button>
  );
}

export function Switch({ on, onChange, label }: { on: boolean; onChange: (on: boolean) => void; label: string }) {
  return (
    <button type="button" role="switch" aria-checked={on} aria-label={label} className={cx("switch", on && "on")} onClick={() => onChange(!on)}>
      <motion.i layout transition={snap} />
    </button>
  );
}

/** Text that rolls to its next value: the way time moves is the way it rolls. */
export function Rolling({ text, order }: { text: string; order: number }) {
  const [before, setBefore] = useState({ text, order, way: 1 });
  if (before.text !== text) setBefore({ text, order, way: order >= before.order ? 1 : -1 });
  const { way } = before;
  return (
    <span className="rolling">
      <AnimatePresence mode="popLayout" initial={false} custom={way}>
        <motion.span
          key={text} custom={way}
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

const TINTS = ["#4c7dff", "#12a594", "#a855f7", "#f76b15", "#e5484d", "#0091ff", "#30a46c", "#f26d78"];

export function Avatar({ guest, size = 26 }: { guest: Guest; size?: number }) {
  const name = guest.name || guest.email;
  const tint = TINTS[[...guest.email].reduce((sum, letter) => sum + letter.charCodeAt(0), 0) % TINTS.length];
  const letters = /^[\x20-\x7e]+$/.test(name)
    ? name.split(/[\s@.]+/).slice(0, guest.name ? 2 : 1).map((word) => word[0]?.toUpperCase()).join("")
    : name.slice(-1);
  return (
    <span className="avatar" title={guest.name ? `${guest.name} · ${guest.email}` : guest.email} style={{ "--c": tint, width: size, height: size, fontSize: size * 0.4 } as React.CSSProperties}>
      {letters}
      {guest.response && <i className={guest.response}><Icon name={guest.response === "declined" ? "close" : "check"} size={9} /></i>}
    </span>
  );
}

// ---- Things that float

type Side = "right" | "left" | "bottom" | "top";

interface Place {
  left: number;
  top: number;
  side: Side;
}

/** Finds room for a panel beside `box`, on the side it is asked for or the nearest that has it. */
function place(box: DOMRect, width: number, height: number, sides: Side[], gap: number): Place {
  const [w, h, edge] = [innerWidth, innerHeight, 10];
  const clamp = (value: number, room: number): number => Math.max(edge, Math.min(value, room - edge));
  const spots: Record<Side, Place & { fits: boolean }> = {
    right: { side: "right", left: box.right + gap, top: box.top, fits: box.right + gap + width < w - edge },
    left: { side: "left", left: box.left - gap - width, top: box.top, fits: box.left - gap - width > edge },
    bottom: { side: "bottom", left: box.left, top: box.bottom + gap, fits: box.bottom + gap + height < h - edge },
    top: { side: "top", left: box.left, top: box.top - gap - height, fits: box.top - gap - height > edge },
  };
  const spot = sides.map((side) => spots[side]).find((spot) => spot.fits) ?? { ...spots.bottom, left: (w - width) / 2, top: (h - height) / 2 };
  return { side: spot.side, left: clamp(spot.left, w - width), top: clamp(spot.top, h - height) };
}

/** Presses that were for a panel to close, and do nothing else where they land. */
const spent = new WeakSet<Event>();
export const isSpent = (press: React.PointerEvent): boolean => spent.has(press.nativeEvent);

/** Takes in what is still being typed. */
export const settleTyping = (): void => flushSync(() => (document.activeElement as HTMLElement | null)?.blur());

export function Popover({ anchor, sides = ["bottom", "top"], gap = 8, onClose, className, children, end, follow }: {
  /** What it belongs to; where that is may change while it is open. */
  anchor: () => Element | null;
  sides?: Side[];
  gap?: number;
  onClose: (how: "outside" | "escape") => void;
  className?: string;
  children: ReactNode;
  /** Lines up with the far edge of the anchor. */
  end?: boolean;
  /** Changes when the anchor may have moved. */
  follow?: unknown;
}) {
  const panel = useRef<HTMLDivElement>(null);
  const [spot, setSpot] = useState<Place | null>(null);
  const close = useRef(onClose);
  close.current = onClose;

  useLayoutEffect(() => {
    const move = (): void => {
      const [box, own] = [anchor()?.getBoundingClientRect(), panel.current];
      if (!own || !box) return;
      const [width, height] = [own.offsetWidth, own.offsetHeight];
      const next = place(end ? new DOMRect(box.right - width, box.top, width, box.height) : box, width, height, sides, gap);
      setSpot((old) => (old && old.left === next.left && old.top === next.top ? old : next));
    };
    move();
    const sizes = new ResizeObserver(move);
    if (panel.current) sizes.observe(panel.current);
    addEventListener("resize", move);
    addEventListener("scroll", move, true);
    const later = setTimeout(move, 320);
    return () => {
      sizes.disconnect();
      removeEventListener("resize", move);
      removeEventListener("scroll", move, true);
      clearTimeout(later);
    };
  }, [follow]);

  useEffect(() => {
    const press = (event: PointerEvent): void => {
      const target = event.target as Element;
      if (panel.current?.contains(target) || target.closest(".popover, .toast") || anchor()?.contains(target)) return;
      spent.add(event);
      if (panel.current?.contains(document.activeElement)) settleTyping();
      close.current("outside");
    };
    const key = (event: KeyboardEvent): void => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      // Only the one on top closes.
      const open = document.querySelectorAll(".popover");
      if (open[open.length - 1] !== panel.current) return;
      event.preventDefault();
      event.stopPropagation();
      close.current("escape");
    };
    addEventListener("pointerdown", press, true);
    addEventListener("keydown", key, true);
    return () => {
      removeEventListener("pointerdown", press, true);
      removeEventListener("keydown", key, true);
    };
  }, []);

  const away = { right: { x: -8 }, left: { x: 8 }, bottom: { y: -8 }, top: { y: 8 } }[spot?.side ?? "bottom"];
  return createPortal(
    <motion.div
      ref={panel} className={cx("popover", className)} role="dialog"
      style={{ left: spot?.left ?? 0, top: spot?.top ?? 0, visibility: spot ? "visible" : "hidden" }}
      initial={{ opacity: 0, scale: 0.965, ...away }} animate={{ opacity: 1, scale: 1, x: 0, y: 0 }}
      exit={{ opacity: 0, scale: 0.98, transition: { duration: 0.12 } }} transition={soft}
    >{children}</motion.div>,
    document.body,
  );
}

export interface Choice {
  label: string;
  icon?: IconName;
  color?: string;
  on?: boolean;
  danger?: boolean;
  hint?: string;
  run: () => void;
}

/** A list of choices; the highlight glides between them. */
export function Choices({ items, onDone }: { items: (Choice | "line")[]; onDone: () => void }) {
  const [over, setOver] = useState<number>(-1);
  const id = useId();
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => { list.current?.focus({ preventScroll: true }); }, []);
  const move = (by: number): void => {
    let next = over;
    do next = (next + by + items.length) % items.length; while (items[next] === "line");
    setOver(next);
  };
  const run = (item: Choice | "line" | undefined): void => {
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
      }}
    >
      {items.map((item, index) => (item === "line" ? <hr key={index} /> : (
        <button key={index} type="button" role="menuitem" className={cx(item.danger && "danger")} onPointerEnter={() => setOver(index)} onClick={() => run(item)}>
          {over === index && <motion.i layoutId={id} className="over" transition={{ type: "spring", stiffness: 700, damping: 46 }} />}
          {item.icon && <Icon name={item.icon} />}
          {item.color && <b className="dot" style={{ background: item.color }} />}
          <span>{item.label}</span>
          {item.hint && <kbd>{item.hint}</kbd>}
          {item.on && <Icon name="check" size={14} />}
        </button>
      )))}
    </div>
  );
}

/** A button that opens a menu. */
export function Menu({ items, children, className, label, end }: {
  items: () => (Choice | "line")[]; children: ReactNode; className?: string; label: string; end?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  return (
    <>
      <button ref={button} type="button" className={cx(className, open && "on")} aria-label={label} aria-haspopup="menu" aria-expanded={open} onClick={(event) => { event.stopPropagation(); setOpen(!open); }}>
        {children}
      </button>
      <AnimatePresence>
        {open && (
          <Popover anchor={() => button.current} end={end} gap={6} onClose={() => setOpen(false)} className="menu">
            <Choices items={items()} onDone={() => setOpen(false)} />
          </Popover>
        )}
      </AnimatePresence>
    </>
  );
}

// ---- Paging

/** Pages side by side that follow the trackpad, and settle on the nearest. `page` is any whole number. */
export function usePager(page: number, onPage: (page: number) => void): {
  offset: MotionValue<number>; pages: number[]; wheel: RefObject<HTMLDivElement | null>;
} {
  const still = useReducedMotion();
  const offset = useMotionValue(page);
  const wheel = useRef<HTMLDivElement>(null);
  const latest = useRef({ page, onPage });
  latest.current = { page, onPage };
  const [near, setNear] = useState(page);

  // A far page comes in from right beside this one.
  if (near !== page && Math.abs(offset.get() - page) > 1.5) offset.jump(page + Math.sign(offset.get() - page));

  useLayoutEffect(() => {
    if (offset.get() === page) return;
    if (still) offset.jump(page);
    const run = animate(offset, page, { type: "spring", stiffness: 260, damping: 32, onComplete: () => setNear(page) });
    return () => run.stop();
  }, [page, still]);

  useEffect(() => {
    const box = wheel.current;
    if (!box) return;
    let speed = 0;
    let rest: ReturnType<typeof setTimeout>;
    let locked = 0;
    const roll = (event: WheelEvent): void => {
      if (Math.abs(event.deltaX) <= Math.abs(event.deltaY) || event.ctrlKey) return;
      event.preventDefault();
      if (performance.now() < locked) return;
      const { page, onPage } = latest.current;
      offset.stop();
      const next = Math.max(page - 1, Math.min(page + 1, offset.get() + event.deltaX / box.clientWidth));
      speed = speed * 0.6 + (event.deltaX / box.clientWidth) * 0.4;
      offset.set(next);
      clearTimeout(rest);
      const settle = (): void => {
        const to = Math.abs(next - page) > 0.35 || Math.abs(speed) > 0.03 ? page + Math.sign(next - page) : page;
        speed = 0;
        if (to !== page) {
          locked = performance.now() + 350;
          onPage(to);
        } else {
          animate(offset, page, { type: "spring", stiffness: 260, damping: 32 });
        }
      };
      if (Math.abs(next - page) > 0.5) settle();
      else rest = setTimeout(settle, 90);
    };
    box.addEventListener("wheel", roll, { passive: false });
    return () => { box.removeEventListener("wheel", roll); clearTimeout(rest); };
  }, []);

  return { offset, pages: [page - 1, page, page + 1], wheel };
}

export function Pages({ offset, pages, children }: { offset: MotionValue<number>; pages: number[]; children: (page: number) => ReactNode }) {
  const x = useTransform(offset, (at) => `${-(at - pages[1]) * 100}%`);
  return (
    <div className="pages">
      <motion.div className="strip" style={{ x }}>
        {pages.map((page, index) => (
          <div key={page} className="sheet" style={{ left: `${(index - 1) * 100}%` }} aria-hidden={index !== 1} inert={index !== 1}>{children(page)}</div>
        ))}
      </motion.div>
    </div>
  );
}

// ---- Small wonders

/** Letters that light up one after the other while something is on its way. */
export const Shimmer = ({ text }: { text: string }) => <span className="shimmer">{text}</span>;

/** A light that runs around the edge. */
export const Beam = () => <span className="beam" aria-hidden />;

/** A number that counts to its next value. */
export function Count({ value }: { value: number }) {
  const spring = useSpring(value, { stiffness: 140, damping: 22 });
  const shown = useTransform(spring, (now) => Math.round(now).toString());
  useEffect(() => { spring.set(value); }, [value]);
  return <motion.span className="count">{shown}</motion.span>;
}

/** Confetti, for the last task of the day. */
export function Party({ turn }: { turn: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const still = useReducedMotion();
  useEffect(() => {
    const own = canvas.current;
    const pen = own?.getContext("2d");
    if (!turn || !own || !pen || still) return;
    const scale = devicePixelRatio;
    own.width = innerWidth * scale;
    own.height = innerHeight * scale;
    pen.scale(scale, scale);
    const bits = Array.from({ length: 90 }, (_, index) => ({
      x: innerWidth - 170, y: 150, vx: (Math.random() - 0.7) * 13, vy: -Math.random() * 11 - 3,
      turn: Math.random() * 6, spin: (Math.random() - 0.5) * 0.3, size: 4 + Math.random() * 5, color: TINTS[index % TINTS.length],
    }));
    let frame = 0;
    const draw = (count: number): void => {
      pen.clearRect(0, 0, innerWidth, innerHeight);
      for (const bit of bits) {
        bit.vy += 0.32;
        bit.vx *= 0.985;
        bit.x += bit.vx;
        bit.y += bit.vy;
        bit.turn += bit.spin;
        pen.save();
        pen.globalAlpha = Math.max(0, 1 - count / 110);
        pen.translate(bit.x, bit.y);
        pen.rotate(bit.turn);
        pen.fillStyle = bit.color;
        pen.fillRect(-bit.size / 2, -bit.size / 4, bit.size, bit.size / 2);
        pen.restore();
      }
      if (count < 110) frame = requestAnimationFrame(() => draw(count + 1));
      else pen.clearRect(0, 0, innerWidth, innerHeight);
    };
    draw(0);
    return () => cancelAnimationFrame(frame);
  }, [turn]);
  return <canvas ref={canvas} className="party" aria-hidden />;
}

/** Asks how much of a repeating event is meant. */
export function ScopeChoice<T extends "this" | "following" | "all">({ verb, danger, scopes, onPick, onBack }: {
  verb: string; danger?: boolean; scopes: T[]; onPick: (scope: T) => void; onBack: () => void;
}) {
  const names = { this: t("Only this event"), following: t("This and all following"), all: t("Every event in the series") };
  return (
    <motion.div className="scope" initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} transition={soft}>
      <header><strong>{verb}</strong><Tool icon="close" label={t("Back")} onClick={onBack} size={14} /></header>
      {scopes.map((scope) => <button key={scope} type="button" className={cx(danger && "danger")} onClick={() => onPick(scope)}>{names[scope]}</button>)}
    </motion.div>
  );
}
