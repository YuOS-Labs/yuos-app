/** Clipboard: everything that was copied, to be copied again. */

import { Bar, Empty, Glow, Pills, Search, Tool, call, confirm, cx, ease, fail, fileUrl, frame, language, menuAt, soft, snap, start, store, t } from "@yuos/ui";
import { ClipboardList, Copy, ExternalLink, File, FolderOpen, Trash2, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { type CSSProperties, type ReactNode, useDeferredValue, useEffect, useRef, useState } from "react";
import "./style.css";

interface Clip {
  id: string;
  at: number;
  text?: string;
  files?: string[];
  picture?: string;
}

type Kind = "text" | "link" | "color" | "picture" | "files";

const app = store({ clips: null as Clip[] | null, find: "", only: "all" as "all" | Kind, on: "" });
const { get, set, use } = app;

const refresh = (): Promise<void> => call<Clip[]>("clips").then((clips) => set({ clips }), fail);

const kindOf = ({ text = "", files, picture }: Clip): Kind => {
  const said = text.trim();
  if (files) return "files";
  if (picture) return "picture";
  if (/^https?:\/\/\S+$/i.test(said)) return "link";
  return /^(#([\da-f]{3,4}|[\da-f]{6}|[\da-f]{8})|(rgb|hsl|oklch)a?\([^()]+\))$/i.test(said) && CSS.supports("color", said) ? "color" : "text";
};

/** What can be read on a color. */
const paint = document.createElement("canvas").getContext("2d", { willReadFrequently: true })!;
const inkOn = (color: string): string => {
  paint.fillStyle = "#fff";
  paint.fillRect(0, 0, 1, 1);
  paint.fillStyle = color;
  paint.fillRect(0, 0, 1, 1);
  const [red, green, blue] = paint.getImageData(0, 0, 1, 1).data;
  return red! * 0.3 + green! * 0.59 + blue! * 0.11 > 150 ? "#1b1b1a" : "#fff";
};

const TITLES: [Kind, string][] = [["text", "Text"], ["link", "Links"], ["color", "Colors"], ["picture", "Pictures"], ["files", "Files"]];
const nameOf = (path: string): string => path.replace(/\/$/, "").split("/").pop() ?? path;

/** How long ago, in as few letters as there are. */
const ago = (at: number, now: number): string => {
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return t("Just now");
  const [count, unit] = minutes < 60 ? [minutes, "minute"] as const : minutes < 1440 ? [Math.floor(minutes / 60), "hour"] as const : [Math.floor(minutes / 1440), "day"] as const;
  return new Intl.RelativeTimeFormat(language(), { style: "narrow", numeric: "auto" }).format(-count, unit);
};

const copy = (clip: Clip): void => void call("use", { id: clip.id }).then(() => frame()?.call("frame.close"), fail);
const remove = (clip: Clip): void => {
  set({ clips: get().clips!.filter((other) => other !== clip) });
  void call("remove", { id: clip.id }).catch(fail);
};
const open = (url: string): void => void frame()?.call("open", { url }).catch(fail);

const clear = (): void => confirm({ title: t("Clear the clipboard history?"), action: t("Clear"), run: () => void call("clear").then(refresh, fail) });

/** What is on a card. */
function Inside({ clip, kind }: { clip: Clip; kind: Kind }): ReactNode {
  const text = clip.text?.trim() ?? "";
  if (kind === "picture") return <img src={fileUrl(clip.picture!)} alt="" draggable={false} />;
  if (kind === "color") return <b className="color">{text}</b>;
  if (kind === "link") {
    const { hostname, pathname, search } = new URL(text);
    return <><b>{hostname.replace(/^www\./, "")}</b><p className="path">{decodeURI(pathname + search).replace(/^\/$/, "")}</p></>;
  }
  if (kind === "files") {
    const files = clip.files!;
    return <><File size={26} strokeWidth={1.25} /><b>{nameOf(files[0]!)}</b>{files.length > 1 && <p>{t("and {count} more", { count: files.length - 1 })}</p>}</>;
  }
  return <p className={cx("said", /^[ \t]{2,}\S|[{};]\s*$/m.test(text) && "code", text.length < 28 && "short")}>{text.slice(0, 600)}</p>;
}

function Card({ clip, now }: { clip: Clip; now: number }) {
  const on = use((state) => state.on === clip.id);
  const card = useRef<HTMLDivElement>(null);
  const kind = kindOf(clip);
  const colour = kind === "color" ? clip.text!.trim() : undefined;
  useEffect(() => { if (on) card.current?.scrollIntoView({ block: "nearest", behavior: "smooth" }); }, [on]);
  return (
    <motion.div
      ref={card} layout className="place" initial={{ opacity: 0, scale: 0.92, filter: "blur(6px)" }} animate={{ opacity: 1, scale: 1, filter: "blur(0px)" }}
      exit={{ opacity: 0, scale: 0.92, filter: "blur(6px)", transition: { duration: 0.16 } }} transition={{ ...soft, filter: { duration: 0.3, ease } }}
      style={colour ? { "--colour": colour, "--on": inkOn(colour) } as CSSProperties : undefined} onPointerMove={() => { if (!on) set({ on: clip.id }); }}
    >
      {on && <motion.i className="ring" layoutId="ring" transition={snap} />}
      <Glow
        className={cx("card", kind)} label={t("Copy")} onClick={() => copy(clip)}
        onContextMenu={(event) => menuAt(event, [
          { label: t("Copy"), icon: Copy, run: () => copy(clip) },
          ...(kind === "link" ? [{ label: t("Open link"), icon: ExternalLink, run: () => open(clip.text!.trim()) }] : []),
          ...(kind === "files" ? [{ label: t("Show in Files"), icon: FolderOpen, run: () => void frame()?.call("launch", { app: "com.yuos.Files", uri: `file://${encodeURI(clip.files![0]!.replace(/\/[^/]*$/, "") || "/")}` }).catch(fail) }] : []),
          "line", { label: t("Remove"), icon: Trash2, danger: true, run: () => remove(clip) },
        ])}
      >
        <Inside clip={clip} kind={kind} />
        <small>{ago(clip.at, now)}</small>
      </Glow>
      <button type="button" className="away" aria-label={t("Remove")} onClick={() => remove(clip)}><X size={12} strokeWidth={2.25} /></button>
    </motion.div>
  );
}

function App() {
  const { clips, find, only, on } = use((state) => state);
  const [now, setNow] = useState(Date.now());
  const wall = useRef<HTMLDivElement>(null);
  const word = useDeferredValue(find).trim().toLowerCase();
  const kinds = new Set(clips?.map(kindOf));
  const shown = (clips ?? []).filter((clip) => (only === "all" || kindOf(clip) === only) && (!word || (clip.text ?? clip.files?.join(" ") ?? "").toLowerCase().includes(word)));

  useEffect(() => {
    void refresh();
    const again = (): void => { setNow(Date.now()); void refresh(); };
    frame()?.on("changed", again);
    const ticking = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(ticking);
  }, []);

  useEffect(() => { if (shown.length && !shown.some((clip) => clip.id === on)) set({ on: shown[0]!.id }); }, [shown, on]);

  useEffect(() => {
    const press = (event: KeyboardEvent): void => {
      if (document.querySelector(".popover, .veil")) return;
      const at = shown.findIndex((clip) => clip.id === on);
      const columns = getComputedStyle(wall.current!).gridTemplateColumns.split(" ").length;
      // The arrows to the sides move in what is being typed.
      const steps: Record<string, number> = { ArrowDown: columns, ArrowUp: -columns, ...(find ? {} : { ArrowRight: 1, ArrowLeft: -1 }) };
      if (event.key in steps) set({ on: shown[Math.max(0, Math.min(at + steps[event.key]!, shown.length - 1))]?.id ?? "" });
      else if (event.key === "Enter" && shown[at]) copy(shown[at]);
      else if (event.key === "Delete" && !find && shown[at]) { set({ on: (shown[at + 1] ?? shown[at - 1])?.id ?? "" }); remove(shown[at]); }
      else if (event.key === "Escape" && !find) void frame()?.call("frame.close");
      else return;
      event.preventDefault();
      event.stopPropagation();
    };
    addEventListener("keydown", press, true);
    return () => removeEventListener("keydown", press, true);
  });

  return (
    <div className="app">
      <main className="board">
        <Bar>
          <Search value={find} onChange={(find) => set({ find })} autoFocus />
          <Tool icon={Trash2} label={t("Clear the clipboard history")} disabled={!clips?.length} onClick={clear} />
        </Bar>
        {kinds.size > 1 && (
          <div className="kinds">
            <Pills items={[{ value: "all" as const, label: t("All") }, ...TITLES.filter(([kind]) => kinds.has(kind)).map(([value, title]) => ({ value, label: t(title) }))]} value={only} onChange={(only) => set({ only })} />
          </div>
        )}
        <div className="wall scroll" ref={wall}>
          <AnimatePresence initial={false} mode="popLayout">
            {shown.map((clip) => <Card key={clip.id} clip={clip} now={now} />)}
          </AnimatePresence>
        </div>
        {clips && !shown.length && <div className="none"><Empty icon={ClipboardList} title={clips.length ? t("Nothing found") : t("What you copy appears here")} /></div>}
      </main>
    </div>
  );
}

start(App);
