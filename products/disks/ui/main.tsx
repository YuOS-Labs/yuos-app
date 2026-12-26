/** Disks: what takes up space, as rings around a folder, and the drives themselves. */

import {
  Bar, Count, Empty, Menu, Pills, Shimmer, Tool, bytes, call, closeSheet, cx, ease, fail, frame, grip, menuAt, openSheet, say, snap, soft, start, store, t,
} from "@yuos/ui";
import { ArrowUp, Disc, Eraser, FolderOpen, HardDrive, House, Lock, MoreHorizontal, RefreshCw, Sparkles, Trash2, Usb, UsbIcon } from "lucide-react";
import { AnimatePresence, animate, motion, useMotionValue, useTransform } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";
import "./style.css";

interface Volume {
  block: string;
  label: string;
  size: number;
  kind: string;
  mount: string | null;
  total: number | null;
  free: number | null;
  used: number | null;
  system: boolean;
  locked: boolean;
  outside: boolean;
  image: boolean;
  drive: { name: string; healthy: boolean | null; hours: number | null; celsius: number | null } | null;
}

interface Node {
  name: string;
  path: string;
  size: number;
  folder: boolean;
  inside: Node[];
}

const within = (path: string, over: string): boolean => path === over || path.startsWith(`${over}/`);

const app = store({
  volumes: null as Volume[] | null, chosen: "home", home: "", node: null as Node | null, root: "", over: "",
  scanning: null as { files: number; size: number } | null, writing: null as { done: number; size: number } | null,
});
const { get, set, use } = app;

const nameOf = (volume: Volume): string => (volume.mount === "/" ? "Yu OS" : volume.label || (volume.outside ? volume.drive?.name : "") || (volume.kind === "ntfs" ? "Windows" : t("{size} volume", { size: bytes(volume.size) })));
const iconOf = (volume: Volume) => (volume.locked ? Lock : volume.image ? Disc : volume.outside ? Usb : HardDrive);
const chosenVolume = (): Volume | undefined => get().volumes?.find(({ block }) => block === get().chosen);

async function refresh(): Promise<void> {
  try {
    const volumes = await call<Volume[]>("drives");
    const { chosen } = get();
    set({ volumes });
    if (chosen !== "home" && !volumes.some(({ block }) => block === chosen)) choose("home");
  } catch (error) { fail(error); }
}

async function measure(path: string): Promise<void> {
  set({ node: null, root: path, over: "", scanning: { files: 0, size: 0 } });
  try {
    const node = await call<Node>("scan", { path });
    if (get().root === path) set({ node, scanning: null });
  } catch (error) {
    if ((error as Error).message === "stopped") return;
    set({ scanning: null });
    fail(error);
  }
}

function choose(chosen: string): void {
  set({ chosen, node: null, scanning: null });
  const path = chosen === "home" ? get().home : chosenVolume()?.mount;
  if (path) void measure(path);
}

async function enter(path: string): Promise<void> {
  try { set({ node: await call<Node>("level", { path }), over: "" }); } catch (error) { fail(error); }
}

async function act(name: string, args: object, done?: string): Promise<void> {
  try {
    const answer = await call<{ block?: string } | null>(name, args);
    await refresh();
    if (name === "eject") choose("home");
    else choose(answer?.block ?? get().chosen);
    if (done) say(done);
  } catch (error) { if ((error as Error).message !== "stopped") fail(error); }
}

const discard = async (node: Node): Promise<void> => {
  try {
    await call("discard", { path: node.path });
    say(t("Moved to the Trash"));
    await enter(get().node!.path);
  } catch (error) { fail(error); }
};

const choices = (node: Node) => [
  { label: t("Show in Files"), icon: FolderOpen, run: () => void frame()?.call("launch", { app: "com.yuos.Files", uri: node.folder ? node.path : node.path.replace(/\/[^/]*$/, "") }).catch(fail) },
  { label: t("Ask Yu"), icon: Sparkles, run: () => void frame()?.call("yu", { about: `In Disks, the owner asks about ${node.path}, which takes up ${bytes(node.size)}. Explain what it is and whether it can be deleted.` }).catch(fail) },
  "line" as const,
  { label: t("Move to the Trash"), icon: Trash2, danger: true, run: () => void discard(node) },
];

