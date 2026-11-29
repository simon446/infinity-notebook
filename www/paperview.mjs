// The page as the notebook's own paper lays it out (../paper, in Rust):
// drawn here on the screen from the same marks its PDF is written from.
//
// Not yet what a page is read as: tried with ?paper in the address.

import init, * as paper from "./paper-pkg/infinity_paper.js";

const SVG = "http://www.w3.org/2000/svg";
const LINE = 30;
// (the colours a mark is for, as the engine numbers them)
const ROLES = ["var(--ink)", "var(--faded-ink)", "var(--rule)", "var(--accent)", "var(--paper)"];
// (a mark is in one of the page's colours, by its number, or in a colour of its own)
const COLOURS = new Proxy(ROLES, { get: (roles, colour) => roles[colour] ?? colour });
// The fonts, as the engine numbers them: the very files it measures, each
// fetched when something is first written in it.
let FONTS = [];

let loading;
export const ready = () =>
  (loading ??= init().then(() => {
    FONTS = paper.fonts().split(",").map((name) => {
      const family = `Paper ${name}`;
      document.fonts.add(new FontFace(family, `url(${new URL(`./type/${name}.ttf`, document.baseURI).href})`));
      return family;
    });
  }));

const make = (name, attributes = {}) => {
  const element = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  return element;
};

// The page's formulas are set, and its diagrams drawn, by two modules of
// their own (paper/math, paper/diagrams): large, and so fetched only by a
// page that has a formula or a diagram. Each gives back marks written out
// as text, which the paper is handed with the page; what it gave for the
// same formula or diagram before is kept.
const BETWEEN = "\u0001";
const modules = {
  math: () => import("./paper-math-pkg/infinity_paper_math.js"),
  diagrams: () => import("./paper-diagrams-pkg/infinity_paper_diagrams.js"),
};
const loaded = {};
const module = (name) => (loaded[name] ??= modules[name]().then(async (found) => (await found.default(), found)));
const written = { math: new Map(), diagrams: new Map() };

/** What the paper needs besides the page itself: its diagrams drawn and its formulas set. */
export async function prepare(markdown) {
  const each = async (name, asked, make) => {
    if (!asked) return "";
    const kept = written[name];
    const keys = asked.split(BETWEEN);
    if (keys.some((key) => !kept.has(key))) {
      const maker = await module(name);
      for (const key of keys) if (!kept.has(key)) kept.set(key, make(maker, key));
    }
    return keys.map((key) => kept.get(key)).join(BETWEEN);
  };
  const [drawings, maths] = await Promise.all([
    each("diagrams", paper.diagrams(markdown), (maker, source) => maker.diagram(source)),
    // (a formula is asked for by a letter, d or i: on lines of its own or in one, and then itself)
    each("math", paper.formulas(markdown), (maker, key) => maker.formula(key.slice(1), key[0] === "d")),
  ]);
  return { drawings, maths };
}

/** Draws the page in `holder`, `width` wide, with what `prepare` gave for it. */
export function draw(holder, markdown, width, { drawings, maths }) {
  const rows = JSON.parse(paper.lay(markdown, width, drawings, maths));
  const tall = rows.reduce((sum, [lines]) => sum + lines, 0) * LINE;
  const picture = make("svg", { width, height: tall, viewBox: `0 0 ${width} ${tall}`, class: "paperview" });
  let top = 0;
  for (const [lines, items] of rows) {
    const row = make("g", { transform: `translate(0 ${top})` });
    for (const item of items) {
      const [kind] = item;
      if (kind === "g") {
        const [, x, y, font, size, colour, bold, slant, text, places] = item;
        const mark = make("text", {
          "font-family": `'${FONTS[font]}'`,
          "font-size": size,
          fill: COLOURS[colour],
          y: slant ? 0 : y,
          x: places.map((place) => +(place + (slant ? 0 : x)).toFixed(2)).join(" "),
        });
        if (slant) mark.setAttribute("transform", `translate(${x} ${y}) skewX(-11.31)`);
        if (bold) Object.entries({ stroke: COLOURS[colour], "stroke-width": size * 0.035 }).forEach(([key, value]) => mark.setAttribute(key, value));
        mark.textContent = text;
        row.append(mark);
      } else if (kind === "l") {
        const [, x1, y1, x2, y2, wide, colour] = item;
        row.append(make("line", { x1, y1, x2, y2, stroke: COLOURS[colour], "stroke-width": wide }));
      } else if (kind === "f") {
        const [, x, y, wide, high, colour] = item;
        row.append(make("rect", { x, y, width: wide, height: high, fill: COLOURS[colour] }));
      } else if (kind === "s") {
        const [, path, wide, colour, dashed] = item;
        const stroke = make("path", { d: path, fill: "none", stroke: COLOURS[colour], "stroke-width": wide, "stroke-linecap": "round", "stroke-linejoin": "round" });
        if (dashed) stroke.setAttribute("stroke-dasharray", "3 4");
        row.append(stroke);
      } else if (kind === "p") {
        const [, path, clip, colour] = item;
        const shape = make("path", { d: path, fill: COLOURS[colour] });
        if (clip) shape.setAttribute("clip-path", `xywh(${clip.map((value) => `${value}px`).join(" ")})`), shape.setAttribute("style", `clip-path: xywh(${clip.map((value) => `${value}px`).join(" ")})`);
        row.append(shape);
      } else if (kind === "i") {
        const [, x, y, wide, high, name] = item;
        row.append(make("image", { x, y, width: wide, height: high, href: new URL(`./emoji/${name}.png`, document.baseURI).href }));
      } else if (kind === "a") {
        const [, x, y, wide, high, to] = item;
        const link = make("a", { href: to });
        link.append(make("rect", { x, y, width: wide, height: high, fill: "transparent" }));
        row.append(link);
      }
    }
    picture.append(row);
    top += lines * LINE;
  }
  holder.replaceChildren(picture);
}

/** The page as a PDF file: the same bytes every time. */
export async function pdf(markdown, title) {
  // (its emoji are pictures, which the PDF is given)
  const { drawings, maths } = await prepare(markdown);
  const names = paper.pictures(markdown, drawings, maths);
  const files = names ? await Promise.all(names.split(",").map(async (name) => new Uint8Array(await (await fetch(new URL(`./emoji/${name}.png`, document.baseURI))).arrayBuffer()))) : [];
  const data = new Uint8Array(files.reduce((sum, file) => sum + file.length, 0));
  let at = 0;
  for (const file of files) data.set(file, at), (at += file.length);
  return new Blob([paper.pdf_with(markdown, title, drawings, maths, names, new Uint32Array(files.map((file) => file.length)), data)], { type: "application/pdf" });
}
