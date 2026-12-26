/** Scanner: a page in the middle, all of them below, and one button. */

import { Bar, Empty, Menu, Pills, Shimmer, Tool, call, cx, ease, fail, fileUrl, frame, keep, language, menuAt, say, snap, soft, start, t } from "@yuos/ui";
import { ChevronDown, FileText, RefreshCw, RotateCw, ScanLine, Trash2 } from "lucide-react";
import { AnimatePresence, Reorder, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import "./style.css";

interface Scanner {
  id: string;
  name: string;
}

interface Page {
  path: string;
  width: number;
  height: number;
  version: number;
}

const layout = frame()?.layout ?? {};
const SIZES = [{ value: "150", label: "Small" }, { value: "300", label: "Normal" }, { value: "600", label: "Fine" }];
const isGray = (mode: string): boolean => /gr[ae]y/i.test(mode);
const isColour = (mode: string): boolean => /colou?r/i.test(mode);
const isFeeder = (source: string): boolean => /adf|feeder|duplex/i.test(source);

function App() {
  const [scanners, setScanners] = useState<Scanner[] | null>(null);
  const [scanner, setScanner] = useState<string>(layout.scanner ?? "");
  const [able, setAble] = useState<{ sources: string[]; modes: string[] }>({ sources: [], modes: [] });
  const [source, setSource] = useState("");
  const [colour, setColour] = useState<boolean>(layout.colour ?? true);
  const [size, setSize] = useState<string>(layout.size ?? "300");
  const [pages, setPages] = useState<Page[]>([]);
  const [chosen, setChosen] = useState("");
  const [now, setNow] = useState<number | null>(null);
  const wanted = useRef(false);

  const look = async (): Promise<void> => {
    setScanners(null);
    try {
      const found = await call<Scanner[]>("scanners");
      setScanners(found);
      setScanner((old) => (found.some(({ id }) => id === old) ? old : found[0]?.id ?? ""));
    } catch (error) { setScanners([]); fail(error); }
  };
  useEffect(() => {
    const own = frame();
    const asked = ([link]: string[]): void => { if (link?.endsWith("/scan")) wanted.current = true; };
    own?.on("scanning", setNow);
    own?.on("open", asked);
    if (own) asked(own.files);
    void look();
  }, []);
  useEffect(() => {
    if (!scanner || !scanners) return;
    void call<typeof able>("abilities", { scanner }).then((able) => {
      setAble(able);
      setSource(able.sources[0] ?? "");
      if (wanted.current) { wanted.current = false; void scan(able, able.sources[0] ?? ""); }
    }, fail);
  }, [scanner, scanners]);

  const scan = async (has = able, from = source): Promise<void> => {
    setNow(0);
    try {
      const made = await call<Page[]>("scan", { scanner, source: from, resolution: Number(size), mode: has.modes.find(colour ? isColour : isGray) ?? "" });
      setPages((pages) => [...pages, ...made]);
      setChosen(made[made.length - 1].path);
    } catch (error) { if ((error as Error).message !== "stopped") fail(error); }
    setNow(null);
  };

  const save = async (): Promise<void> => {
    const day = new Date().toLocaleDateString("sv");
    const output = await frame()?.call("save", { name: `${t("Scan")} ${day}.pdf`, title: t("Save") });
    if (!output) return;
    try {
      await call("save", { output, pages: pages.map(({ path }) => path), resolution: Number(size) });
      setPages([]);
      void call("clear").catch(() => {});
      say(t("Saved"));
      void frame()?.call("launch", { app: "com.yuos.Files", uri: String(output).replace(/\/[^/]*$/, "") }).catch(() => {});
    } catch (error) { fail(error); }
  };

  const page = pages.find(({ path }) => path === chosen) ?? pages[pages.length - 1];
  const turn = (page: Page): void => void call<Page>("turn", { path: page.path }).then((turned) => setPages((pages) => pages.map((own) => (own.path === turned.path ? turned : own))), fail);
  const drop = (page: Page): void => setPages(pages.filter((own) => own !== page));
  const name = scanners?.find(({ id }) => id === scanner)?.name;
  const url = (page: Page): string => `${fileUrl(page.path)}?${page.version}`;

  if (scanners && !scanners.length) {
    return (
      <div className="app"><main className="board">
        <Bar title={t("Scanner")}><span className="gap" /></Bar>
        <Empty icon={ScanLine} title={t("No scanner was found")}><button type="button" className="chip" onClick={() => void look()}><RefreshCw size={13} />{t("Look again")}</button></Empty>
      </main></div>
    );
  }
  return (
    <div className="app">
      <main className="board">
        <Bar title={scanners && scanners.length > 1
          ? <Menu className="which" label={t("Scanner")} items={() => scanners.map(({ id, name }) => ({ label: name, on: id === scanner, run: () => { setScanner(id); keep({ scanner: id }); } }))}>{name}<ChevronDown size={14} /></Menu>
          : name ?? t("Scanner")}
        >
          <span className="gap" />
          {page && <><Tool icon={RotateCw} label={t("Rotate")} onClick={() => turn(page)} /><Tool icon={Trash2} label={t("Delete")} onClick={() => drop(page)} /></>}
          {pages.length > 0 && <motion.button type="button" className="primary" initial={{ scale: 0.8, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={snap} disabled={now !== null} onClick={() => void save()}>{t("Save")}</motion.button>}
        </Bar>
        <div className="desk">
          {!scanners ? <Empty icon={ScanLine} title=""><Shimmer text={t("Looking for scanners…")} /></Empty> : now !== null ? (
            <motion.div key="glass" className="paper glass" initial={{ opacity: 0, scale: 0.96 }} animate={{ opacity: 1, scale: 1 }} transition={soft}>
              <motion.i animate={{ top: `${now}%` }} transition={{ duration: 0.4, ease: "linear" }} /><b>{Math.round(now)}%</b>
            </motion.div>
          ) : page ? (
            <motion.img
              key={page.path + page.version} className="paper" src={url(page)} alt="" draggable={false} initial={{ opacity: 0, y: 26, rotate: -1.5, scale: 0.97 }} animate={{ opacity: 1, y: 0, rotate: 0, scale: 1 }} transition={{ type: "spring", stiffness: 240, damping: 26 }}
              onContextMenu={(event) => menuAt(event, [{ label: t("Rotate"), icon: RotateCw, run: () => turn(page) }, "line", { label: t("Delete"), icon: Trash2, danger: true, run: () => drop(page) }])}
            />
          ) : <Empty icon={FileText} title={isFeeder(source) ? t("Put your pages in the feeder") : t("Put a page on the glass")} />}
        </div>
        <AnimatePresence initial={false}>
          {pages.length > 1 && (
            <motion.div className="pages" initial={{ height: 0, opacity: 0 }} animate={{ height: 88, opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={soft}>
              <Reorder.Group axis="x" values={pages} onReorder={setPages}>
                {pages.map((own, index) => (
                  <Reorder.Item key={own.path} value={own} className={cx(own === page && "on")} initial={{ opacity: 0, scale: 0.6 }} animate={{ opacity: 1, scale: 1 }} transition={snap} onClick={() => setChosen(own.path)}>
                    <img src={url(own)} alt="" draggable={false} /><small>{(index + 1).toLocaleString(language())}</small>
                  </Reorder.Item>
                ))}
              </Reorder.Group>
            </motion.div>
          )}
        </AnimatePresence>
        <footer className="ways">
          <div>
            {able.modes.some(isGray) && able.modes.some(isColour) && <Pills items={[{ value: "colour", label: t("Colour") }, { value: "grey", label: t("Grey") }]} value={colour ? "colour" : "grey"} onChange={(value) => { setColour(value === "colour"); keep({ colour: value === "colour" }); }} />}
          </div>
          <motion.button
            type="button" className="go" disabled={!scanner} whileTap={{ scale: 0.94 }} transition={snap}
            onClick={() => { if (now === null) void scan(); else void call("stop").catch(fail); }}
          ><ScanLine size={18} strokeWidth={1.75} />{now === null ? (pages.length ? t("Scan another page") : t("Scan")) : t("Stop")}</motion.button>
          <div>
            {able.sources.length > 1 && <Menu className="chip" label={t("From")} end items={() => able.sources.map((own) => ({ label: isFeeder(own) ? (/duplex/i.test(own) ? t("Feeder, both sides") : t("Feeder")) : t("Glass"), on: own === source, run: () => setSource(own) }))}>{isFeeder(source) ? t("Feeder") : t("Glass")}<ChevronDown size={13} /></Menu>}
            <Pills items={SIZES.map(({ value, label }) => ({ value, label: t(label) }))} value={size} onChange={(size) => { setSize(size); keep({ size }); }} />
          </div>
        </footer>
      </main>
    </div>
  );
}

start(App);