function App() {
  const { chosen, volumes } = use((state) => state);
  useEffect(() => {
    const own = frame();
    own?.on("scanning", ({ path, ...scanning }) => { if (path === get().root && !get().node) set({ scanning }); });
    own?.on("writing", (writing) => set({ writing }));
    const opened = ([path]: string[]): void => { if (path) void act("attach", { path }); };
    own?.on("open", opened);
    void call<string>("home").then(async (home) => {
      set({ home });
      await refresh();
      if (own?.files.length) opened(own.files);
      else choose("home");
    }, fail);
    const back = (): void => void refresh();
    addEventListener("focus", back);
    return () => removeEventListener("focus", back);
  }, []);
  const volume = volumes?.find(({ block }) => block === chosen);
  return (
    <div className="app">
      <nav className="side">
        <div className="side-head" {...grip}>{t("Disks")}</div>
        <div className="volumes scroll">
          <Card on={chosen === "home"} onClick={() => choose("home")}><House size={16} strokeWidth={1.75} /><b>{t("Home")}</b></Card>
          {volumes?.map((volume) => {
            const Icon = iconOf(volume);
            return (
              <Card key={volume.block} on={chosen === volume.block} onClick={() => choose(volume.block)}>
                <Icon size={16} strokeWidth={1.75} /><b>{nameOf(volume)}</b>
                <small>{volume.used === null ? bytes(volume.size) : t("{size} free", { size: bytes(volume.free!) })}</small>
                {volume.used !== null && <span className="meter"><motion.i className={cx(volume.free! / volume.total! < 0.1 && "full")} initial={{ width: 0 }} animate={{ width: `${(volume.used / volume.total!) * 100}%` }} transition={{ duration: 0.7, ease }} /></span>}
              </Card>
            );
          })}
        </div>
      </nav>
      <main className="board">
        <Head volume={volume} />
        <AnimatePresence mode="wait" initial={false}>
          <motion.div key={chosen} className="body" initial={{ opacity: 0, filter: "blur(6px)" }} animate={{ opacity: 1, filter: "blur(0px)" }} exit={{ opacity: 0, transition: { duration: 0.1 } }} transition={{ duration: 0.3, ease }}>
            {volume && !volume.mount ? <Closed volume={volume} /> : <Usage />}
          </motion.div>
        </AnimatePresence>
      </main>
    </div>
  );
}

function Card({ on, onClick, children }: { on: boolean; onClick: () => void; children: React.ReactNode }) {
  return <button type="button" className={cx("volume", on && "on")} onClick={onClick}>{on && <motion.i className="back" layoutId="volume" transition={snap} />}{children}</button>;
}

function Head({ volume }: { volume?: Volume }) {
  const { node, root, scanning } = use((state) => state);
  const drive = volume?.drive;
  const steps = node && node.path.length > root.length ? node.path.slice(root.length).split("/").filter(Boolean) : [];
  const base = volume ? nameOf(volume) : t("Home");
  const at = (index: number): string => `${root.replace(/\/$/, "")}/${steps.slice(0, index).join("/")}`.replace(/(.)\/$/, "$1");
  return (
    <Bar title={
      <span className="way">
        {[base, ...steps].map((name, index, all) => (
          <motion.span key={`${index}${name}`} initial={{ opacity: 0, x: -8 }} animate={{ opacity: 1, x: 0 }} transition={soft}>
            {index > 0 && <em>›</em>}{index === all.length - 1 ? name : <button type="button" onClick={() => void enter(at(index))}>{name}</button>}
          </motion.span>
        ))}
      </span>
    }>
      <span className="gap" />
      {drive?.healthy === false && <span className="sick">{t("This drive is failing")}</span>}
      {steps.length > 0 && <Tool icon={ArrowUp} label={t("Up")} onClick={() => void enter(at(steps.length - 1))} />}
      {node && !scanning && <Tool icon={RefreshCw} label={t("Measure again")} size={14} onClick={() => void measure(root)} />}
      {volume && (
        <Menu label={t("More")} end items={() => [
          ...(volume.outside || volume.image ? [{ label: t("Eject"), icon: UsbIcon, run: () => void act("eject", { block: volume.block }, t("You can unplug it now")) }] : []),
          ...(volume.outside ? [{ label: t("Write an image to it…"), icon: Disc, run: () => void pickImage(volume) }] : []),
          ...(volume.system || volume.image ? [] : [{ label: t("Erase…"), icon: Eraser, danger: true, run: () => openSheet(<Erase volume={volume} />) }]),
          ...(drive ? ["line" as const, { label: [drive.name, drive.celsius && `${drive.celsius} °C`].filter(Boolean).join(" · "), run: () => {} }] : []),
          ...(drive?.hours ? [{ label: t("On for {count} hours", { count: drive.hours }), run: () => {} }] : []),
        ]}><MoreHorizontal size={17} /></Menu>
      )}
    </Bar>
  );
}

