// Clock + system stats drawn over the wallpaper, each in a corner chosen in Settings.
import { listen } from "@tauri-apps/api/event";
import type { Corner } from "./types";

interface Stats {
  cpu: number;
  ram: number;
  down: number;
  up: number;
}

const CORNERS: Corner[] = ["top-left", "top-right", "bottom-left", "bottom-right"];
const BLOCKS = "▁▂▃▄▅▆▇█";

/** The widget layer: four corner columns; widgets stay hidden until placed. */
export function createWidgets(): HTMLElement {
  const layer = document.createElement("div");
  layer.className = "widgets";
  layer.innerHTML =
    CORNERS.map((c) => `<div class="corner" data-corner="${c}"></div>`).join("") +
    `<section class="widget clock" hidden><div class="time"></div><div class="date"></div></section>
    <section class="widget stats" hidden>
      <div><span>CPU</span><b class="cpu">–</b><i class="spark"></i></div>
      <div><span>RAM</span><b class="ram">–</b></div>
      <div><span>NET</span><b class="net">–</b></div>
    </section>`;
  return layer;
}

/** Moves each widget into its corner (null hides it). Clock first when they share one. */
export function placeWidgets(layer: HTMLElement, clock: Corner | null, stats: Corner | null) {
  for (const [sel, corner] of [[".clock", clock], [".stats", stats]] as const) {
    const el = layer.querySelector(sel) as HTMLElement;
    el.hidden = corner === null;
    if (corner) layer.querySelector(`[data-corner="${corner}"]`)!.append(el);
  }
}

function rate(bytesPerSec: number): string {
  const kb = bytesPerSec / 1024;
  return kb < 1024 ? `${kb.toFixed(0)} KB/s` : `${(kb / 1024).toFixed(1)} MB/s`;
}

/** Adds the widgets to the page and starts feeding them; returns the clock's pause switch. */
export function startWidgets(layer: HTMLElement): (paused: boolean) => void {
  document.body.append(layer);
  const $ = (sel: string) => layer.querySelector(sel) as HTMLElement;
  const time = $(".time"), date = $(".date"), cpu = $(".cpu"), ram = $(".ram"), net = $(".net"), spark = $(".spark");
  const history: number[] = [];

  listen<Stats>("widgets:stats", ({ payload: s }) => {
    cpu.textContent = `${s.cpu.toFixed(0)}%`;
    ram.textContent = `${s.ram.toFixed(0)}%`;
    net.textContent = `↓${rate(s.down)}  ↑${rate(s.up)}`;
    history.push(s.cpu);
    if (history.length > 20) history.shift();
    spark.textContent = history.map((v) => BLOCKS[Math.min(7, Math.floor(v / 12.5))]).join("");
  });

  const tick = () => {
    const now = new Date();
    time.textContent = now.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
    date.textContent = now.toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" });
  };
  let timer: number | undefined;
  // Stop the clock while nobody can see it (wallpaper paused or clock hidden).
  return (paused) => {
    if (paused && timer !== undefined) {
      clearInterval(timer);
      timer = undefined;
    } else if (!paused && timer === undefined) {
      tick();
      timer = window.setInterval(tick, 1000);
    }
  };
}
