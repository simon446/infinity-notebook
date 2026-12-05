// A page as the notebook's own paper lays it out (../paper, in Rust), drawn
// here on the screen from the same marks its PDF is written from.
//
// The paper is three modules, each built by itself:
//
//   - the paper proper (the layout and the PDF), which every page needs;
//   - its math, which sets formulas, and
//   - its diagrams, which draws them: large, and so fetched only by a page
//     that has a formula or a diagram.
//
// A page says what it needs made (page.formulas(), page.diagrams(),
// page.program()); what is made is handed back to it (as bytes from the two
// modules, as JSON from the page's program), and then it can be laid out
// for the screen or written as a PDF.

import init, * as paper from "./paper-pkg/infinity_paper.js";

const SVG = "http://www.w3.org/2000/svg";
const LINE = 30;
// The page's own colours, by the names the paper gives them; a mark may
// also be in a colour of its own (#rrggbb).
const INKS = { ink: "var(--ink)", faded: "var(--faded-ink)", rule: "var(--rule)", accent: "var(--accent)", paper: "var(--paper)", worked: "var(--code-blue)", wrong: "var(--code-red)", green: "var(--code-green)", brown: "var(--code-brown)" };
const colour = (ink) => INKS[ink] ?? ink;
// The fonts, as the paper numbers them: the very files it measures, each
// fetched when something is first written in it.
let FONTS = [];

