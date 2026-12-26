/** Fonts: a wall of what is installed, one of them up close, and characters to copy. */

import { Bar, Empty, Glow, Search, Side, Slider, Tool, call, confirm, cx, ease, fail, fileUrl, frame, keep, language, menuAt, say, snap, soft, start, store, t } from "@yuos/ui";
import { ArrowLeft, ArrowRight, Copy, FolderOpen, Hash, Languages, Smile, SquareCode, Sigma, Trash2, Type, User } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { type CSSProperties, useDeferredValue, useEffect, useMemo, useState } from "react";
import EMOJI from "./emoji.json";
import "./style.css";

interface Style {
  name: string;
  file: string;
  weight: number;
  slanted: boolean;
}

interface Family {
  name: string;
  own: string;
  languages: string[];
  even: boolean;
  styles: Style[];
  variable: boolean;
  mine: boolean;
}

/** A font file that was opened. */
interface Loose {
  path: string;
  name: string;
  style: string;
  weight: number;
  slanted: boolean;
  installed: boolean;
}

type Place = "all" | "chinese" | "even" | "mine" | "emoji" | "symbols";

const app = store({
  families: null as Family[] | null, place: "all" as Place, find: "", sample: "", size: (frame()?.layout.size as number) ?? 34, open: null as string | null, loose: null as Loose | null,
});
const { get, set, use } = app;

const chinese = (): boolean => language().startsWith("zh");
const titleOf = (family: Family): string => (chinese() ? family.own : family.name);

/** Something that a font can show, in its own language. */
const SAMPLES: [string, string][] = [
  ["zh-cn", "永和九年"], ["zh-tw", "歲在癸丑"], ["zh-hk", "歲在癸丑"], ["ja", "いろはにほ"], ["ko", "다람쥐 헌"], ["en", "Hamburgefonstiv"], ["ar", "نص حكيم له سر"], ["he", "דג סקרן שט בים"], ["hi", "ऋषियों को सताने"], ["th", "เป็นมนุษย์สุด"],
  ["bn", "আমি বাংলায়"], ["ta", "யாமறிந்த"], ["te", "తెలుగు లిపి"], ["ka", "ქართული ენა"], ["hy", "Հայերեն լեզու"], ["am", "አማርኛ ፊደል"], ["km", "អក្សរខ្មែរ"], ["lo", "ພາສາລາວ"], ["my", "မြန်မာစာ"], ["si", "සිංහල අකුරු"], ["gu", "ગુજરાતી લિપિ"], ["pa", "ਗੁਰਮੁਖੀ ਲਿਪੀ"], ["kn", "ಕನ್ನಡ ಲಿಪಿ"], ["ml", "മലയാളം ലിപി"], ["or", "ଓଡ଼ିଆ ଲିପି"], ["bo", "བོད་ཡིག"],
];
const sampleOf = ({ languages, name }: Family): string => (/emoji/i.test(name) ? "😀🌿🍊🚀" : SAMPLES.find(([language]) => languages.includes(language))?.[1] ?? name);
const isChinese = ({ languages }: Family): boolean => languages.some((language) => language.startsWith("zh"));

/** Simplified Chinese comes first where that is read, then the rest of Chinese. */
const rank = (family: Family): number => (!chinese() ? 0 : / SC$/.test(family.name) ? 0 : isChinese(family) ? 1 : 2);

/** Fonts of the owner's own are taken from their files: a running page doesn't notice new ones. */
const loaded = new Set<string>();
function face(name: string, file: string, weight = 400, slanted = false): void {
  const key = `${name} ${file}`;
  if (loaded.has(key)) return;
  loaded.add(key);
  const own = new FontFace(name, `url("${fileUrl(file)}")`, { weight: String(weight), style: slanted ? "italic" : "normal" });
  void own.load().then(() => document.fonts.add(own), () => {});
}

async function refresh(): Promise<void> {
  try {
    const families = await call<Family[]>("families");
    for (const family of families) if (family.mine) for (const style of family.styles) face(family.name, style.file, style.weight, style.slanted);
    set({ families });
  } catch (error) { fail(error); }
}

