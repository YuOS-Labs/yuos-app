/** Photos: a wall of pictures, and one of them up close. */

import { Bar, Empty, Pills, Shimmer, Side, Slider, Tool, bytes, call, callUrl, cx, ease, fail, fileUrl, frame, keep, language, menuAt, pictureOf, say, snap, soft, start, store, t } from "@yuos/ui";
import {
  ArrowLeft, ChevronLeft, ChevronRight, Copy, Crop, Download, FlipHorizontal2, Folder, FolderOpen, Image as Picture, Images, Info, Maximize2, Monitor, RotateCw, Sparkles, Trash2,
} from "lucide-react";
import { AnimatePresence, motion, useMotionValue } from "motion/react";
import { type CSSProperties, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import "./style.css";

interface Item {
  path: string;
  name: string;
  width: number;
  height: number;
  size: number;
  changed: number;
  at: number;
}

interface Place {
  path: string;
  name: string;
  kind: "pictures" | "download" | "desktop" | "folder";
}

const app = store({
  places: [] as Place[], folder: "", name: "", items: null as Item[] | null, open: -1, info: frame()?.layout.info === true, tall: (frame()?.layout.tall as number) ?? 190,
});
const { get, set, use } = app;

const small = (item: Item, side: number): string => (/\.svg$/i.test(item.name) ? fileUrl(item.path) : callUrl("small", { path: item.path, side, changed: item.changed }));
const large = (item: Item): string => `${fileUrl(item.path)}?${item.changed}`;
const parent = (path: string): string => path.slice(0, path.lastIndexOf("/")) || "/";

async function show(folder: string, file?: string): Promise<void> {
  if (folder !== get().folder) set({ folder, items: null, open: -1 });
  try {
    const { name, items } = await call<{ name: string; items: Item[] }>("photos.list", { path: folder });
    if (folder !== get().folder) return;
    set({ name, items, open: file ? items.findIndex(({ path }) => path === file) : Math.min(get().open, items.length - 1) });
    if (!file) keep({ folder });
  } catch (error) {
    set({ items: [] });
    fail(error);
  }
}

function opened(files: string[]): void {
  const [file] = files;
  if (!file) return;
  void show(/\.[a-z0-9]{2,5}$/i.test(file) ? parent(file) : file, file);
}

const pickFolder = async (): Promise<void> => {
  const folder = await frame()?.call("pick_folder", { title: t("Open a folder") });
  if (folder) void show(folder);
};

const step = (by: number): void => {
  const { open, items } = get();
  if (items && open >= 0) set({ open: Math.max(0, Math.min(items.length - 1, open + by)) });
};

async function discard(item: Item): Promise<void> {
  try {
    await call("trash", { path: item.path });
    set({ items: get().items!.filter(({ path }) => path !== item.path) });
    const { items, open } = get();
    if (open >= items!.length) set({ open: items!.length - 1 });
    say(t("Moved to the Trash"), () => void call("restore", { path: item.path }).then(() => show(get().folder), fail));
  } catch (error) { fail(error); }
}

async function save(item: Item, change: object): Promise<void> {
  try {
    await call("save", { path: item.path, ...change });
    await show(get().folder);
    say(t("Saved"), () => void call("undo", { path: item.path }).then(() => show(get().folder), fail));
  } catch (error) { fail(error); }
}

async function copyPicture(item: Item): Promise<void> {
  try {
    const picture = await pictureOf(large(item));
    const canvas = new OffscreenCanvas(picture.width, picture.height);
    canvas.getContext("2d")!.drawImage(picture, 0, 0);
    await navigator.clipboard.write([new ClipboardItem({ "image/png": canvas.convertToBlob() })]);
    say(t("Copied"));
  } catch (error) { fail(error); }
}

async function saveAs(item: Item): Promise<void> {
  const output = await frame()?.call("save", { name: item.name.replace(/\.[^.]+$/, ".jpg"), title: t("Save a copy") });
  if (output) void call("photos.edit", { path: item.path, output }).then(() => say(t("Saved")), fail);
}

const choices = (item: Item) => [
  { label: t("Copy"), icon: Copy, run: () => void copyPicture(item) },
  { label: t("Save a copy…"), icon: Download, run: () => void saveAs(item) },
  { label: t("Show in Files"), icon: FolderOpen, run: () => void frame()?.call("launch", { app: "com.yuos.Files", uri: parent(item.path) }).catch(fail) },
  { label: t("Ask Yu"), icon: Sparkles, run: () => void frame()?.call("yu", { about: `The owner is looking at the picture ${item.path} in Photos.` }).catch(fail) },
  "line" as const,
  { label: t("Delete"), icon: Trash2, danger: true, run: () => void discard(item) },
];

const NAMES = { pictures: "Pictures", download: "Downloads", desktop: "Desktop" };
/** The folder that Camera keeps its pictures in has a name in English, like all of them. */
const nameOf = ({ kind, name }: Place): string => (kind !== "folder" ? t(NAMES[kind]) : name === "Camera" ? t("Camera") : name);
const ICONS = { pictures: Images, download: Download, desktop: Monitor, folder: Folder };

function App() {
  const { places, folder, open, items } = use((state) => state);
  useEffect(() => {
    const own = frame();
    own?.on("open", opened);
    void call<Place[]>("places").then((places) => {
      set({ places });
      if (own?.files.length) opened(own.files);
      else if (own?.layout.folder || places[0]) void show(own?.layout.folder ?? places[0].path);
      else set({ items: [] });
    }, fail);
    const back = (): void => { if (get().folder) void show(get().folder); };
    addEventListener("focus", back);
    return () => removeEventListener("focus", back);
  }, []);
  const known = places.some(({ path }) => path === folder);
  const all = known || !folder ? places : [...places, { path: folder, name: folder.split("/").pop()!, kind: "folder" as const }];
  return (
    <div className="app">
      <AnimatePresence initial={false}>
        {open < 0 && (
          <motion.div className="side-slot" initial={{ width: 0, opacity: 0 }} animate={{ width: 212, opacity: 1 }} exit={{ width: 0, opacity: 0 }} transition={soft}>
            <Side
              head={<>{t("Photos")}<span className="gap" /><Tool icon={FolderOpen} label={t("Open a folder")} onClick={() => void pickFolder()} /></>} value={folder} onChange={(path) => void show(path)}
              items={all.map((place) => ({ value: place.path, label: nameOf(place), icon: ICONS[place.kind] }))}
            />
          </motion.div>
        )}
      </AnimatePresence>
      <main className="board">
        <Wall />
        <AnimatePresence>{open >= 0 && items?.[open] && <Viewer key="viewer" item={items[open]} />}</AnimatePresence>
      </main>
    </div>
  );
}

interface Row {
  top: number;
  height: number;
  month?: string;
  items: { item: Item; index: number; width: number }[];
}

/** Rows that are all as wide as the wall, a new one for every month. */
function rowsOf(items: Item[], wide: number, tall: number): { rows: Row[]; height: number } {
  const rows: Row[] = [];
  const month = new Intl.DateTimeFormat(language(), { year: "numeric", month: "long" });
  let [top, last, line, sum] = [0, "", [] as Row["items"], 0];
  const close = (full: boolean): void => {
    if (!line.length) return;
    const height = full ? (wide - (line.length - 1) * 6) / sum : tall;
    rows.push({ top, height, items: line.map((cell) => ({ ...cell, width: cell.width * height })) });
    top += height + 6;
    [line, sum] = [[], 0];
  };
  items.forEach((item, index) => {
    const name = month.format(item.at * 1000);
    if (name !== last) {
      close(false);
      if (last) top += 14;
      rows.push({ top, height: 34, month: name, items: [] });
      top += 34;
      last = name;
    }
    const shape = Math.max(0.5, Math.min(2.8, item.width && item.height ? item.width / item.height : 1.33));
    line.push({ item, index, width: shape });
    sum += shape;
    if (sum * tall + (line.length - 1) * 6 >= wide) close(true);
  });
  close(false);
  return { rows, height: top };
}

function Wall() {
  const { items, name, tall, places, folder } = use((state) => state);
  const place = places.find(({ path }) => path === folder);
  const box = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ top: 0, wide: 0, high: 0 });
  useLayoutEffect(() => {
    const own = box.current;
    if (!own) return;
    const look = (): void => setView({ top: own.scrollTop, wide: own.clientWidth - 32, high: own.clientHeight });
    const sizes = new ResizeObserver(look);
    sizes.observe(own);
    own.addEventListener("scroll", look, { passive: true });
    return () => { sizes.disconnect(); own.removeEventListener("scroll", look); };
  }, []);
  const { rows, height } = useMemo(() => (items && view.wide > 0 ? rowsOf(items, view.wide, tall) : { rows: [], height: 0 }), [items, view.wide, tall]);
  const seen = rows.filter((row) => row.top + row.height > view.top - 400 && row.top < view.top + view.high + 400);
  return (
    <>
      <Bar title={place ? nameOf(place) : name}>
        {items && items.length > 0 && <small>{items.length}</small>}<span className="gap" />
        <Slider label={t("Size")} value={tall} min={90} max={360} step={10} onChange={(tall) => { set({ tall }); keep({ tall }); }} />
      </Bar>
      <div className="wall scroll" ref={box}>
        {items?.length === 0 && <Empty icon={Picture} title={t("No pictures here")}><button type="button" className="chip" onClick={() => void pickFolder()}>{t("Open a folder")}</button></Empty>}
        {!items && <Empty icon={Images} title=""><Shimmer text={t("One moment…")} /></Empty>}
        <div className="rows" style={{ height }}>
          {seen.map((row) => (row.month ? <h3 key={row.month} style={{ top: row.top }}>{row.month}</h3> : (
            <div key={row.items[0].item.path} className="row" style={{ top: row.top, height: row.height }}>
              {row.items.map(({ item, index, width }) => (
                <button key={item.path} type="button" aria-label={item.name} title={item.name} style={{ width }} onClick={() => set({ open: index })} onContextMenu={(event) => menuAt(event, choices(item))}>
                  <Small item={item} side={tall > 200 ? 720 : 400} />
                </button>
              ))}
            </div>
          )))}
        </div>
      </div>
    </>
  );
}

