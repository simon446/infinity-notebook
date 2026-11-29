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

// The page's program (its Python that runs) is run by a module of its own
// (program.mjs: in a frame that can reach nothing), fetched only by a page
// that has one. Where the reader has put the program's controls is kept
// here, for as long as the blocks before a control stay as they are.
const HALVES = "\u0003";
const CONTROL = /^\s*([A-Za-z_]\w*)\s*=\s*(?:slider|number|text|checkbox)\s*\(/gm;
const program = { cells: [], values: [], controls: [] };
let runner;
/** Called when the reader moves a control: the page is to be drawn again. */
export const changed = { call: () => {} };

// (what is handed over has a line for each part and tabs between: none of these inside a part)
const plain = (text) => String(text).replace(/[\u0001-\u0003]/g, "").replace(/\t/g, "    ");
const part = (text) => plain(text).replace(/\n/g, "\u0002");

async function answered(markdown) {
  const asked = paper.program(markdown);
  if (!asked) return "";
  const [cellsPart, exprsPart = ""] = asked.split(HALVES);
  const cells = cellsPart === "" ? [] : cellsPart.split(BETWEEN);
  const exprs = exprsPart === "" ? [] : exprsPart.split(BETWEEN);
  // The controls of the blocks before the first that has changed stay where the reader put them.
  let same = 0;
  while (same < cells.length && same < program.cells.length && cells[same] === program.cells[same]) same++;
  if (same < program.cells.length || cells.length !== program.cells.length) {
    program.values = program.values.slice(0, program.controls.filter((control) => control.cell < same).length);
  }
  program.cells = cells;
  runner ??= import("./program.mjs");
  let answer;
  try {
    answer = await (await runner).run({ cells, exprs, values: program.values });
  } catch (problem) {
    answer = { controls: [], cells: cells.map(() => ({ out: [], error: problem.message })), values: exprs.map(() => ({ error: problem.message })) };
  }
  program.controls = answer.controls;
  const written = cells.map((source, index) => {
    const got = answer.cells[index] ?? { out: [] };
    const names = [...source.matchAll(CONTROL)].map((found) => found[1]);
    const mine = answer.controls.map((spec, at) => ({ spec, at })).filter(({ spec }) => spec.cell === index);
    const lines = mine.map(({ spec, at }, order) => ["C", at, spec.kind, plain(names.length === mine.length ? names[order] : spec.kind), spec.low ?? 0, spec.high ?? 0, spec.step ?? 0, part(spec.value ?? "")].join("\t"));
    for (const out of got.out) lines.push(`${out.kind === "markdown" ? "X" : "T"}\t${part(out.text)}`);
    if (got.error) lines.push(`E\t${part(got.error)}`);
    return lines.join("\n");
  });
  const values = exprs.map((_, index) => { const got = answer.values[index]; return !got || got.error !== undefined ? `\u0002${part(got?.error ?? "")}` : part(got.text); });
  return `${written.join(BETWEEN)}${HALVES}${values.join(BETWEEN)}`;
}

/** What the paper needs besides the page itself: its diagrams drawn, its formulas set, its program run. */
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
  return { drawings, maths, answer: await answered(markdown) };
}

/** Draws the page in `holder`, `width` wide, with what `prepare` gave for it. */
export function draw(holder, markdown, width, { drawings, maths, answer }) {
  const rows = JSON.parse(paper.lay(markdown, width, drawings, maths, answer));
  const controls = [];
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
      } else if (kind === "c") {
        const [, x, y, wide, high, index, spec] = item;
        controls.push({ x, y: top + y, wide, high, index, spec });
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
  // The picture, and over it a real control wherever one is drawn: the
  // same controls as were there, so that one being moved stays in the hand.
  let layer = holder.querySelector(":scope > .paper-controls");
  if (!layer) {
    layer = document.createElement("div");
    layer.className = "paper-controls";
  }
  holder.querySelector(":scope > svg")?.remove();
  holder.prepend(picture);
  if (!layer.isConnected) holder.append(layer);
  const before = new Map([...layer.children].map((input) => [input.dataset.at, input]));
  layer.replaceChildren(...controls.map(({ x, y, wide, high, index, spec }) => {
    const [kind, low, high_, step, value] = spec.split("\t");
    const type = { slider: "range", number: "number", text: "search", checkbox: "checkbox" }[kind] ?? "search";
    let input = before.get(`${index} ${type}`);
    if (!input) {
      input = document.createElement("input");
      input.type = type;
      input.dataset.at = `${index} ${type}`;
      input.className = `paper-control ${kind}`;
      // (a page's variables are not the reader's name or address: nothing is to offer to fill them in)
      for (const [attribute, setting] of [["autocomplete", "off"], ["autocorrect", "off"], ["autocapitalize", "off"], ["spellcheck", "false"], ["data-1p-ignore", ""], ["data-lpignore", "true"], ["aria-label", `A value of the page's program`]]) input.setAttribute(attribute, setting);
      if (kind === "number") input.step = "any";
      input.addEventListener("input", () => {
        program.values[index] = kind === "checkbox" ? input.checked : kind === "text" ? input.value : input.value === "" ? null : Number(input.value);
        changed.call();
      });
    }
    if (kind === "slider") [input.min, input.max, input.step] = [low, high_, step];
    // (not under the hand that is moving it)
    if (document.activeElement !== input) {
      if (kind === "checkbox") input.checked = value === "true" || value === "True" || value === "1";
      else if (String(input.value) !== value) input.value = value;
    }
    Object.assign(input.style, { left: `${x}px`, top: `${y}px`, width: `${wide}px`, height: `${high}px` });
    return input;
  }));
}

/** The page as a PDF file: the same bytes every time. */
export async function pdf(markdown, title) {
  // (its emoji are pictures, which the PDF is given)
  const { drawings, maths, answer } = await prepare(markdown);
  const names = paper.pictures(markdown, drawings, maths, answer);
  const files = names ? await Promise.all(names.split(",").map(async (name) => new Uint8Array(await (await fetch(new URL(`./emoji/${name}.png`, document.baseURI))).arrayBuffer()))) : [];
  const data = new Uint8Array(files.reduce((sum, file) => sum + file.length, 0));
  let at = 0;
  for (const file of files) data.set(file, at), (at += file.length);
  return new Blob([paper.pdf_with(markdown, title, drawings, maths, answer, names, new Uint32Array(files.map((file) => file.length)), data)], { type: "application/pdf" });
}