async function opened([path]: string[]): Promise<void> {
  if (!path) return;
  try {
    const loose = await call<Loose>("read", { path });
    face(`Opened ${loose.path}`, loose.path, loose.weight, loose.slanted);
    set({ loose, open: null });
  } catch (error) { fail(error); }
}

const install = async (loose: Loose): Promise<void> => {
  try {
    await call("install", { path: loose.path });
    await refresh();
    set({ loose: null, open: loose.name });
    say(t("Installed"));
  } catch (error) { fail(error); }
};

const pick = async (): Promise<void> => {
  const path = await frame()?.call("pick", { title: t("Open a font") });
  if (path) await opened([path]);
};

const remove = (family: Family): void => confirm({
  title: t("Remove {name}?", { name: titleOf(family) }), text: t("It goes to the Trash."), action: t("Remove"),
  run: () => void call("remove", { paths: [...new Set(family.styles.map(({ file }) => file))] }).then(() => { set({ open: null }); return refresh(); }, fail),
});

const copy = (text: string): void => void navigator.clipboard.writeText(text).then(() => say(t("Copied {text}", { text })));

function App() {
  const { place, families, open, loose } = use((state) => state);
  useEffect(() => {
    const own = frame();
    own?.on("open", (files) => void opened(files));
    void refresh();
    if (own?.files.length) void opened(own.files);
  }, []);
  const count = (fits: (family: Family) => boolean) => families?.filter(fits).length;
  const family = families?.find(({ name }) => name === open);
  return (
    <div className="app">
      <Side
        head={<>{t("Fonts")}<span className="gap" /><Tool icon={FolderOpen} label={t("Open a font")} onClick={() => void pick()} /></>}
        value={place} onChange={(place) => set({ place, open: null, loose: null, find: "" })}
        items={[
          { value: "all", label: t("All fonts"), icon: Type, count: families?.length }, { value: "chinese", label: t("Chinese"), icon: Languages, count: count(isChinese) },
          { value: "even", label: t("Monospaced"), icon: SquareCode, count: count(({ even }) => even) }, { value: "mine", label: t("Added by you"), icon: User, count: count(({ mine }) => mine) },
          { value: "emoji", label: t("Emoji"), icon: Smile }, { value: "symbols", label: t("Symbols"), icon: Sigma },
        ]}
      />
      <main className="board">
        {place === "emoji" ? <Emoji /> : place === "symbols" ? <Symbols /> : <Wall />}
        <AnimatePresence>
          {family && <Close key={family.name} title={titleOf(family)} onMenu={family.mine ? () => remove(family) : undefined} onBack={() => set({ open: null })}><Specimen name={family.name} styles={family.styles} variable={family.variable} sample={sampleOf(family)} /></Close>}
          {loose && (
            <Close key={loose.path} title={loose.name} onBack={() => set({ loose: null })} action={loose.installed ? undefined : <button type="button" className="primary" onClick={() => void install(loose)}>{t("Install")}</button>}>
              <Specimen name={`Opened ${loose.path}`} styles={[{ name: loose.style, file: loose.path, weight: loose.weight, slanted: loose.slanted }]} variable={false} sample={chinese() ? "永和九年 Aa" : "Hamburgefonstiv"} />
            </Close>
          )}
        </AnimatePresence>
      </main>
    </div>
  );
}

