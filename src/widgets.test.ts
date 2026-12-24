import { describe, expect, it } from "vitest";
import { createWidgets, placeWidgets } from "./widgets";

const cornerOf = (layer: HTMLElement, sel: string) => (layer.querySelector(sel)!.parentElement as HTMLElement).dataset.corner;

describe("placeWidgets", () => {
  it("moves each widget into its corner", () => {
    const layer = createWidgets();
    placeWidgets(layer, "top-left", "bottom-right");
    expect(cornerOf(layer, ".clock")).toBe("top-left");
    expect(cornerOf(layer, ".stats")).toBe("bottom-right");
  });

  it("null hides the widget", () => {
    const layer = createWidgets();
    placeWidgets(layer, null, "top-right");
    expect((layer.querySelector(".clock") as HTMLElement).hidden).toBe(true);
    expect((layer.querySelector(".stats") as HTMLElement).hidden).toBe(false);
  });

  it("two widgets in one corner stack, clock first, and stay that way", () => {
    const layer = createWidgets();
    placeWidgets(layer, "bottom-left", "bottom-left");
    placeWidgets(layer, "bottom-left", "bottom-left");
    const kids = [...layer.querySelector('[data-corner="bottom-left"]')!.children].map((e) => e.classList[1]);
    expect(kids).toEqual(["clock", "stats"]);
  });
});
