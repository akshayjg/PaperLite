// SPIKE: clock + system stats drawn over the wallpaper. Fixed positions, always on.
import { listen } from "@tauri-apps/api/event";

interface Stats {
  cpu: number;
  ram: number;
  down: number;
  up: number;
}

const BLOCKS = "▁▂▃▄▅▆▇█";
const history: number[] = [];

const layer = document.createElement("div");
layer.className = "widgets";
layer.innerHTML = `
  <section class="widget clock"><div class="time"></div><div class="date"></div></section>
  <section class="widget stats">
    <div><span>CPU</span><b class="cpu">–</b><i class="spark"></i></div>
    <div><span>RAM</span><b class="ram">–</b></div>
    <div><span>NET</span><b class="net">–</b></div>
  </section>`;
document.body.append(layer);

const $ = (sel: string) => layer.querySelector(sel) as HTMLElement;
const time = $(".time"), date = $(".date"), cpu = $(".cpu"), ram = $(".ram"), net = $(".net"), spark = $(".spark");

function rate(bytesPerSec: number): string {
  const kb = bytesPerSec / 1024;
  return kb < 1024 ? `${kb.toFixed(0)} KB/s` : `${(kb / 1024).toFixed(1)} MB/s`;
}

function tick() {
  const now = new Date();
  time.textContent = now.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
  date.textContent = now.toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" });
}

let timer: number | undefined;
/** Stop the clock while the wallpaper is paused (nobody can see it). */
export function setWidgetsPaused(paused: boolean) {
  if (paused && timer !== undefined) {
    clearInterval(timer);
    timer = undefined;
  } else if (!paused && timer === undefined) {
    tick();
    timer = window.setInterval(tick, 1000);
  }
}

listen<Stats>("widgets:stats", ({ payload: s }) => {
  cpu.textContent = `${s.cpu.toFixed(0)}%`;
  ram.textContent = `${s.ram.toFixed(0)}%`;
  net.textContent = `↓${rate(s.down)}  ↑${rate(s.up)}`;
  history.push(s.cpu);
  if (history.length > 20) history.shift();
  spark.textContent = history.map((v) => BLOCKS[Math.min(7, Math.floor(v / 12.5))]).join("");
});
