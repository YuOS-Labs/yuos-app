/** Passwords: the owner's passwords of websites and Apps, and SSH keys. */

import { Bar, Empty, Search, Side, Slider, Switch, Tool, call, closeSheet, confirm, cx, ease, fail, frame, language, menuAt, openSheet, say, snap, start, store, t } from "@yuos/ui";
import { AppWindow, Copy, Eye, EyeOff, Globe, KeyRound, LayoutGrid, Pencil, Plus, RefreshCw, ShieldAlert, SquareTerminal, Trash2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { type CSSProperties, useEffect, useMemo, useState } from "react";
import "./style.css";

interface Item {
  id: string;
  site: boolean;
  name: string;
  origin: string;
  user: string;
  app: string;
  changed: number;
  weak: boolean;
  reused: boolean;
}

interface Key {
  name: string;
  kind: string;
  note: string;
  public: string;
}

type Place = "all" | "sites" | "apps" | "risky" | "keys";

const app = store({ items: null as Item[] | null, keys: [] as Key[], place: "all" as Place, find: "", chosen: "" });
const { get, set, use } = app;

const TINTS = ["#4c7dff", "#12a594", "#a855f7", "#f76b15", "#e5484d", "#0091ff", "#30a46c", "#e93d82"];
const tintOf = (name: string): string => TINTS[[...name].reduce((sum, letter) => sum + letter.charCodeAt(0), 0) % TINTS.length];
const Tile = ({ name, size = 34 }: { name: string; size?: number }) => <span className="tile" style={{ "--c": tintOf(name), "--s": `${size}px` } as CSSProperties}>{name.replace(/^https?:\/\//, "")[0]?.toUpperCase()}</span>;

async function refresh(chosen?: string): Promise<void> {
  try {
    const [items, keys] = await Promise.all([call<Item[]>("items"), call<Key[]>("keys")]);
    for (const item of items) item.app = t(item.app);
    items.sort((a, b) => a.name.localeCompare(b.name) || a.user.localeCompare(b.user));
    set({ items, keys, ...(chosen ? { chosen } : {}) });
  } catch (error) { set({ items: [] }); fail(error); }
}

/** A password doesn't stay on the clipboard for longer than it is needed. */
let forgetting: ReturnType<typeof setTimeout>;
async function copy(text: string, secret = false): Promise<void> {
  await (secret ? frame()?.call("copy_secret", { text }) : navigator.clipboard.writeText(text));
  clearTimeout(forgetting);
  say(secret ? t("Copied for one minute") : t("Copied"));
  if (secret) forgetting = setTimeout(() => void navigator.clipboard.readText().then((now) => { if (now === text) void navigator.clipboard.writeText(""); }), 60_000);
}

/** Yu OS asks for the owner's own password first. Nothing happens when they cancel. */
const withSecret = (item: Item, take: (secret: string) => void): void =>
  void call<string | null>("secret", { id: item.id, reason: t("Enter your sign-in password to see your saved passwords.") }).then((secret) => { if (secret !== null) take(secret); }, fail);

const copySecret = (item: Item): void => withSecret(item, (secret) => void copy(secret, true));
const edit = (item: Item): void => withSecret(item, (password) => openSheet(<Edit id={item.id} site={item.origin} user={item.user} password={password} />));

const remove = (item: Item): void => confirm({
  title: t("Delete {name}?", { name: item.name }), text: item.site ? t("The browser won't fill it in anymore.") : t("The App it belongs to may ask you to sign in again."), action: t("Delete"),
  run: () => void call("delete", { id: item.id }).then(() => refresh("none"), fail),
});

const choices = (item: Item) => [
  ...(item.user ? [{ label: t("Copy the user name"), icon: Copy, run: () => void copy(item.user) }] : []),
  { label: t("Copy the password"), icon: KeyRound, run: () => copySecret(item) },
  "line" as const,
  { label: t("Delete"), icon: Trash2, danger: true, run: () => remove(item) },
];

function asked([link]: string[]): void {
  if (!link?.includes("://")) return;
  const { pathname, searchParams } = new URL(link.replace("yuos-app:", "https:"));
  if (pathname === "/new") openSheet(<Edit site={searchParams.get("site") ?? ""} user={searchParams.get("username") ?? ""} />);
  else set({ place: "all", find: searchParams.get("query") ?? "", chosen: "" });
}

function App() {
  const { items, keys, place, find, chosen } = use((state) => state);
  useEffect(() => {
    const own = frame();
    own?.on("open", asked);
    void refresh().then(() => { if (own) asked(own.files); });
    const back = (): void => void refresh();
    addEventListener("focus", back);
    return () => removeEventListener("focus", back);
  }, []);
  const risky = items?.filter(({ weak, reused }) => weak || reused) ?? [];
  const shown = useMemo(() => {
    const word = find.trim().toLowerCase();
    return items?.filter((item) => (place === "sites" ? item.site : place === "apps" ? !item.site : place === "risky" ? item.weak || item.reused : true) && (!word || `${item.name} ${item.user} ${item.app}`.toLowerCase().includes(word))) ?? [];
  }, [items, place, find]);
  const item = shown.find(({ id }) => id === chosen) ?? shown[0];
  return (
    <div className="app">
      <Side
        head={t("Passwords")} value={place} onChange={(place) => set({ place, chosen: "", find: "" })}
        items={[
          { value: "all", label: t("All"), icon: LayoutGrid, count: items?.length }, { value: "sites", label: t("Websites"), icon: Globe, count: items?.filter(({ site }) => site).length },
          { value: "apps", label: t("Apps"), icon: AppWindow, count: items?.filter(({ site }) => !site).length }, { value: "risky", label: t("Change these"), icon: ShieldAlert, count: risky.length || undefined },
          { value: "keys", label: t("SSH keys"), icon: SquareTerminal, count: keys.length },
        ]}
      />
      <main className="board">
        <Bar>
          {place !== "keys" && <Search value={find} onChange={(find) => set({ find })} />}
          <span className="gap" />
          <Tool icon={Plus} label={place === "keys" ? t("New key") : t("New password")} size={18} onClick={() => openSheet(place === "keys" ? <NewKey /> : <Edit />)} />
        </Bar>
        {place === "keys" ? <Keys keys={keys} /> : !items ? null : !shown.length ? (
          <Empty icon={place === "risky" ? ShieldAlert : KeyRound} title={find ? t("Nothing found") : place === "risky" ? t("All your passwords are strong") : t("No passwords yet")} />
        ) : (
          <div className="pair">
            <div className="rows scroll">
              {shown.map((own) => (
                <button key={own.id} type="button" className={cx(own.id === item?.id && "on")} onClick={() => set({ chosen: own.id })} onContextMenu={(event) => menuAt(event, choices(own))}>
                  {own.id === item?.id && <motion.i layoutId="row" transition={snap} />}
                  <Tile name={own.name} /><span><b>{own.name}</b><small>{own.user || own.app}</small></span>
                  {(own.weak || own.reused) && <em />}
                </button>
              ))}
            </div>
            <AnimatePresence mode="wait" initial={false}>{item && <Detail key={item.id} item={item} />}</AnimatePresence>
          </div>
        )}
      </main>
    </div>
  );
}

const NOISE = "abcdefghkmnpqrstuvwxyzACDEFGHJKLMNPQRTUVWXY3479#%&*?";

/** Dots that turn into the password, letter by letter out of a scramble, and back. */
function Secret({ text }: { text: string | null }) {
  const [shown, setShown] = useState("••••••••••••");
  useEffect(() => {
    if (text === null) return setShown("••••••••••••");
    let step = 0;
    const timer = setInterval(() => {
      step += Math.max(0.6, text.length / 26);
      setShown([...text].map((letter, index) => (index < step ? letter : NOISE[Math.floor(Math.random() * NOISE.length)])).join(""));
      if (step >= text.length) clearInterval(timer);
    }, 24);
    return () => clearInterval(timer);
  }, [text]);
  return <code className={cx(text === null && "dots")}>{shown}</code>;
}

function Detail({ item }: { item: Item }) {
  const [secret, setSecret] = useState<string | null>(null);
  const when = new Intl.DateTimeFormat(language(), { dateStyle: "long" }).format(item.changed * 1000);
  const show = (): void => { if (secret !== null) setSecret(null); else withSecret(item, setSecret); };
  return (
    <motion.section className="detail scroll" initial={{ opacity: 0, x: 12, filter: "blur(5px)" }} animate={{ opacity: 1, x: 0, filter: "blur(0px)" }} exit={{ opacity: 0, transition: { duration: 0.08 } }} transition={{ duration: 0.28, ease }}>
      <header>
        <Tile name={item.name} size={58} />
        <div><h2>{item.name}</h2><small>{t("Changed on {date}", { date: when })}</small></div>
        <span className="gap" />
        {item.site && <Tool icon={Pencil} label={t("Edit")} onClick={() => edit(item)} />}
        <Tool icon={Trash2} label={t("Delete")} onClick={() => remove(item)} />
      </header>
      {(item.weak || item.reused) && <p className="risk"><ShieldAlert size={16} strokeWidth={1.75} />{item.reused ? t("You use this password on more than one site.") : t("This password is easy to guess.")}</p>}
      <dl>
        {item.user ? <div><dt>{t("User name")}</dt><dd>{item.user}</dd><Tool icon={Copy} label={t("Copy")} size={15} onClick={() => void copy(item.user)} /></div>
          : item.site && <div><dt>{t("User name")}</dt><dd><button type="button" className="add" onClick={() => edit(item)}>{t("Add")}</button></dd></div>}
        <div><dt>{t("Password")}</dt><dd><Secret text={secret} /></dd><Tool icon={secret === null ? Eye : EyeOff} label={secret === null ? t("Show") : t("Hide")} size={15} onClick={show} /><Tool icon={Copy} label={t("Copy")} size={15} onClick={() => copySecret(item)} /></div>
        {item.site ? <div><dt>{t("Website")}</dt><dd><button type="button" onClick={() => void frame()?.call("open", { url: item.origin }).catch(fail)}>{item.origin.replace(/^https?:\/\//, "")}</button></dd></div>
          : item.app && <div><dt>App</dt><dd>{item.app}</dd></div>}
      </dl>
    </motion.section>
  );
}

const STRENGTHS = ["Very weak", "Weak", "Fair", "Strong", "Very strong"];

function Edit({ id, site: oldSite = "", user: oldUser = "", password: old = "" }: { id?: string; site?: string; user?: string; password?: string }) {
  const [site, setSite] = useState(oldSite);
  const [user, setUser] = useState(oldUser);
  const [password, setPassword] = useState(old);
  // The browser didn't catch the name, so that is what is missing.
  const nameless = Boolean(oldSite) && !oldUser;
  const save = async (): Promise<void> => {
    try {
      const made = await call<{ id: string }>("save", { id, site, username: user, password });
      closeSheet();
      set({ place: "all", find: "" });
      await refresh(made.id);
    } catch (error) { fail(error); }
  };
  return (
    <form className="edit" onSubmit={(event) => { event.preventDefault(); void save(); }}>
      <h2>{id ? t("Edit") : t("New password")}</h2>
      <input className="field" autoFocus={!nameless} value={site} placeholder={t("Website")} spellCheck={false} onChange={(event) => setSite(event.target.value)} />
      <input className="field" autoFocus={nameless} value={user} placeholder={t("User name or email")} spellCheck={false} onChange={(event) => setUser(event.target.value)} />
      {id ? <input className="field secret" value={password} placeholder={t("Password")} spellCheck={false} onChange={(event) => setPassword(event.target.value)} /> : <Maker password={password} onChange={setPassword} />}
      <footer><button type="button" className="chip" onClick={closeSheet}>{t("Cancel")}</button><button type="submit" className="primary" disabled={!site.trim() || !password}>{t("Save")}</button></footer>
    </form>
  );
}

/** Makes a password for a new account. One that a site already has is only written down. */
function Maker({ password, onChange }: { password: string; onChange: (password: string) => void }) {
  const [length, setLength] = useState(20);
  const [signs, setSigns] = useState(true);
  const [strong, setStrong] = useState(0);
  const make = (length: number, signs: boolean): void => void call<string>("generate", { length, signs }).then(onChange, fail);
  useEffect(() => make(length, signs), []);
  useEffect(() => { void call<number>("strength", { password }).then(setStrong, () => {}); }, [password]);
  return (
    <>
      <div className="made">
        <textarea value={password} rows={1} spellCheck={false} aria-label={t("Password")} onChange={(event) => onChange(event.target.value.replace(/\n/g, ""))} />
        <Tool icon={RefreshCw} label={t("Another one")} size={14} onClick={() => make(length, signs)} />
        <span className="strength">{[0, 1, 2, 3].map((at) => <motion.i key={at} animate={{ backgroundColor: strong > at ? ["#e5484d", "#e5484d", "#f5a623", "#30a46c", "#30a46c"][strong] : "rgb(128 128 128 / 0.18)" }} transition={{ duration: 0.25, delay: at * 0.03 }} />)}<small>{password && t(STRENGTHS[strong])}</small></span>
      </div>
      <div className="knobs">
        <Slider label={t("Length")} value={length} min={8} max={40} onChange={(length) => { setLength(length); make(length, signs); }} /><small>{length}</small>
        <span className="gap" /><small>{t("Signs")}</small><Switch label={t("Signs")} on={signs} onChange={(signs) => { setSigns(signs); make(length, signs); }} />
      </div>
    </>
  );
}

function Keys({ keys }: { keys: Key[] }) {
  if (!keys.length) return <Empty icon={SquareTerminal} title={t("No SSH keys yet")}><button type="button" className="chip" onClick={() => openSheet(<NewKey />)}>{t("New key")}</button></Empty>;
  return (
    <div className="keys scroll">
      {keys.map((key, index) => (
        <motion.div key={key.name} initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.34, ease, delay: index * 0.04 }}>
          <KeyRound size={18} strokeWidth={1.6} /><span><b>{key.name}</b><small>{[key.kind, key.note].filter(Boolean).join(" · ")}</small></span>
          <button type="button" className="chip" onClick={() => void copy(key.public)}><Copy size={13} />{t("Copy the public key")}</button>
        </motion.div>
      ))}
    </div>
  );
}

function NewKey() {
  const [name, setName] = useState("id_ed25519");
  const make = (): void => void call("new_key", { name: name.trim() }).then(() => { closeSheet(); return refresh(); }, fail);
  return (
    <form className="edit" onSubmit={(event) => { event.preventDefault(); make(); }}>
      <h2>{t("New key")}</h2>
      <input className="field" autoFocus value={name} aria-label={t("Name")} spellCheck={false} onChange={(event) => setName(event.target.value)} />
      <footer><button type="button" className="chip" onClick={closeSheet}>{t("Cancel")}</button><button type="submit" className="primary" disabled={!name.trim()}>{t("Create")}</button></footer>
    </form>
  );
}

start(App);