let loading;
export const ready = () =>
  (loading ??= init().then(() => {
    FONTS = paper.fonts().map((name) => {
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

// ------------------------------------------------- what a page is handed

const modules = {
  math: () => import("./paper-math-pkg/infinity_paper_math.js"),
  diagrams: () => import("./paper-diagrams-pkg/infinity_paper_diagrams.js"),
};
const loaded = {};
const module = (name) => (loaded[name] ??= modules[name]().then(async (found) => (await found.default(), found)));
// What each module made of a formula or a diagram before: its bytes, or
// null where it could make nothing (which is then not tried again).
const made = { math: new Map(), diagrams: new Map() };

async function makeAll(name, keys, make) {
  const kept = made[name];
  if (keys.some((key) => !kept.has(key))) {
    const maker = await module(name);
    for (const key of keys) {
      if (kept.has(key)) continue;
      try {
        kept.set(key, make(maker, key));
      } catch (problem) {
        // (it is shown as it is written; why is said where a writer of pages will look)
        console.warn(`The notebook's ${name} could not make "${key.slice(0, 60)}": ${problem.message ?? problem}`);
        kept.set(key, null);
      }
    }
  }
  return keys.map((key) => kept.get(key));
}

// The page's program (its Python that runs) is run by a module of its own
// (program.mjs: in a frame that can reach nothing), fetched only by a page
// that has one. Where the reader has put the program's controls is kept
// here, for as long as the blocks before a control stay as they are.
const CONTROL = /^\s*([A-Za-z_]\w*)\s*=\s*(?:slider|number|text|checkbox)\s*\(/gm;
const program = { cells: [], math: [], values: [], controls: [], scope: null };
let runner;
/** Called when the reader moves a control: the page is to be drawn again. */
export const changed = { call: () => {} };
/** Called whenever a page's program finishes running, with its live scope (variables, functions, ans, angleMode). */
export const scoped = { call: () => {} };

export function currentProgram() {
  return { cells: program.cells.slice(), math: program.math.slice(), values: program.values.slice(), scope: program.scope };
}

async function answered(asked) {
  const { cells, math = [], exprs } = JSON.parse(asked);
  // The controls of the blocks before the first that has changed stay where the reader put them.
  let same = 0;
  while (same < cells.length && same < program.cells.length && cells[same] === program.cells[same] && Boolean(math[same]) === Boolean(program.math[same])) same++;
  if (same < program.cells.length || cells.length !== program.cells.length) {
    program.values = program.values.slice(0, program.controls.filter((control) => control.cell < same).length);
  }
  program.cells = cells;
  program.math = math.map(Boolean);
  runner ??= import("./program.mjs");
  let answer;
  try {
    answer = await (await runner).run({ cells, math: program.math, exprs, values: program.values });
  } catch (problem) {
    answer = { controls: [], cells: cells.map(() => ({ out: [], error: problem.message })), values: exprs.map(() => ({ error: problem.message })) };
  }
  program.controls = answer.controls;
  program.scope = answer.scope ?? null;
  scoped.call(program.scope);
  // As the paper reads it (../paper/src/program.rs): each block with its own controls, named.
  return JSON.stringify({
    cells: cells.map((source, index) => {
      const got = answer.cells[index] ?? { out: [] };
      const names = [...source.matchAll(CONTROL)].map((found) => found[1]);
      const mine = answer.controls.map((spec, at) => ({ spec, at })).filter(({ spec }) => spec.cell === index);
      return {
        controls: mine.map(({ spec, at }, order) => ({
          index: at,
          kind: spec.kind,
          name: names.length === mine.length ? names[order] : spec.kind,
          low: Number(spec.low ?? 0),
          high: Number(spec.high ?? 0),
          step: Number(spec.step ?? 0),
          value: String(spec.value ?? ""),
        })),
        out: got.out.map((out) => ({ kind: out.kind === "markdown" ? "markdown" : "text", text: String(out.text) })),
        error: got.error ?? null,
      };
    }),
    values: exprs.map((_, index) => {
      const got = answer.values[index];
      return !got || got.error !== undefined ? { error: String(got?.error ?? "not worked out") } : { text: String(got.text) };
    }),
  });
}

// Which sections that fold away the reader has opened (by the keys the
// paper gives them). On a screen a section starts folded, as in any browser.
const opened = new Set();
// What the page last read was handed, kept so that the same page can be
// read again at once, without waiting for anything: for printing, which
// cannot wait.
let last = null;

function hand(page, { formulas, set, drawn, answer }) {
  formulas.forEach((key, index) => set[index] && page.give_formula(key, set[index]));
  drawn.forEach((bytes, index) => bytes && page.give_diagram(index, bytes));
  if (answer) page.give_answer(answer);
}

/**
 * The page, read by the paper and handed all it needs: its formulas set,
 * its diagrams drawn, its program run. To be freed (page.free()) when done with.
 */
export async function read(markdown) {
  const page = new paper.Page(markdown);
  try {
    const [formulas, diagrams, asked] = [page.formulas(), page.diagrams(), page.program()];
    const [set, drawn, answer] = await Promise.all([
      // (a formula is asked for by a letter, d or i: on lines of its own or in one, and then itself)
      makeAll("math", formulas, (maker, key) => maker.formula(key.slice(1), key[0] === "d")),
      makeAll("diagrams", diagrams, (maker, source) => maker.diagram(source)),
      asked ? answered(asked) : null,
    ]);
    if (!asked) {
      program.cells = [];
      program.math = [];
      program.values = [];
      program.controls = [];
      program.scope = null;
      scoped.call(null);
    }
    last = { markdown, formulas, set, drawn, answer };
    hand(page, last);
    // (what the program showed can have formulas of its own: known only now that it has answered)
    const more = page.formulas().filter((key) => !formulas.includes(key));
    if (more.length) {
      const made = await makeAll("math", more, (maker, key) => maker.formula(key.slice(1), key[0] === "d"));
      last = { markdown, formulas: [...formulas, ...more], set: [...set, ...made], drawn, answer };
      hand(page, last);
    }
    page.unfold([...opened]);
    return page;
  } catch (problem) {
    page.free();
    throw problem;
  }
}

// ------------------------------------------------------------ the screen

// (how many boxes that clip have been made: each needs a name of its own)
let clips = 0;

/** A row of the page as a picture: its marks, drawn. */
function drawn(marks) {
  const row = make("g");
  let line = null; // the text that writing is being added to
  for (const mark of marks) {
    if (mark.is === "glyphs") {
      const { x, y, font, size, ink, bold, slant, text, at } = mark;
      const look = { "font-family": `'${FONTS[font]}'`, "font-size": size, fill: colour(ink) };
      if (bold) Object.assign(look, { stroke: colour(ink), "stroke-width": size * 0.035 });
      if (slant) {
        // (slanted writing is leant over as a whole, which only a text of its own can be)
        const written = make("text", { ...look, y: 0, x: at.join(" "), transform: `translate(${x} ${y}) skewX(-11.31)` });
        written.textContent = text;
        row.append(written);
        line = null;
        continue;
      }
      // Writing that follows writing is part of the same text: selected and
      // copied, a line of the page is then a line, not a word to a line.
      if (!line) {
        line = make("text");
        row.append(line);
      }
      const run = make("tspan", { ...look, y, x: at.map((place) => +(place + x).toFixed(2)).join(" ") });
      run.textContent = text;
      line.append(run);
      continue;
    }
    line = null;
    if (mark.is === "line") {
      row.append(make("line", { x1: mark.x1, y1: mark.y1, x2: mark.x2, y2: mark.y2, stroke: colour(mark.ink), "stroke-width": mark.width }));
    } else if (mark.is === "fill") {
      row.append(make("rect", { x: mark.x, y: mark.y, width: mark.width, height: mark.height, fill: colour(mark.ink) }));
    } else if (mark.is === "stroke") {
      const stroke = make("path", { d: mark.path, fill: "none", stroke: colour(mark.ink), "stroke-width": mark.width, "stroke-linecap": "round", "stroke-linejoin": "round" });
      if (mark.dashed) stroke.setAttribute("stroke-dasharray", "3 4");
      row.append(stroke);
    } else if (mark.is === "shape") {
      const shape = make("path", { d: mark.path, fill: colour(mark.ink) });
      if (mark.clip) {
        // (only what is inside the box shows: the box is in the row's own measure, as the shape is)
        const [x, y, width, height] = mark.clip;
        const box = make("clipPath", { id: `paper-clip-${clips += 1}` });
        box.append(make("rect", { x, y, width, height }));
        shape.setAttribute("clip-path", `url(#${box.id})`);
        row.append(box);
      }
      row.append(shape);
    } else if (mark.is === "picture") {
      row.append(make("image", { x: mark.x, y: mark.y, width: mark.width, height: mark.height, href: new URL(`./emoji/${mark.name}.png`, document.baseURI).href }));
    } else if (mark.is === "fold") {
      // the heading of a section that folds away: pressing it opens or closes the section
      const heading = make("rect", { x: mark.x, y: mark.y, width: mark.width, height: mark.height, fill: "transparent", class: "paper-fold", role: "button", tabindex: 0, "aria-expanded": mark.open });
      const turn = () => {
        if (!opened.delete(mark.key)) opened.add(mark.key);
        changed.call();
      };
      heading.addEventListener("click", turn);
      heading.addEventListener("keydown", (event) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); turn(); } });
      row.append(heading);
    } else if (mark.is === "link") {
      const link = make("a", { href: mark.to });
      link.append(make("rect", { x: mark.x, y: mark.y, width: mark.width, height: mark.height, fill: "transparent" }));
      row.append(link);
    }
  }
  return row;
}

// What each row of the picture in a holder was drawn from: a row that is
// the same as before is kept as it is (only moved, if rows above it have
// changed), so that a page being read out, or a control being moved,
// draws again only what is different.
const rowsOf = new WeakMap();

/** Draws the page in `holder`, `width` wide. */
export async function draw(holder, markdown, width) {
  const page = await read(markdown);
  let rows;
  try {
    rows = JSON.parse(page.lay(width));
  } finally {
    page.free();
  }
  const tall = rows.reduce((sum, row) => sum + row.lines, 0) * LINE;
  let picture = holder.querySelector(":scope > svg.paperview");
  if (!picture) {
    picture = make("svg", { class: "paperview" });
    holder.prepend(picture);
  }
  for (const [name, value] of Object.entries({ width, height: tall, viewBox: `0 0 ${width} ${tall}` })) picture.setAttribute(name, value);
  const before = rowsOf.get(picture) ?? new Map();
  const now = new Map();
  const controls = [];
  const elements = [];
  let top = 0;
  for (const { lines, marks } of rows) {
    const key = JSON.stringify(marks);
    // (one of the rows drawn from the same marks before, if any is left)
    const row = before.get(key)?.pop() ?? drawn(marks);
    row.setAttribute("transform", `translate(0 ${top})`);
    now.set(key, [...(now.get(key) ?? []), row]);
    elements.push(row);
    for (const mark of marks) if (mark.is === "control") controls.push({ ...mark, y: top + mark.y });
    top += lines * LINE;
  }
  // (in place where nothing has changed: a row that is where it belongs is not touched)
  elements.forEach((row, index) => {
    if (picture.children[index] !== row) picture.insertBefore(row, picture.children[index] ?? null);
  });
  while (picture.children.length > elements.length) picture.lastChild.remove();
  rowsOf.set(picture, now);
  // The picture, and over it a real control wherever one is drawn: the
  // same controls as were there, so that one being moved stays in the hand.
  let layer = holder.querySelector(":scope > .paper-controls");
  if (!layer) {
    layer = document.createElement("div");
    layer.className = "paper-controls";
  }
  if (!layer.isConnected) holder.append(layer);
  const inputs = new Map([...layer.children].map((input) => [input.dataset.at, input]));
  const wanted = controls.map(({ x, y, width: wide, height: high, control }) => {
    const { index, kind, low, high: most, step, value } = control;
    const type = { slider: "range", number: "number", text: "search", checkbox: "checkbox" }[kind] ?? "search";
    let input = inputs.get(`${index} ${type}`);
    if (!input) {
      input = document.createElement("input");
      input.type = type;
      input.dataset.at = `${index} ${type}`;
      input.className = `paper-control ${kind}`;
      // (a page's variables are not the reader's name or address: nothing is to offer to fill them in)
      for (const [attribute, setting] of [["autocomplete", "off"], ["autocorrect", "off"], ["autocapitalize", "off"], ["spellcheck", "false"], ["data-1p-ignore", ""], ["data-lpignore", "true"]]) input.setAttribute(attribute, setting);
      if (kind === "number") input.step = "any";
      input.addEventListener("input", () => {
        program.values[index] = kind === "checkbox" ? input.checked : kind === "text" ? input.value : input.value === "" ? null : Number(input.value);
        changed.call();
      });
    }
    input.setAttribute("aria-label", `Value of the variable ${control.name}`);
    if (kind === "slider") [input.min, input.max, input.step] = [low, most, step];
    // (not under the hand that is moving it)
    if (document.activeElement !== input) {
      if (kind === "checkbox") input.checked = value === "true";
      else if (String(input.value) !== value) input.value = value;
    }
    Object.assign(input.style, { left: `${x}px`, top: `${y}px`, width: `${wide}px`, height: `${high}px` });
    return input;
  });
  // (the same controls as before are left alone: taking one out and putting it back would take it out of the hand)
  if (wanted.length !== layer.children.length || wanted.some((input, index) => layer.children[index] !== input)) layer.replaceChildren(...wanted);
}

/** The page as a PDF file: the same bytes every time. */
export async function pdf(markdown, title) {
  const page = await read(markdown);
  try {
    // (its emoji are pictures, which the PDF is given)
    await Promise.all(page.pictures().map(async (name) => {
      const file = await fetch(new URL(`./emoji/${name}.png`, document.baseURI));
      if (file.ok) page.give_picture(name, new Uint8Array(await file.arrayBuffer()));
    }));
    return new Blob([page.pdf(title)], { type: "application/pdf" });
  } finally {
    page.free();
  }
}

/**
 * The page in sheets, as it is printed: a picture for each sheet, the same
 * sheets as its PDF has. At once, from what the page was last handed; or
 * nothing, if the page has not been drawn yet.
 */
export function sheets(markdown) {
  if (!last || last.markdown !== markdown) return null;
  const page = new paper.Page(markdown);
  try {
    hand(page, last);
    // (the part of a sheet that is written on, with the ends of its rules: an A4 sheet less its margins)
    const [left, top, wide, tall] = [46, 51, 701, 1021];
    return JSON.parse(page.sheets()).map(({ marks }) => {
      const sheet = make("svg", { class: "paperview paper-sheet", width: wide, height: tall, viewBox: `${left} ${top} ${wide} ${tall}` });
      sheet.append(drawn(marks));
      return sheet;
    });
  } finally {
    page.free();
  }
}