function Closed({ volume }: { volume: Volume }) {
  const [password, setPassword] = useState("");
  if (!volume.locked) {
    return volume.kind
      ? <Empty icon={iconOf(volume)} title={t("{name} isn't open", { name: nameOf(volume) })}><button type="button" className="primary" onClick={() => void act("mount", { block: volume.block })}>{t("Open")}</button></Empty>
      : <Empty icon={iconOf(volume)} title={t("This drive is empty")}><button type="button" className="primary" onClick={() => openSheet(<Erase volume={volume} />)}>{t("Set it up…")}</button></Empty>;
  }
  return (
    <Empty icon={Lock} title={t("{name} is locked", { name: nameOf(volume) })}>
      <form className="unlock" onSubmit={(event) => { event.preventDefault(); void act("unlock", { block: volume.block, password }); }}>
        <input className="field" type="password" autoFocus value={password} placeholder={t("Password")} onChange={(event) => setPassword(event.target.value)} />
        <button type="submit" className="primary" disabled={!password}>{t("Unlock")}</button>
      </form>
    </Empty>
  );
}

// ---- The rings

const HUES = [262, 200, 160, 95, 55, 25, 350, 315];

interface Arc {
  node: Node;
  from: number;
  to: number;
  deep: number;
  hue: number;
}

function arcsOf(node: Node): Arc[] {
  const arcs: Arc[] = [];
  const add = (node: Node, from: number, to: number, deep: number, hue: number): void => {
    let at = from;
    node.inside.forEach((inside, index) => {
      const share = (inside.size / node.size) * (to - from);
      const own = deep === 1 ? HUES[index % HUES.length] : hue + (index % 5) * 6;
      if (share > 0.006) {
        arcs.push({ node: inside, from: at, to: at + share, deep, hue: own });
        if (deep < 5) add(inside, at, at + share, deep + 1, own);
      }
      at += share;
    });
  };
  if (node.size) add(node, 0, Math.PI * 2, 1, 0);
  return arcs;
}

const INNER = 74;
const RING = [0, 58, 40, 28, 20, 14];
const radius = (deep: number): number => INNER + RING.slice(1, deep).reduce((sum, wide) => sum + wide + 2, 4);

/** One piece of a ring; `open` grows from 0 to 1 when the rings unfold. */
function pathOf({ from, to, deep }: Arc, open: number): string {
  const [a, b] = [from * open, to * open];
  const [near, far] = [radius(deep), radius(deep) + RING[deep]];
  const gap = Math.min(0.012, (b - a) / 6);
  const point = (r: number, angle: number): string => `${(r * Math.sin(angle)).toFixed(2)} ${(-r * Math.cos(angle)).toFixed(2)}`;
  const wide = b - a - 2 * gap > Math.PI ? 1 : 0;
  return `M${point(near, a + gap)}A${near} ${near} 0 ${wide} 1 ${point(near, b - gap)}L${point(far, b - gap)}A${far} ${far} 0 ${wide} 0 ${point(far, a + gap)}Z`;
}

function Usage() {
  const { node, scanning, over } = use((state) => state);
  const [open, setOpen] = useState(0);
  const arcs = useMemo(() => (node ? arcsOf(node) : []), [node]);
  useEffect(() => {
    if (!node) return;
    const run = animate(0, 1, { duration: 0.75, ease, onUpdate: setOpen });
    return () => run.stop();
  }, [node]);
  if (!node) return scanning ? <Scanning {...scanning} /> : null;

  const list = node.inside.slice(0, 40);
  const rest = node.size - list.reduce((sum, { size }) => sum + size, 0);
  const seen = arcs.find(({ node }) => node.path === over)?.node;
  const tint = (index: number): string => `oklch(var(--l) 0.14 ${HUES[index % HUES.length]})`;
  const point = (path: string): void => { if (get().over !== path) set({ over: path }); };
  if (!node.inside.length) return <Empty icon={FolderOpen} title={t("Nothing large in here")} />;
  return (
    <div className="usage">
      <div className="rings">
        <svg viewBox="-250 -250 500 500" onPointerLeave={() => point("")}>
          {arcs.map((arc) => (
            <path
              key={arc.node.path} d={pathOf(arc, open)} style={{ fill: `oklch(calc(var(--l) + ${(arc.deep - 1) * 0.035}) ${0.15 - arc.deep * 0.014} ${arc.hue})`, opacity: over && !within(arc.node.path, over) ? 0.28 : 1 }}
              onPointerEnter={() => point(arc.node.path)} onClick={() => { if (arc.node.folder) void enter(arc.node.path); }} onContextMenu={(event) => menuAt(event, choices(arc.node))}
            />
          ))}
        </svg>
        <div className="middle">
          <b>{seen ? bytes(seen.size) : <Count value={node.size} show={bytes} />}</b>
          <small>{seen ? seen.name : node.name === "/" ? "Yu OS" : node.name}</small>
        </div>
      </div>
      <div className="list scroll">
        {list.map((inside, index) => (
          <motion.button
            key={inside.path} type="button" className={cx(over && within(over, inside.path) && "on")} initial={{ opacity: 0, x: 14 }} animate={{ opacity: 1, x: 0 }} transition={{ duration: 0.34, ease, delay: Math.min(index, 14) * 0.02 }}
            onPointerEnter={() => point(inside.path)} onPointerLeave={() => point("")} onClick={() => { if (inside.folder) void enter(inside.path); }} onContextMenu={(event) => menuAt(event, choices(inside))}
          >
            <i style={{ background: tint(index) }} /><span>{inside.name}</span><small>{bytes(inside.size)}</small>
          </motion.button>
        ))}
        {rest > node.size / 1000 && <p><i /><span>{t("Smaller items")}</span><small>{bytes(rest)}</small></p>}
      </div>
    </div>
  );
}

