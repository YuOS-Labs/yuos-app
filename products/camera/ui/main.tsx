/** Camera: what it sees fills the window; what is kept drops into the tray. */

import { Bar, Empty, Menu, Tool, call, callUrl, cx, ease, fail, fileUrl, frame, keep, menuAt, message, pictureOf, snap, soft, start, t } from "@yuos/ui";
import { CameraOff, FlipHorizontal2, FolderOpen, Play, SwitchCamera, Timer, Trash2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";
import "./style.css";

interface Shot {
  path: string;
  video: boolean;
}

const TIMES = [0, 3, 10];
const layout = frame()?.layout ?? {};
const clock = (seconds: number): string => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
const open = (path: string): void => void frame()?.call("launch", { app: /\.mp4$/.test(path) ? "com.yuos.Player" : "com.yuos.Photos", uri: path }).catch(fail);

function App() {
  const [cameras, setCameras] = useState<string[]>([]);
  const [camera, setCamera] = useState<string | undefined>(layout.camera);
  const [trouble, setTrouble] = useState("");
  const [mirror, setMirror] = useState<boolean>(layout.mirror ?? true);
  const [timer, setTimer] = useState<number>(layout.timer ?? 0);
  const [video, setVideo] = useState(false);
  const [count, setCount] = useState(0);
  const [since, setSince] = useState(0);
  const [seconds, setSeconds] = useState(0);
  const [shots, setShots] = useState<Shot[]>([]);
  const [flash, setFlash] = useState(0);
  const [there, setThere] = useState(false);
  const canvas = useRef<HTMLCanvasElement>(null);
  const waiting = useRef<ReturnType<typeof setTimeout>>(undefined);

  // The camera is only on while its window can be seen.
  useEffect(() => {
    let on = true;
    const look = async (): Promise<void> => {
      try {
        await call("start", { camera });
        setTrouble("");
        while (on) {
          const picture = await pictureOf(callUrl("see", {}));
          const own = canvas.current;
          if (!own) break;
          if (own.width !== picture.width || own.height !== picture.height) [own.width, own.height] = [picture.width, picture.height];
          own.getContext("2d")!.drawImage(picture, 0, 0);
          picture.close();
          setThere(true);
        }
      } catch (error) {
        if (on) { setThere(false); setTrouble(message(error)); }
      }
    };
    const change = (): void => {
      on = !document.hidden;
      if (on) void look();
      else void call("stop");
    };
    void look();
    document.addEventListener("visibilitychange", change);
    return () => { on = false; document.removeEventListener("visibilitychange", change); };
  }, [camera]);

  useEffect(() => {
    void call<string[]>("cameras").then(setCameras, () => {});
    void call<{ items: Shot[] }>("camera.list", { limit: 12 }).then(({ items }) => setShots(items), fail);
    const own = frame();
    const asked = ([link]: string[]): void => {
      const time = link?.match(/\/take\?timer=(\d+)/)?.[1];
      if (time) setTimeout(() => begin(Number(time) || 1), 700);
    };
    own?.on("open", asked);
    if (own) asked(own.files);
  }, []);

  useEffect(() => {
    if (!since) return;
    const tick = setInterval(() => setSeconds(Math.floor((Date.now() - since) / 1000)), 250);
    return () => clearInterval(tick);
  }, [since]);

  const take = async (): Promise<void> => {
    try {
      if (video) {
        await call("record");
        setSeconds(0);
        setSince(Date.now());
      } else {
        setFlash(Date.now());
        const shot = await call<Shot>("photo");
        setShots((shots) => [shot, ...shots].slice(0, 12));
      }
    } catch (error) { fail(error); }
  };
  const latest = useRef(take);
  latest.current = take;

  const begin = useCallback((time: number): void => {
    clearTimeout(waiting.current);
    setCount(time);
    if (!time) return void latest.current();
    waiting.current = setTimeout(() => begin(time - 1), 1000);
  }, []);

  const press = async (): Promise<void> => {
    if (count) { clearTimeout(waiting.current); return setCount(0); }
    if (!since) return begin(timer);
    setSince(0);
    try {
      const shot = await call<Shot>("finish");
      setShots((shots) => [shot, ...shots].slice(0, 12));
    } catch (error) { fail(error); }
  };

  useEffect(() => {
    const key = (event: KeyboardEvent): void => {
      if (event.key !== " " && event.key !== "Enter" && !(event.key === "Escape" && count)) return;
      event.preventDefault();
      void press();
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  });

  const discard = async (shot: Shot): Promise<void> => {
    await call("delete", { path: shot.path }).catch(fail);
    setShots(shots.filter(({ path }) => path !== shot.path));
  };

  return (
    <div className="app">
      <main className={cx("board", there && "live")}>
        <Bar>
          <span className="gap" />
          {since > 0 && <motion.time className="running" initial={{ scale: 0.8, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={snap}><i />{clock(seconds)}</motion.time>}
          <span className="gap" />
          {cameras.length > 1 && <Menu label={t("Camera")} end items={() => cameras.map((name) => ({ label: name, on: name === (camera ?? cameras[0]), run: () => { setThere(false); setCamera(name); keep({ camera: name }); } }))}><SwitchCamera size={16} strokeWidth={1.75} /></Menu>}
          <Tool icon={FlipHorizontal2} label={t("Mirror")} on={mirror} onClick={() => { setMirror(!mirror); keep({ mirror: !mirror }); }} />
        </Bar>

        <motion.canvas ref={canvas} className="view" animate={{ opacity: there ? 1 : 0, scaleX: mirror ? -1 : 1 }} transition={soft} />
        {trouble && <Empty icon={CameraOff} title={trouble} />}
        <AnimatePresence>
          {count > 0 && <motion.b key={count} className="count" initial={{ scale: 1.7, opacity: 0, filter: "blur(14px)" }} animate={{ scale: 1, opacity: 1, filter: "blur(0px)" }} exit={{ scale: 0.6, opacity: 0, filter: "blur(10px)" }} transition={{ duration: 0.36, ease }}>{count}</motion.b>}
        </AnimatePresence>
        {flash > 0 && <motion.i key={flash} className="flash" initial={{ opacity: 0.95 }} animate={{ opacity: 0 }} transition={{ duration: 0.5, ease: "easeOut" }} />}

        <footer className="hold">
          <div className="tray">
            <AnimatePresence initial={false} mode="popLayout">
              {shots.slice(0, 4).map((shot, index) => (
                <motion.button
                  key={shot.path} layout type="button" className="shot" style={{ zIndex: 9 - index }} aria-label={t("Open")}
                  initial={{ opacity: 0, x: 280, y: -180, scale: 3.4, rotate: 0 }} animate={{ opacity: 1, x: 0, y: 0, scale: 1, rotate: [-5, 4, -2, 6][index] }} exit={{ opacity: 0, scale: 0.5 }}
                  whileHover={{ scale: 1.12, rotate: 0, y: -8 }} transition={{ type: "spring", stiffness: 260, damping: 26 }}
                  onClick={() => open(shot.path)}
                  onContextMenu={(event) => menuAt(event, [{ label: t("Open"), icon: FolderOpen, run: () => open(shot.path) }, "line", { label: t("Delete"), icon: Trash2, danger: true, run: () => void discard(shot) }])}
                >{shot.video ? <><video src={fileUrl(shot.path)} muted preload="metadata" /><Play size={14} fill="currentColor" /></> : <img src={fileUrl(shot.path)} alt="" />}</motion.button>
              ))}
            </AnimatePresence>
          </div>
          <motion.button
            type="button" className={cx("shutter", video && "video", since > 0 && "on")} aria-label={video ? t("Record") : t("Take a photo")} disabled={!there} whileTap={{ scale: 0.9 }} transition={snap}
            onClick={() => void press()}
          ><motion.i layout transition={snap} /></motion.button>
          <div className="ways">
            <div className="switch-way">
              {[false, true].map((way) => (
                <button key={String(way)} type="button" className={cx(video === way && "on")} disabled={since > 0} onClick={() => setVideo(way)}>
                  {video === way && <motion.i layoutId="way" transition={snap} />}<span>{way ? t("Video") : t("Photo")}</span>
                </button>
              ))}
            </div>
            <button type="button" className={cx("timer", timer > 0 && "on")} aria-label={t("Timer")} title={t("Timer")} onClick={() => { const next = TIMES[(TIMES.indexOf(timer) + 1) % TIMES.length]; setTimer(next); keep({ timer: next }); }}>
              <Timer size={16} strokeWidth={1.75} />{timer > 0 && <motion.span key={timer} initial={{ y: 8, opacity: 0 }} animate={{ y: 0, opacity: 1 }} transition={snap}>{timer}</motion.span>}
            </button>
          </div>
        </footer>
      </main>
    </div>
  );
}

start(App);