function Small({ item, side }: { item: Item; side: number }) {
  const [there, setThere] = useState(false);
  const [whole, setWhole] = useState(false);
  return <img src={whole ? large(item) : small(item, side)} alt="" decoding="async" className={cx(there && "there")} onLoad={() => setThere(true)} onError={() => setWhole(true)} />;
}

// ---- One picture

const RATIOS: { value: string; label: string; ratio: number }[] = [
  { value: "free", label: "Free", ratio: 0 }, { value: "1", label: "1:1", ratio: 1 }, { value: "4:3", label: "4:3", ratio: 4 / 3 }, { value: "3:2", label: "3:2", ratio: 1.5 }, { value: "16:9", label: "16:9", ratio: 16 / 9 },
];

function Viewer({ item }: { item: Item }) {
  const { items, open, info } = use((state) => state);
  const [cropping, setCropping] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [x, y] = [useMotionValue(0), useMotionValue(0)];
  const stage = useRef<HTMLDivElement>(null);
  const picture = useRef<HTMLImageElement>(null);

  const reset = (): void => { setZoom(1); x.jump(0); y.jump(0); };
  useEffect(reset, [item.path]);
  const zoomTo = (next: number, at?: { x: number; y: number }): void => {
    const box = stage.current!.getBoundingClientRect();
    const to = Math.max(1, Math.min(12, next));
    const [cx, cy] = at ? [at.x - box.left - box.width / 2, at.y - box.top - box.height / 2] : [0, 0];
    x.set(to === 1 ? 0 : cx - ((cx - x.get()) * to) / zoom);
    y.set(to === 1 ? 0 : cy - ((cy - y.get()) * to) / zoom);
    setZoom(to);
  };
  const real = (): number => (picture.current ? (picture.current.naturalWidth / devicePixelRatio) / picture.current.offsetWidth : 1);

  useEffect(() => {
    const press = (event: KeyboardEvent): void => {
      if (event.ctrlKey && event.key === "c") void copyPicture(item);
      else if (cropping) { if (event.key === "Escape") setCropping(false); }
      else if (event.key === "ArrowLeft") step(-1);
      else if (event.key === "ArrowRight" || event.key === " ") step(1);
      else if (event.key === "Escape") { if (zoom > 1) reset(); else set({ open: -1 }); }
      else if (event.key === "+" || event.key === "=") zoomTo(zoom * 1.5);
      else if (event.key === "-") zoomTo(zoom / 1.5);
      else if (event.key === "Delete") void discard(item);
      else if (event.key === "f" || event.key === "F11") void frame()?.call("frame.fullscreen");
      else if (event.key === "i") toggleInfo();
      else return;
      event.preventDefault();
    };
    const roll = (event: WheelEvent): void => {
      if (cropping) return;
      event.preventDefault();
      if (event.ctrlKey) zoomTo(zoom * Math.exp(-event.deltaY / 220), { x: event.clientX, y: event.clientY });
      else if (zoom > 1) { x.set(x.get() - event.deltaX); y.set(y.get() - event.deltaY); }
    };
    addEventListener("keydown", press);
    const own = stage.current;
    own?.addEventListener("wheel", roll, { passive: false });
    return () => { removeEventListener("keydown", press); own?.removeEventListener("wheel", roll); };
  });
  const toggleInfo = (): void => { set({ info: !info }); keep({ info: !info }); };

  return (
    <motion.section className="viewer" initial={{ opacity: 0, scale: 0.97, filter: "blur(8px)" }} animate={{ opacity: 1, scale: 1, filter: "blur(0px)" }} exit={{ opacity: 0, scale: 0.98, transition: { duration: 0.16 } }} transition={{ duration: 0.32, ease }}>
      <Bar title={<><button type="button" className="tool" aria-label={t("Back")} title={t("Back")} onClick={() => set({ open: -1 })}><ArrowLeft size={17} strokeWidth={1.75} /></button>{item.name}</>}>
        <span className="gap" />
        <Tool icon={Maximize2} label={t("Full screen")} size={14} onClick={() => void frame()?.call("frame.fullscreen")} />
        <Tool icon={Info} label={t("Info")} on={info} onClick={toggleInfo} />
      </Bar>
      <div className="around">
        <div className="stage" ref={stage} onContextMenu={(event) => menuAt(event, choices(item))} onDoubleClick={(event) => { if (!cropping) zoomTo(zoom > 1 ? 1 : Math.max(2, real()), { x: event.clientX, y: event.clientY }); }}>
          {cropping ? <Cropper item={item} onDone={() => setCropping(false)} /> : (
            <>
              <AnimatePresence initial={false} mode="popLayout">
                <motion.div key={item.path} className="holder" initial={{ opacity: 0, scale: 0.985 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.22, ease }}>
                  <motion.img
                    ref={picture} src={large(item)} alt={item.name} draggable={false} drag={zoom > 1} dragMomentum={false} style={{ x, y }} animate={{ scale: zoom }} transition={snap}
                    className={cx(zoom > real() * 1.5 && "sharp")}
                  />
                </motion.div>
              </AnimatePresence>
              <button type="button" className="turn before" aria-label={t("Back")} disabled={!open} onClick={() => step(-1)}><ChevronLeft size={20} /></button>
              <button type="button" className="turn next" aria-label={t("Forward")} disabled={open === items!.length - 1} onClick={() => step(1)}><ChevronRight size={20} /></button>
              <motion.div className="tools" initial={{ y: 30, opacity: 0 }} animate={{ y: 0, opacity: 1 }} transition={{ ...soft, delay: 0.08 }}>
                <Tool icon={RotateCw} label={t("Rotate")} onClick={() => void save(item, { turn: 90 })} />
                <Tool icon={FlipHorizontal2} label={t("Flip")} onClick={() => void save(item, { flip: "horizontal" })} />
                <Tool icon={Crop} label={t("Crop")} onClick={() => { reset(); setCropping(true); }} />
                <Slider label={t("Zoom")} value={Math.log2(zoom)} min={0} max={3.6} step={0.05} onChange={(value) => zoomTo(2 ** value)} />
                <Tool icon={Copy} label={t("Copy")} onClick={() => void copyPicture(item)} />
                <Tool icon={Trash2} label={t("Delete")} onClick={() => void discard(item)} />
              </motion.div>
            </>
          )}
        </div>
        <AnimatePresence initial={false}>{info && <About key="about" item={item} />}</AnimatePresence>
      </div>
      {!cropping && <Strip />}
    </motion.section>
  );
}

