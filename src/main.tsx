import "@fontsource-variable/inter";
import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { applyStoredPaletteVars } from "./utils/themePalette";

document.documentElement.dataset.theme = localStorage.getItem("cascade-theme") || "light";
document.documentElement.dataset.style = localStorage.getItem("cascade-style") || "cascade";
if (document.documentElement.dataset.style !== "cascade") applyStoredPaletteVars(document.documentElement);
const savedFs = Number(localStorage.getItem("cascade-font-size"));
const initFs = Number.isFinite(savedFs) && savedFs >= 11 && savedFs <= 18 ? savedFs : 13;
document.documentElement.style.setProperty("--ui-font-size", `${initFs}px`);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
