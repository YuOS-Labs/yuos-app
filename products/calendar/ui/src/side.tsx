/** The side: a month to jump with, what is next, the calendars and the Workspaces. */

import { AnimatePresence, motion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { type List, type Provider, call, frame, message, t } from "./api.ts";
import { formatTime, timeRange } from "./dates.ts";
import { Palette } from "./event-card.tsx";
import { Icon, type IconName } from "./icons.tsx";
import { COLORS, type Item } from "./items.ts";
import { MiniMonth } from "./mini.tsx";
import { type Choice, Choices, Menu, Pills, Popover, Shimmer, Tool, cx, ease, soft } from "./parts.tsx";
import { deleteList, fail, openEvent, perform, readSpaces, refresh, saveList, say, set, show, useItems, useStore } from "./store.ts";
import { JoinButton, until } from "./views/far.tsx";
import { useNow } from "./views/time.tsx";

export function Side() {
  const day = useStore((state) => state.day);
  const view = useStore((state) => state.view);
  const items = useItems();
  const busy = useMemo(() => {
    const days = new Set<number>();
    for (const item of items) if (item.event) for (let one = Math.max(item.first, day - 400); one <= Math.min(item.last, day + 400); one += 1) days.add(one);
    return days;
  }, [items, day]);
  return (
    <nav className="side">
      <MiniMonth day={day} week={view === "week"} busy={busy} onPick={(day) => show({ day, view: view === "year" ? "month" : view })} />
      <Next items={items} />
      <div className="side-scroll">
        <Calendars />
        <Workspaces />
      </div>
    </nav>
  );
}

/** What is on now or comes next today, and how long until then. */
function Next({ items }: { items: Item[] }) {
  const now = useNow();
  const next = items
    .filter((item) => item.event && !item.allDay && !item.ghost && item.end > now && item.start.getTime() < now.getTime() + 24 * 36e5 && item.event.response !== "declined")
    .sort((a, b) => Math.abs(a.start.getTime() - now.getTime()) - Math.abs(b.start.getTime() - now.getTime()))[0];
  const on = next && next.start <= now;
  const share = on ? (now.getTime() - next.start.getTime()) / (next.end.getTime() - next.start.getTime()) : 0;
  return (
    <AnimatePresence mode="popLayout" initial={false}>
      {next && (
        <motion.div
          key={next.key} className={cx("next", on && "on")} style={{ "--c": next.color } as never} role="button" tabIndex={0}
          initial={{ opacity: 0, y: 10, filter: "blur(4px)" }} animate={{ opacity: 1, y: 0, filter: "blur(0px)" }} exit={{ opacity: 0, y: -10, filter: "blur(4px)" }} transition={{ duration: 0.4, ease }}
          whileTap={{ scale: 0.985 }} onClick={() => { show({ day: next.first, view: "week" }); setTimeout(() => openEvent(next.event!), 380); }}
        >
          <small className="pulse"><i />{on ? t("until {time}", { time: formatTime(next.end) }) : until(next.start, now)}</small>
          <strong>{next.title || t("New event")}</strong>
          <span>{[timeRange(next.start, next.end), next.event?.location].filter(Boolean).join(" · ")}</span>
          <JoinButton event={next.event!} small />
          {on && <motion.i className="progress" initial={false} animate={{ scaleX: share }} transition={{ duration: 1, ease }} />}
        </motion.div>
      )}
    </AnimatePresence>
  );
}

const ICONS: Record<Provider, IconName> = { local: "calendar", google: "globe", outlook: "globe", caldav: "globe", feed: "link" };

function Calendars() {
  const all = useStore((state) => state.lists);
  const hides = useStore((state) => state.hides);
  const lists = all.filter((list) => !hides?.(list));
  const accounts = useStore((state) => state.accounts);
  const signIn = useStore((state) => state.signIn);
  const [adding, setAdding] = useState<"" | "calendar" | "account">("");
  const plus = useRef<HTMLButtonElement>(null);
  const groups = [{ id: "", name: t("Calendars"), trouble: "" }, ...accounts].map((account) => ({ account, own: lists.filter((list) => list.account === account.id) }));

  useEffect(() => {
    const follow = (event: Event): void => { setAdding("account"); setTimeout(() => dispatchEvent(new CustomEvent("calendar-address", { detail: (event as CustomEvent).detail })), 100); };
    addEventListener("calendar-follow", follow);
    return () => removeEventListener("calendar-follow", follow);
  }, []);

  return (
    <>
      {groups.map(({ account, own }) => (
        <section key={account.id}>
          <h3>
            <span title={account.trouble || undefined}>{account.name}</span>
            {account.trouble && <button type="button" className="trouble" title={account.trouble} onClick={() => void perform("sync", {})}><Icon name="refresh" size={12} /></button>}
            {account.id ? <AccountMenu id={account.id} name={account.name} /> : (
              <button ref={plus} type="button" className={cx("tool", adding && "on")} aria-label={t("Add")} onClick={() => setAdding(adding ? "" : "calendar")}><Icon name="plus" size={14} /></button>
            )}
          </h3>
          {own.map((list) => <Calendar key={list.id} list={list} only={lists.filter((other) => other.visible).length === 1 && list.visible} />)}
        </section>
      ))}
      {signIn && (
        <p className={cx("signing", signIn.error && "bad")}>
          {signIn.error ?? <Shimmer text={t("Finish signing in in your browser…")} />}
        </p>
      )}
      <AnimatePresence>
        {adding && (
          <Popover anchor={() => plus.current} sides={["right", "bottom"]} onClose={() => setAdding("")} className="menu add-panel">
            <AddPanel start={adding} onDone={() => setAdding("")} />
          </Popover>
        )}
      </AnimatePresence>
    </>
  );
}

function AccountMenu({ id, name }: { id: string; name: string }) {
  return (
    <Menu label={t("More")} className="tool quiet" end items={() => [
      { label: t("Sync now"), icon: "refresh", run: () => void perform("sync", {}).then((done) => { if (done) say(t("Up to date"), { fuse: 2500 }); }) },
      "line",
      { label: t("Remove from this computer"), icon: "trash", danger: true, run: () => void perform("account_remove", { id }).then((done) => { if (done) say(t("Removed {name}", { name }), { fuse: 3000 }); }) },
    ]}><Icon name="more" size={14} /></Menu>
  );
}

function Calendar({ list, only }: { list: List; only: boolean }) {
  const [naming, setNaming] = useState(false);
  const [name, setName] = useState(list.name);
  const lists = useStore((state) => state.lists);
  const usual = useStore((state) => state.settings.calendar) === list.id;
  const row = useRef<HTMLDivElement>(null);
  const [coloring, setColoring] = useState(false);
  const save = (): void => {
    setNaming(false);
    if (name.trim() && name.trim() !== list.name) void saveList(list.id, { name: name.trim() });
  };
  const alone = (): void => {
    for (const other of lists) if (other.visible !== (only || other.id === list.id)) void saveList(other.id, { visible: only || other.id === list.id });
  };
  const items = (): (Choice | "line")[] => [
    { label: only ? t("Show all") : t("Show only this"), icon: "only", run: alone },
    { label: t("Colour"), color: list.color, run: () => setColoring(true) },
    ...(list.provider === "local" ? [{ label: t("Rename"), icon: "text" as const, run: () => { setName(list.name); setNaming(true); } }] : []),
    ...(list.writable && !usual ? [{ label: t("Use for new events"), icon: "check" as const, run: () => void perform("settings", { calendar: list.id }) }] : []),
    ...(frame() ? [{ label: t("Export…"), icon: "export" as const, run: () => void exportList(list) }] : []),
    ...(list.provider === "local" && lists.filter((other) => other.provider === "local").length > 1
      ? ["line" as const, { label: t("Delete calendar"), icon: "trash" as const, danger: true, run: () => deleteList(list) }] : []),
  ];
  return (
    <div ref={row} className={cx("calendar", !list.visible && "off")} style={{ "--c": list.color } as never}>
      <button type="button" className="eye" role="switch" aria-checked={list.visible} aria-label={list.name} onClick={() => void saveList(list.id, { visible: !list.visible })}>
        <svg viewBox="0 0 20 20"><motion.path d="M5.500 10.400l3 3 6-6.600" initial={false} animate={{ pathLength: list.visible ? 1 : 0, opacity: list.visible ? 1 : 0 }} transition={{ duration: 0.2, ease }} /></svg>
      </button>
      {naming ? (
        <input autoFocus value={name} onChange={(event) => setName(event.target.value)} onBlur={save} onKeyDown={(event) => { if (event.key === "Enter") save(); if (event.key === "Escape") { event.stopPropagation(); setNaming(false); } }} />
      ) : <span onClick={() => void saveList(list.id, { visible: !list.visible })} onDoubleClick={() => { if (list.provider === "local") setNaming(true); }}>{list.name}</span>}
      <Menu label={t("More")} className="tool quiet" end items={items}><Icon name="more" size={14} /></Menu>
      <AnimatePresence>
        {coloring && (
          <Popover anchor={() => row.current} onClose={() => setColoring(false)} className="menu">
            <Palette always value={list.color} onPick={(color) => { setColoring(false); void saveList(list.id, { color }); }} />
          </Popover>
        )}
      </AnimatePresence>
    </div>
  );
}

async function exportList(list: List): Promise<void> {
  try {
    const { path } = await frame()!.call("save", { name: `${list.name}.ics` });
    if (path) await call("export", { calendar: list.id, path }).then(() => say(t("Exported"), { fuse: 3000 }));
  } catch (error) {
    fail(error);
  }
}

/** A new calendar here, or one from somewhere else. */
function AddPanel({ start, onDone }: { start: "calendar" | "account"; onDone: () => void }) {
  const [kind, setKind] = useState<"" | "calendar" | "caldav" | "feed">(start === "account" ? "feed" : "");
  const [form, setForm] = useState({ name: "", url: "", user: "", password: "" });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const accounts = useStore((state) => state.accounts);
  const lists = useStore((state) => state.lists);
  const field = (name: keyof typeof form, placeholder: string, more: object = {}) => (
    <input className="input" value={form[name]} placeholder={placeholder} spellCheck={false} onChange={(event) => setForm({ ...form, [name]: event.target.value })} {...more} />
  );
  useEffect(() => {
    const fill = (event: Event): void => setForm((form) => ({ ...form, url: (event as CustomEvent).detail }));
    addEventListener("calendar-address", fill);
    return () => removeEventListener("calendar-address", fill);
  }, []);
  const add = async (work: () => Promise<unknown>): Promise<void> => {
    setBusy(true);
    setError("");
    try {
      await work();
      await refresh();
      onDone();
    } catch (error) {
      setError(message(error));
      setBusy(false);
    }
  };
  if (!kind) {
    const has = (provider: Provider): boolean => accounts.some((account) => account.provider === provider);
    const account = (provider: "google" | "outlook", label: string): Choice[] => (has(provider) ? [] : [{ label, icon: ICONS[provider], run: () => void perform("account_add", { provider }) }]);
    return (
      <Choices onDone={() => {}} items={[
        { label: t("New calendar"), icon: "plus", run: () => setKind("calendar") },
        "line",
        ...account("google", "Google"), ...account("outlook", "Outlook"),
        // A password is only ever typed in Calendar's own window.
        ...(frame() ? [{ label: "iCloud, CalDAV", icon: "globe" as const, run: () => { setForm({ ...form, url: "https://caldav.icloud.com" }); setKind("caldav"); } }] : []),
        { label: t("Follow an address"), icon: "link", run: () => setKind("feed") },
        ...(frame() ? ["line" as const, { label: t("Add a calendar file…"), icon: "file" as const, run: () => { onDone(); void pickFile(); } }] : []),
      ]} />
    );
  }
  const run = (): void => void add(() => {
    if (kind === "calendar") return call("list_save", { name: form.name, color: COLORS.find((color) => !lists.some((list) => list.color === color)) ?? COLORS[0] });
    return call("account_add", kind === "feed" ? { provider: kind, url: form.url } : { provider: kind, url: form.url, user: form.user, password: form.password });
  });
  return (
    <motion.form
      className="form" initial={{ opacity: 0, x: 12 }} animate={{ opacity: 1, x: 0 }} transition={soft}
      onSubmit={(event) => { event.preventDefault(); run(); }}
    >
      {kind === "calendar" && field("name", t("Name"), { autoFocus: true })}
      {kind === "feed" && field("url", "https://…/calendar.ics", { autoFocus: true })}
      {kind === "caldav" && (
        <>
          <Pills small value={form.url === "https://caldav.icloud.com" ? "icloud" : "other"} onChange={(value) => setForm({ ...form, url: value === "icloud" ? "https://caldav.icloud.com" : "" })} items={[{ value: "icloud", label: "iCloud" }, { value: "other", label: "CalDAV" }]} />
          {form.url !== "https://caldav.icloud.com" && field("url", t("Server address"))}
          {field("user", form.url === "https://caldav.icloud.com" ? t("Apple ID") : t("User name"), { autoFocus: true })}
          {field("password", form.url === "https://caldav.icloud.com" ? t("App-specific password") : t("Password"), { type: "password" })}
        </>
      )}
      {error && <p className="bad">{error}</p>}
      <button type="submit" className="primary" disabled={busy || !(kind === "calendar" ? form.name.trim() : form.url && (kind === "feed" || (form.user && form.password)))}>
        {busy ? <Shimmer text={t("One moment…")} /> : t("Add")}
      </button>
    </motion.form>
  );
}

async function pickFile(): Promise<void> {
  try {
    const { path } = await frame()!.call("pick");
    if (path) dispatchEvent(new CustomEvent("calendar-file", { detail: path }));
  } catch (error) {
    fail(error);
  }
}

function Workspaces() {
  const spaces = useStore((state) => state.spaces);
  const space = useStore((state) => state.space);
  const [name, setName] = useState<string | null>(null);
  const add = async (): Promise<void> => {
    const wanted = name?.trim();
    setName(null);
    if (!wanted) return;
    await perform("workspace_create", { name: wanted });
    await readSpaces();
  };
  return (
    <section>
      <h3><span>{t("Workspaces")}</span><Tool icon="plus" label={t("New Workspace")} size={14} onClick={() => setName("")} /></h3>
      {spaces.map((one) => (
        <button key={one.id} type="button" className={cx("space", space === one.id && "on")} aria-pressed={space === one.id} onClick={() => set({ space: space === one.id ? "" : one.id })}>
          {space === one.id && <motion.i layoutId="space" className="over" transition={soft} />}
          <Icon name="space" size={15} /><span>{one.name}</span>{one.events.length + one.tasks.length > 0 && <small>{one.events.length + one.tasks.length}</small>}
        </button>
      ))}
      {name !== null && <input className="input" autoFocus value={name} placeholder={t("Name")} onChange={(event) => setName(event.target.value)} onBlur={() => void add()} onKeyDown={(event) => { if (event.key === "Enter") event.currentTarget.blur(); if (event.key === "Escape") { event.stopPropagation(); setName(null); } }} />}
    </section>
  );
}