/** The pictures before and after this one. */
function Strip() {
  const { items, open } = use((state) => state);
  const from = Math.max(0, open - 14);
  return (
    <div className="strip">
      <motion.div animate={{ x: -(open * 50 + 24) }} transition={soft} initial={false}>
        {items!.slice(from, open + 15).map((item, index) => (
          <button key={item.path} type="button" aria-label={item.name} className={cx(from + index === open && "on")} style={{ left: (from + index) * 50 }} onClick={() => set({ open: from + index })}><Small item={item} side={400} /></button>
        ))}
      </motion.div>
    </div>
  );
}

function About({ item }: { item: Item }) {
  const [about, setAbout] = useState<Record<string, any>>({});
  useEffect(() => { void call("photos.info", { path: item.path }).then(setAbout, fail); }, [item]);
  const when = new Intl.DateTimeFormat(language(), { dateStyle: "long", timeStyle: "short", timeZone: about.taken ? "UTC" : undefined }).format(item.at * 1000);
  const place = about.place as [number, number] | undefined;
  return (
    <motion.aside className="about" initial={{ width: 0, opacity: 0 }} animate={{ width: 232, opacity: 1 }} exit={{ width: 0, opacity: 0 }} transition={soft}>
      <div>
        <h3>{when}</h3>
        <p>{about.width > 0 && `${about.width} × ${about.height}`}<small>{bytes(item.size)}</small></p>
        {about.camera && <section><b>{about.camera}</b>{about.lens && <small>{about.lens}</small>}<span>{[about.aperture, about.exposure, about.iso && `ISO ${about.iso}`, about.focal_length].filter(Boolean).map((said) => <i key={said}>{said}</i>)}</span></section>}
        {place && <button type="button" className="chip" onClick={() => void frame()?.call("open", { url: `https://www.openstreetmap.org/?mlat=${place[0]}&mlon=${place[1]}#map=15/${place[0]}/${place[1]}` })}>{t("Show on a map")}</button>}
      </div>
    </motion.aside>
  );
}

