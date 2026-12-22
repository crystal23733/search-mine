import { expect, test, vi } from "vitest";
const mock = vi.hoisted(() => ({
  failInit: false,
  apps: [] as Array<{
    init: ReturnType<typeof vi.fn>;
    render: ReturnType<typeof vi.fn>;
    destroy: ReturnType<typeof vi.fn>;
    stage: { addChild: ReturnType<typeof vi.fn> };
    renderer: { resize: ReturnType<typeof vi.fn> };
    canvas: HTMLCanvasElement;
  }>,
  sprites: [] as Array<{
    texture: string;
    visible: boolean;
    width: number;
    height: number;
  }>,
  failArt: false,
  graphics: [] as Array<{ clear: ReturnType<typeof vi.fn> }>,
  texts: [] as Array<{ text: string }>,
}));
vi.mock("pixi.js", () => ({
  Application: class {
    canvas = document.createElement("canvas");
    init = vi.fn(async () => {
      if (mock.failInit) throw new Error("unavailable");
    });
    render = vi.fn();
    destroy = vi.fn();
    stage = { addChild: vi.fn() };
    renderer = { resize: vi.fn() };
    constructor() {
      mock.apps.push(this);
    }
  },
  Assets: {
    load: vi.fn(async (url: string) => {
      if (mock.failArt) throw Error("art unavailable");
      return url;
    }),
  },
  Sprite: class {
    texture: string;
    visible = true;
    width = 0;
    height = 0;
    anchor = { set: vi.fn() };
    position = { set: vi.fn() };
    destroy = vi.fn();
    constructor(texture: string) {
      this.texture = texture;
      mock.sprites.push(this);
    }
  },
  Graphics: class {
    visible = true;
    clear = vi.fn(() => this);
    roundRect = vi.fn(() => this);
    fill = vi.fn(() => this);
    stroke = vi.fn(() => this);
    position = { set: vi.fn() };
    destroy = vi.fn();
    constructor() {
      mock.graphics.push(this);
    }
  },
  Text: class {
    text = "";
    style = { fill: 0, fontSize: 22 };
    anchor = { set: vi.fn() };
    position = { set: vi.fn() };
    destroy = vi.fn();
    constructor() {
      mock.texts.push(this);
    }
  },
}));
import { createPixiBoard } from "./pixi";
test("reuses a fixed public-cell pool and renders only changed cells or theme", async () => {
  const host = document.createElement("div");
  const renderer = await createPixiBoard(host);
  const frame = {
    width: 2,
    height: 1,
    contrast: "standard" as const,
    cells: [
      { cell: 0, state: "closed" as const, number: null, flagged: true },
      { cell: 1, state: "safe" as const, number: 3, flagged: false },
    ],
  };
  renderer.draw(frame);
  const app = mock.apps.at(-1)!;
  expect(host.querySelector("canvas")).not.toBeNull();
  expect(app.init).toHaveBeenCalledWith(
    expect.objectContaining({
      autoStart: false,
      resolution: expect.any(Number),
    }),
  );
  expect(mock.graphics).toHaveLength(2);
  expect(mock.sprites).toHaveLength(4);
  expect(mock.sprites[0].texture).toContain("tile-closed");
  expect(mock.sprites[1].texture).toContain("flag-yellow");
  expect(mock.sprites[2].texture).toContain("tile-open");
  expect(mock.texts.map((t) => t.text)).toEqual(["", "3"]);
  renderer.draw({ ...frame, cells: frame.cells.map((c) => ({ ...c })) });
  expect(app.render).toHaveBeenCalledTimes(1);
  renderer.draw({
    ...frame,
    cells: [frame.cells[0], { ...frame.cells[1], number: 4 }],
  });
  expect(mock.sprites[0].visible).toBe(true);
  expect(mock.texts[1].text).toBe("4");
  renderer.draw({ ...frame, contrast: "high" });
  expect(mock.graphics).toHaveLength(2);
  expect(mock.sprites.every((sprite) => !sprite.visible)).toBe(true);
  expect(mock.texts[0].text).toBe("⚑");
  expect(app.render).toHaveBeenCalledTimes(3);
  renderer.dispose();
  renderer.draw(frame);
  renderer.dispose();
  expect(app.destroy).toHaveBeenCalledTimes(1);
  expect(app.render).toHaveBeenCalledTimes(3);
});

test("failed GPU initialization releases resources without attaching a canvas", async () => {
  const host = document.createElement("div");
  mock.failInit = true;
  try {
    await expect(createPixiBoard(host)).rejects.toThrow("unavailable");
  } finally {
    mock.failInit = false;
  }
  expect(host.children).toHaveLength(0);
  expect(mock.apps.at(-1)!.destroy).toHaveBeenCalledTimes(1);
});

test("failed asset loading leaves the DOM board available", async () => {
  const host = document.createElement("div");
  mock.failArt = true;
  try {
    await expect(createPixiBoard(host)).rejects.toThrow("art unavailable");
  } finally {
    mock.failArt = false;
  }
  expect(host.children).toHaveLength(0);
});

test("revealed mines select a reusable mine image and keep a high contrast symbol", async () => {
  const renderer = await createPixiBoard(document.createElement("div"));
  const frame = {
    width: 1,
    height: 1,
    contrast: "standard" as const,
    cells: [{ cell: 0, state: "mine" as const, number: null, flagged: false }],
  };
  renderer.draw(frame);
  expect(mock.sprites.at(-1)?.texture).toContain("mine.webp");
  expect(mock.sprites.at(-1)?.visible).toBe(true);
  expect(mock.texts.at(-1)?.text).toBe("");
  renderer.draw({ ...frame, contrast: "high" });
  expect(mock.sprites.at(-1)?.visible).toBe(false);
  expect(mock.texts.at(-1)?.text).toBe("✹");
  renderer.dispose();
});