function Wall() {
  const { families, place, find, sample, size } = use((state) => state);
  const wanted = useDeferredValue(find).trim().toLowerCase();
  const shown = useMemo(() => families?.filter((family) => (
    (place === "all" || (place === "chinese" && isChinese(family)) || (place === "even" && family.even) || (place === "mine" && family.mine))
    && (!wanted || family.name.toLowerCase().includes(wanted) || family.own.toLowerCase().includes(wanted))
  )).sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name)), [families, place, wanted]);
  return (
    <>
      <Bar>
        <Search value={find} onChange={(find) => set({ find })} />
        <input className="sample" value={sample} placeholder={t("Type to try them out")} aria-label={t("Type to try them out")} spellCheck={false} onChange={(event) => set({ sample: event.target.value })} />
        <Slider label={t("Size")} value={size} min={18} max={72} onChange={(size) => { set({ size }); keep({ size }); }} />
      </Bar>
      {shown?.length === 0 && (wanted ? <Empty icon={Type} title={t("Nothing found")} /> : <Empty icon={Type} title={t("Fonts you add are kept here")}><button type="button" className="chip" onClick={() => void pick()}>{t("Open a font")}</button></Empty>)}
      <div className="wall scroll">
        <div className="cards" style={{ "--size": `${size}px`, gridTemplateColumns: `repeat(auto-fill, minmax(${Math.min(420, 150 + size * 2.6)}px, 1fr))` } as CSSProperties}>
          {shown?.map((family, index) => (
            <motion.div key={family.name} initial={index < 24 ? { opacity: 0, y: 12, filter: "blur(6px)" } : false} animate={{ opacity: 1, y: 0, filter: "blur(0px)" }} transition={{ duration: 0.4, ease, delay: Math.min(index, 24) * 0.018 }}>
              <Glow
                className="card" label={titleOf(family)} onClick={() => set({ open: family.name })}
                onContextMenu={(event) => menuAt(event, [{ label: t("Copy the name"), icon: Copy, run: () => copy(family.name) }, ...(family.mine ? ["line" as const, { label: t("Remove"), icon: Trash2, danger: true, run: () => remove(family) }] : [])])}
              >
                <span className="show" style={{ fontFamily: `"${family.name}"` }}>{sample || sampleOf(family)}</span>
                <span className="named"><b>{titleOf(family)}</b>{family.styles.length > 1 && <small>{family.styles.length}</small>}</span>
              </Glow>
            </motion.div>
          ))}
        </div>
      </div>
    </>
  );
}

/** What covers the wall while one font is looked at. */
function Close({ title, onBack, onMenu, action, children }: { title: string; onBack: () => void; onMenu?: () => void; action?: React.ReactNode; children: React.ReactNode }) {
  useEffect(() => {
    const press = (event: KeyboardEvent): void => { if (event.key === "Escape") onBack(); };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  });
  return (
    <motion.section className="close" initial={{ opacity: 0, scale: 0.98, filter: "blur(8px)" }} animate={{ opacity: 1, scale: 1, filter: "blur(0px)" }} exit={{ opacity: 0, scale: 0.985, transition: { duration: 0.14 } }} transition={{ duration: 0.3, ease }}>
      <Bar title={<><button type="button" className="tool" aria-label={t("Back")} title={t("Back")} onClick={onBack}><ArrowLeft size={17} strokeWidth={1.75} /></button>{title}</>}>
        <span className="gap" />{action}{onMenu && <Tool icon={Trash2} label={t("Remove")} onClick={onMenu} />}
      </Bar>
      {children}
    </motion.section>
  );
}