function Scanning({ files, size }: { files: number; size: number }) {
  return (
    <div className="scanning">
      <span className="radar"><i /><i /><i /></span>
      <b>{bytes(size)}</b>
      <Shimmer text={t("{count} files", { count: files.toLocaleString() })} />
    </div>
  );
}

// ---- Erasing and writing

const KINDS = [{ value: "exfat", label: "exFAT" }, { value: "ntfs", label: "NTFS" }, { value: "ext4", label: "ext4" }];
const FITS: Record<string, string> = { exfat: "Works with every computer", ntfs: "For Windows", ext4: "For Yu OS and Linux" };

/** Fills up while it is held; only then does it happen. */
function Hold({ label, onDone }: { label: string; onDone: () => void }) {
  const at = useMotionValue(0);
  const width = useTransform(at, (at) => `${at * 100}%`);
  const run = useRef<ReturnType<typeof animate>>(undefined);
  const hold = (): void => { run.current = animate(at, 1, { duration: 1.5, ease: "linear", onComplete: onDone }); };
  const leave = (): void => { if (at.get() < 1) { run.current?.stop(); animate(at, 0, { duration: 0.25 }); } };
  return <button type="button" className="primary danger hold" onPointerDown={hold} onPointerUp={leave} onPointerLeave={leave}><motion.i style={{ width }} /><span>{label}</span></button>;
}

function Erase({ volume }: { volume: Volume }) {
  const [kind, setKind] = useState("exfat");
  const [label, setLabel] = useState(volume.label || t("Untitled"));
  const [busy, setBusy] = useState(false);
  const run = async (): Promise<void> => {
    setBusy(true);
    await act("format", { block: volume.block, kind, label: label.slice(0, 11), whole: volume.outside }, t("Erased"));
    closeSheet();
  };
  return (
    <div className="erase">
      <h2>{t("Erase {name}?", { name: nameOf(volume) })}</h2>
      <p>{volume.outside ? t("Everything on this drive will be gone for good.") : t("Everything on this volume will be gone for good.")}</p>
      <input className="field" value={label} aria-label={t("Name")} maxLength={11} onChange={(event) => setLabel(event.target.value)} />
      <Pills items={KINDS} value={kind} onChange={setKind} />
      <small>{t(FITS[kind])}</small>
      <footer><button type="button" className="chip" onClick={closeSheet}>{t("Cancel")}</button>{busy ? <Shimmer text={t("Erasing…")} /> : <Hold label={t("Hold to erase")} onDone={() => void run()} />}</footer>
    </div>
  );
}

async function pickImage(volume: Volume): Promise<void> {
  const path = await frame()?.call("pick", { title: t("Choose an image") });
  if (path) openSheet(<Write volume={volume} path={path} />);
}

function Write({ volume, path }: { volume: Volume; path: string }) {
  const writing = use((state) => state.writing);
  const [busy, setBusy] = useState(false);
  const run = async (): Promise<void> => {
    setBusy(true);
    await act("write", { block: volume.block, path }, t("The drive is ready"));
    set({ writing: null });
    closeSheet();
  };
  return (
    <div className="erase">
      <h2>{t("Write to {name}?", { name: nameOf(volume) })}</h2>
      <p>{t("{image} replaces everything on this drive.", { image: path.split("/").pop() })}</p>
      {busy && <span className="meter"><motion.i animate={{ width: `${writing ? (writing.done / writing.size) * 100 : 0}%` }} transition={soft} /></span>}
      <footer><button type="button" className="chip" disabled={busy} onClick={closeSheet}>{t("Cancel")}</button>{busy ? <Shimmer text={writing ? `${Math.round((writing.done / writing.size) * 100)}%` : t("One moment…")} /> : <Hold label={t("Hold to write")} onDone={() => void run()} />}</footer>
    </div>
  );
}

start(App);
