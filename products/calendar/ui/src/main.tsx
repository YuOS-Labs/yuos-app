import { createRoot } from "react-dom/client";
import { MotionConfig } from "motion/react";
import { App, FileSheet } from "./app.tsx";
import "./style.css";

void window.YuOsApp.ready.then(() => {
  createRoot(document.getElementById("root")!).render(<MotionConfig reducedMotion="user"><App /><FileSheet /></MotionConfig>);
});