function Specimen({ name, styles, variable, sample }: { name: string; styles: Style[]; variable: boolean; sample: string }) {
  const usual = styles.reduce((best, style) => (Math.abs(style.weight - 400) + (style.slanted ? 500 : 0) < Math.abs(best.weight - 400) + (best.slanted ? 500 : 0) ? style : best));
  const [style, setStyle] = useState(usual);
  const [weight, setWeight] = useState(usual.weight);
  const [size, setSize] = useState(72);
  const [text, setText] = useState(get().sample || sample);
  const [ranges, setRanges] = useState<[number, number][]>([]);
  useEffect(() => { void call<[number, number][]>("characters", { path: style.file }).then(setRanges, () => {}); }, [style.file]);
  const letters = useMemo(() => {
    const found: string[] = [];
    for (const [from, to] of ranges) for (let at = Math.max(from, 33); at <= to && found.length < 1200; at++) if (!(at >= 0x7f && at < 0xa1)) found.push(String.fromCodePoint(at));
    return found;
  }, [ranges]);
  const look = { fontFamily: `"${name}"`, fontWeight: weight, fontStyle: style.slanted ? "italic" : "normal" } as CSSProperties;
  return (
    <div className="specimen scroll">
      <textarea className="try" style={{ ...look, fontSize: size }} value={text} rows={1} spellCheck={false} aria-label={t("Type to try them out")} onChange={(event) => setText(event.target.value)} />
      <div className="knobs">
        <Slider label={t("Size")} value={size} min={14} max={180} onChange={setSize} />
        {variable && <><Slider label={t("Weight")} value={weight} min={styles[0].weight} max={Math.max(...styles.map(({ weight }) => weight))} onChange={setWeight} /><small>{weight}</small></>}
      </div>
      {styles.length > 1 && (
        <div className="styles">
          {styles.map((own) => (
            <button key={own.file + own.name} type="button" className={cx(own === style && "on")} onClick={() => { setStyle(own); setWeight(own.weight); }}>
              {own === style && <motion.i layoutId="style" transition={snap} />}
              <span style={{ fontFamily: `"${name}"`, fontWeight: own.weight, fontStyle: own.slanted ? "italic" : "normal" }}>{own.name}</span>
            </button>
          ))}
        </div>
      )}
      <Letters letters={letters} look={look} />
    </div>
  );
}

/** A grid of characters; one that is pressed is copied. */
function Letters({ letters, look }: { letters: string[]; look?: CSSProperties }) {
  const [over, setOver] = useState<{ letter: string; name: string } | null>(null);
  const point = (letter: string): void => {
    setOver({ letter, name: "" });
    void call<string[]>("names", { text: letter }).then(([name]) => setOver((over) => (over?.letter === letter ? { letter, name } : over)), () => {});
  };
  return (
    <>
      <div className="letters" style={look} onPointerLeave={() => setOver(null)}>
        {letters.map((letter) => <button key={letter} type="button" aria-label={letter} onPointerEnter={() => point(letter)} onClick={() => copy(letter)}>{letter}</button>)}
      </div>
      <AnimatePresence>
        {over && (
          <motion.div className="lens" initial={{ opacity: 0, y: 20, scale: 0.9 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 14, scale: 0.95 }} transition={soft}>
            <b style={look}>{over.letter}</b><span>{over.name}<small>U+{over.letter.codePointAt(0)!.toString(16).toUpperCase().padStart(4, "0")}</small></span>
          </motion.div>
        )}
      </AnimatePresence>
    </>
  );
}

// ---- Characters

type Emoji = [emoji: string, group: number, english: string, chinese: string];
const GROUPS: Record<number, string> = { 0: "Smileys", 1: "People", 3: "Nature", 4: "Food", 5: "Travel", 6: "Activities", 7: "Objects", 8: "Signs", 9: "Flags" };
const isKept = (used: unknown): used is string[] => Array.isArray(used);

function useRecent(name: string): [string[], (letter: string) => void] {
  const [recent, setRecent] = useState<string[]>(isKept(frame()?.layout[name]) ? frame()!.layout[name] : []);
  return [recent, (letter) => {
    copy(letter);
    const next = [letter, ...recent.filter((own) => own !== letter)].slice(0, 24);
    setRecent(next);
    keep({ [name]: next });
  }];
}

function Emoji() {
  const find = use((state) => state.find);
  const [recent, take] = useRecent("emoji");
  const words = useDeferredValue(find).trim().toLowerCase().split(/\s+/).filter(Boolean);
  const all = EMOJI as unknown as Emoji[];
  const found = useMemo(() => (words.length ? all.filter(([, , english, chinese]) => words.every((word) => english.includes(word) || chinese.includes(word))) : null), [words.join(" ")]);
  const tile = (emoji: string) => <motion.button key={emoji} type="button" aria-label={emoji} whileHover={{ scale: 1.28 }} whileTap={{ scale: 0.9 }} transition={snap} onClick={() => take(emoji)}>{emoji}</motion.button>;
  return (
    <>
      <Bar><Search value={find} onChange={(find) => set({ find })} autoFocus /><span className="gap" /></Bar>
      <div className="wall scroll">
        {found ? (found.length ? <div className="emoji">{found.slice(0, 300).map(([emoji]) => tile(emoji))}</div> : <Empty icon={Smile} title={t("Nothing found")} />) : (
          <>
            {recent.length > 0 && <><h3>{t("Recent")}</h3><div className="emoji">{recent.map(tile)}</div></>}
            {Object.entries(GROUPS).map(([group, name]) => <section key={group}><h3>{t(name)}</h3><div className="emoji">{all.filter((emoji) => emoji[1] === Number(group)).map(([emoji]) => tile(emoji))}</div></section>)}
          </>
        )}
      </div>
    </>
  );
}