interface Area {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** A frame on the picture; its parts are kept as shares of the whole. */
function Cropper({ item, onDone }: { item: Item; onDone: () => void }) {
  const [area, setArea] = useState<Area>({ x: 0, y: 0, width: 1, height: 1 });
  const [shape, setShape] = useState("free");
  const picture = useRef<HTMLImageElement>(null);
  const ratio = RATIOS.find(({ value }) => value === shape)!.ratio;
  /** The shape as a share of this picture's own. */
  const own = ratio && picture.current ? ratio / (picture.current.naturalWidth / picture.current.naturalHeight) : 0;

  const choose = (shape: string): void => {
    setShape(shape);
    const { ratio } = RATIOS.find(({ value }) => value === shape)!;
    if (!ratio) return;
    const share = ratio / (picture.current!.naturalWidth / picture.current!.naturalHeight);
    const [width, height] = share > 1 ? [1, 1 / share] : [share, 1];
    setArea({ x: (1 - width) / 2, y: (1 - height) / 2, width, height });
  };

  const drag = (sides: string) => (event: React.PointerEvent): void => {
    event.stopPropagation();
    const box = picture.current!.getBoundingClientRect();
    const [from, start] = [area, { x: event.clientX, y: event.clientY }];
    const move = (event: PointerEvent): void => {
      const [dx, dy] = [(event.clientX - start.x) / box.width, (event.clientY - start.y) / box.height];
      if (!sides) return setArea({ ...from, x: Math.max(0, Math.min(1 - from.width, from.x + dx)), y: Math.max(0, Math.min(1 - from.height, from.y + dy)) });
      let [left, top, right, bottom] = [from.x, from.y, from.x + from.width, from.y + from.height];
      if (sides.includes("l")) left = Math.max(0, Math.min(right - 0.04, left + dx));
      if (sides.includes("r")) right = Math.min(1, Math.max(left + 0.04, right + dx));
      if (sides.includes("t")) top = Math.max(0, Math.min(bottom - 0.04, top + dy));
      if (sides.includes("b")) bottom = Math.min(1, Math.max(top + 0.04, bottom + dy));
      if (own) {
        const height = Math.min((right - left) / own, sides.includes("t") ? bottom : 1 - top);
        const width = height * own;
        if (sides.includes("l")) left = right - width; else right = left + width;
        if (sides.includes("t")) top = bottom - height; else bottom = top + height;
      }
      setArea({ x: left, y: top, width: right - left, height: bottom - top });
    };
    const up = (): void => { removeEventListener("pointermove", move); removeEventListener("pointerup", up); };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
  };

  const done = (): void => {
    const { naturalWidth: w, naturalHeight: h } = picture.current!;
    onDone();
    if (area.width < 0.999 || area.height < 0.999) void save(item, { crop: { x: area.x * w, y: area.y * h, width: area.width * w, height: area.height * h } });
  };

  const part = (value: number): string => `${value * 100}%`;
  return (
    <div className="holder cropping">
      <div className="whole">
        <img ref={picture} src={large(item)} alt="" draggable={false} />
        <div className="frame" style={{ left: part(area.x), top: part(area.y), width: part(area.width), height: part(area.height) } as CSSProperties} onPointerDown={drag("")}>
          {["lt", "rt", "lb", "rb"].map((sides) => <i key={sides} className={sides} onPointerDown={drag(sides)} />)}
        </div>
      </div>
      <motion.div className="tools" initial={{ y: 30, opacity: 0 }} animate={{ y: 0, opacity: 1 }} transition={soft}>
        <Pills items={RATIOS.map(({ value, label }) => ({ value, label: t(label) }))} value={shape} onChange={choose} />
        <button type="button" className="chip" onClick={onDone}>{t("Cancel")}</button>
        <button type="button" className="primary" onClick={done}>{t("Crop")}</button>
      </motion.div>
    </div>
  );
}

start(App);