const span = (from: number, to: number): string => Array.from({ length: to - from + 1 }, (_, index) => String.fromCodePoint(from + index)).join("");
const SIGNS: [string, string][] = [
  ["Punctuation", "“”‘’«»‹›„‚–—…·•‣†‡§¶©®™℠°′″‰‱№※「」『』【】〔〕《》〈〉、。・〜"], ["Currency", "$€£¥₩₹₽₺₫฿₿¢₴₱₦₪₡₲₵₸₮"], ["Arrows", `${span(0x2190, 0x21ff)}${span(0x27f0, 0x27ff)}`],
  ["Maths", `±×÷−≠≈≤≥${span(0x2200, 0x22ff)}`], ["Numbers", `${span(0x2460, 0x2473)}${span(0x2776, 0x277f)}½⅓⅔¼¾⅛⅜⅝⅞⁰¹²³⁴⁵⁶⁷⁸⁹₀₁₂₃₄₅₆₇₈₉ⅠⅡⅢⅣⅤⅥⅦⅧⅨⅩⅪⅫ`], ["Greek", `${span(0x391, 0x3a1)}${span(0x3a3, 0x3a9)}${span(0x3b1, 0x3c9)}`],
  ["Shapes", `${span(0x25a0, 0x25ff)}★☆✦✧✩✪✫✬✭✮✯`], ["Ticks and marks", "✓✔✗✘✕✖☐☑☒♠♣♥♦♤♧♡♢♩♪♫♬♭♮♯☀☁☂☃☎☏☕☯☮☭⚐⚑⚓⚔⚖⚙⚛⚜⚠⚡⌘⌥⌃⇧⇪⏎⌫⌦⎋⏏"], ["Accented letters", `${span(0xc0, 0xd6)}${span(0xd8, 0xf6)}${span(0xf8, 0x17f)}`], ["Pinyin", "āáǎàōóǒòēéěèīíǐìūúǔùǖǘǚǜüêńňǹḿ"],
];

function Symbols() {
  const find = use((state) => state.find);
  const [found, setFound] = useState<string[] | null>(null);
  const word = useDeferredValue(find).trim().toLowerCase();
  const all = useMemo(() => [...new Set(SIGNS.flatMap(([, signs]) => [...signs]))], []);
  const [names, setNames] = useState<string[]>([]);
  useEffect(() => { void call<string[]>("names", { text: all.join("") }).then(setNames, fail); }, []);
  useEffect(() => {
    const code = word.match(/^u\+?([0-9a-f]{2,6})$/)?.[1];
    if (!word) setFound(null);
    else if (code) setFound([String.fromCodePoint(Math.min(0x10ffff, Number.parseInt(code, 16)))]);
    else setFound(all.filter((sign, index) => sign === word || names[index]?.includes(word) || SIGNS.some(([name, signs]) => signs.includes(sign) && t(name).toLowerCase().includes(word))));
  }, [word, names]);
  return (
    <>
      <Bar><Search value={find} onChange={(find) => set({ find })} autoFocus /><span className="gap" /></Bar>
      <div className="wall scroll">
        {found ? (found.length ? <Letters letters={found} /> : <Empty icon={Hash} title={t("Nothing found")} />) : SIGNS.map(([name, signs]) => <section key={name}><h3>{t(name)}</h3><Letters letters={[...new Set(signs)]} /></section>)}
      </div>
    </>
  );
}

start(App);
