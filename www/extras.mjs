// What a page being read gets on top of plain Markdown: diagrams drawn from
// ```mermaid blocks, typeset math, and colour in code blocks that name their
// language. Each comes from a library that is only fetched by pages that use
// it.

import { draw as drawItems, extent, linesOf, parse as parseSketch } from "./sketch.mjs";

const LINE = 30; // height of a ruled line, as in index.html

// ----------------------------------------------------------------- code

let highlighter; // highlight.js, once a page has needed it
let highlighterLoading;

function loadHighlighter() {
  return (highlighterLoading ??= import("highlight.js/lib/common").then((module) => { highlighter = module.default; }));
}

const ENTITIES = { "&amp;": "&", "&lt;": "<", "&gt;": ">", "&quot;": '"', "&#x27;": "'" };
const colourings = new Map(); // language and code -> where its colours are

/**
 * Where the colours of `code` are, for colouring it without rewriting it:
 * a list of { from, to, name }, with `name` the class of that stretch.
 * Empty until the library is there; `whenReady` is called once it is.
 */
export function coloursOf(code, language, whenReady) {
  if (!language) return [];
  if (!highlighter) {
    loadHighlighter().then(whenReady, () => {});
    return [];
  }
  if (!highlighter.getLanguage(language)) return [];
  const key = `${language}\n${code}`;
  if (!colourings.has(key)) {
    if (colourings.size > 300) colourings.clear();
    // The library answers with the code escaped and its own spans around
    // the coloured parts; this reads where those spans are.
    const html = highlighter.highlight(code, { language, ignoreIllegals: true }).value;
    const stretches = [];
    const open = [];
    let at = 0;
    for (const [piece, name] of html.matchAll(/<span class="([^"]*)">|<\/span>|&[^;]+;|[^<&]+/g)) {
      if (name !== undefined) open.push(name);
      else if (piece === "</span>") open.pop();
      else {
        const length = (ENTITIES[piece] ?? piece).length;
        if (open.length > 0) stretches.push({ from: at, to: at + length, name: open.join(" ") });
        at += length;
      }
    }
    colourings.set(key, at === code.length ? stretches : []);
  }
  return colourings.get(key);
}

/** Colours the code blocks under `root` that say what language they are in. */
function colourCode(root) {
  const blocks = [...root.querySelectorAll('pre > code[class*="language-"]')].filter((code) => !code.dataset.coloured);
  if (blocks.length === 0) return;
  if (!highlighter) {
    loadHighlighter().then(() => colourCode(root), () => { /* the code stays as it is */ });
    return;
  }
  for (const code of blocks) {
    const language = /language-([\w+#-]+)/.exec(code.className)?.[1].toLowerCase();
    code.dataset.coloured = "yes";
    // The code is in rows, one for each of its lines, and stays so.
    const lines = [...code.querySelectorAll(".row")];
    const texts = lines.map((line) => line.textContent.replace(/\n$/, ""));
    const stretches = coloursOf(texts.join("\n"), language);
    if (stretches.length === 0) continue;
    let start = 0;
    let next = 0;
    lines.forEach((line, index) => {
      const text = texts[index];
      const end = start + text.length;
      const pieces = [];
      let at = start;
      while (next < stretches.length && stretches[next].from < end) {
        const { from, to, name } = stretches[next];
        const [first, last] = [Math.max(from, start), Math.min(to, end)];
        if (first < last) {
          if (first > at) pieces.push(text.slice(at - start, first - start));
          const piece = document.createElement("span");
          piece.className = name;
          piece.textContent = text.slice(first - start, last - start);
          pieces.push(piece);
          at = last;
        }
        if (to > end) break; // the rest of it is on the next line
        next++;
      }
      pieces.push(`${text.slice(at - start)}\n`);
      line.replaceChildren(...pieces);
      start = end + 1;
    });
  }
  markTurns(root);
}

export const EMOJI_IN_CODE = /[\u{1F1E6}-\u{1F1FF}]{2}|(?:\p{Emoji_Presentation}|\p{Extended_Pictographic}\uFE0F)(?:[\u{1F3FB}-\u{1F3FF}]|\u200D\p{Extended_Pictographic}\uFE0F?|[\u{E0020}-\u{E007F}])*/gu;

/**
 * Code is written three characters to a square, and an emoji is wider than
 * a character: each is given the room of exactly two, as in a terminal, so
 * that what follows it is still in step.
 */
function widenEmoji(root) {
  for (const row of root.querySelectorAll("pre .row")) {
    const walker = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
    const texts = [];
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      if (!node.parentElement.closest(".wide") && node.data.search(EMOJI_IN_CODE) >= 0) texts.push(node);
    }
    for (const node of texts) {
      const pieces = [];
      let at = 0;
      for (const found of node.data.matchAll(EMOJI_IN_CODE)) {
        if (found.index > at) pieces.push(node.data.slice(at, found.index));
        const wide = document.createElement("span");
        wide.className = "wide";
        wide.textContent = found[0];
        pieces.push(wide);
        at = found.index + found[0].length;
      }
      if (at < node.data.length) pieces.push(node.data.slice(at));
      node.replaceWith(...pieces);
    }
  }
}

/**
 * Marks where a line of code too long for the page has been broken: a small
 * arrow after the last character before the break. A space that the line
 * was broken at keeps its place, between that character and the arrow, so
 * that it shows whether there is one.
 */
function markTurns(root) {
  widenEmoji(root);
  const range = document.createRange();
  for (const row of root.querySelectorAll("pre .row")) {
    for (const mark of row.querySelectorAll(".turn")) mark.remove();
    row.normalize();
    if (row.getBoundingClientRect().height < 1.5 * LINE) continue;
    const breaks = [];
    const walker = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
    let top;
    let before; // the last character that is not a space, and the spaces after it
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      for (let at = 0; at < node.data.length; at++) {
        if (node.data[at] === "\n") continue;
        range.setStart(node, at);
        range.setEnd(node, at + 1);
        const here = range.getBoundingClientRect().top;
        if (top !== undefined && here - top > LINE / 2 && before) breaks.push(before);
        top = Math.max(top ?? here, here);
        if (node.data[at] === " " && before) before = { ...before, spaces: before.spaces + 1 };
        else before = { node, at: at + 1, spaces: 0 };
      }
    }
    // from the end, so that the places found stay where they are
    for (const { node, at, spaces } of breaks.reverse()) {
      const mark = document.createElement("span");
      mark.className = "turn";
      mark.style.setProperty("--spaces", spaces);
      node.splitText(at).before(mark);
    }
  }
}

// ----------------------------------------------------------------- math

let katex;          // KaTeX, once a page has needed it
let katexLoading;

/** KaTeX's style sheet, which brings its fonts. */
function loadMathStyles() {
  return new Promise((resolve) => {
    const link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = new URL("./katex/katex.min.css", document.baseURI).href;
    link.onload = link.onerror = resolve;
    document.head.append(link);
  });
}

/** Typesets the math under `root`. Until then it shows as it was written. */
function typesetMath(root) {
  const pieces = [...root.querySelectorAll(".math:not(.typeset)")];
  if (pieces.length === 0) return;
  if (!katex) {
    katexLoading ??= Promise.all([import("katex"), loadMathStyles()]).then(([module]) => { katex = module.default; });
    katexLoading.then(() => {
      typesetMath(root);
      snap(root);
      // its fonts arrive a little later still, and change heights
      document.fonts?.ready.then(() => snap(root));
    }, () => { /* the math stays as it was written */ });
    return;
  }
  for (const piece of pieces) {
    piece.classList.add("typeset");
    try {
      katex.render(piece.dataset.tex, piece, {
        displayMode: piece.classList.contains("display"),
        throwOnError: false,
        errorColor: "#c8452f",
        // rows of an aligned formula a line of the page apart (see squareMath)
        macros: { "\\arraystretch": String((LINE / MATH_SIZE - 0.3) / 1.2) },
      });
      if (piece.classList.contains("display")) inCells(piece);
    } catch {
      // not math after all: leave the text
    }
  }
}

// Math on lines of its own is written on squared paper, as code is, and as
// math is by hand: three characters to a square, its lines on the rules of
// the page. KaTeX lays the formula out; this then moves what it wrote into
// the squares.
const MATH_SIZE = 17;  // the size math is written at, as in index.html
const CELL = LINE / 3; // the room of one character
const BAR_BELOW = 13;  // how far under the rule the line of a formula with a fraction is

/** Gives every character of a formula the room of one cell, and whatever else is in it whole cells. */
function inCells(piece) {
  const written = piece.querySelector(".katex-html");
  if (!written) return;
  const small = (element) => element.closest(".msupsub, .katex-sizing:not(.reset-size6.size6), .sizing:not(.reset-size6.size6)");
  // each character on its own in a cell
  for (const element of written.querySelectorAll("span")) {
    if (element.children.length > 0 || element.textContent === "" || small(element)) continue;
    if (!element.matches(".mord, .mbin, .mrel, .mopen, .mclose, .mpunct, .mop, .minner") || element.matches(".op-symbol, .delimsizing, .text *")) continue;
    const characters = [...element.textContent].length;
    element.classList.add("cell");
    element.style.width = `${characters * CELL}px`;
  }
  // An integral sign is drawn tall, and its limits are written at its two
  // ends, over and under it, as by hand (KaTeX sets them to its right).
  for (const sign of written.querySelectorAll(".op-symbol.large-op")) {
    if (sign.textContent !== "\u222B") continue;
    sign.classList.add("tall");
    const scripts = sign.nextElementSibling;
    if (!scripts?.classList.contains("msupsub")) continue;
    const limits = [...scripts.querySelectorAll(".vlist > span")].filter((limit) => limit.textContent.trim() !== "" && limit.querySelector(".mtight"));
    // (told apart by how KaTeX set them, not by looking: the page may be put away)
    limits.sort((one, other) => parseFloat(one.style.top) - parseFloat(other.style.top));
    const onlyLower = scripts.querySelector(".vlist-t2") !== null;
    limits.forEach((limit, index) => {
      const upper = limits.length === 2 ? index === 0 : !onlyLower;
      const written = document.createElement("span");
      written.className = `limit ${upper ? "upper" : "lower"}`;
      written.append(...(limit.querySelector(".mtight")?.childNodes ?? []));
      sign.append(written);
    });
    scripts.remove();
  }
  piece.classList.add("cells");
}

/** Pads what is not whole cells wide (a fraction, a root, a power) up to whole cells. */
function wholeCells(piece) {
  // A sign wider than the cell it was given (three dots in a row, a long
  // arrow) takes as many cells as it needs.
  for (const sign of piece.querySelectorAll(".katex-html .cell")) {
    const cells = [...sign.textContent].length;
    sign.style.width = `${cells * CELL}px`;
    if (sign.scrollWidth > sign.clientWidth + 1) sign.style.width = `${Math.ceil(sign.scrollWidth / CELL) * CELL}px`;
  }
  const rows = [...piece.querySelectorAll(".katex-html .katex-base, .katex-html .mtable .vlist > span > .mord")];
  for (const row of rows) {
    for (const part of row.children) {
      if (part.classList.contains("katex-strut") || part.classList.contains("cell") || part.classList.contains("mspace")) continue;
      part.style.marginRight = "";
      const width = part.getBoundingClientRect().width;
      const over = width % CELL;
      if (width > 0 && over > 0.3 && CELL - over > 0.3) part.style.marginRight = `${CELL - over}px`;
    }
  }
}

/** Where the baseline of `element` is, on the screen. */
function baselineOf(element) {
  const probe = document.createElement("span");
  probe.style.cssText = "display:inline-block;width:0;height:0";
  element.prepend(probe);
  const at = probe.getBoundingClientRect().top;
  probe.remove();
  return at;
}

/**
 * Stands a formula on the rules: its line of writing on a rule, or, when
 * it has a fraction in it, the fraction's bar halfway between two rules,
 * with what is over the bar on the rule above and what is under it on the
 * rule below. One too wide for the page is made smaller instead, and is
 * then on a ground of its own, as a table is.
 */
function squareMath(root) {
  for (const piece of root.querySelectorAll(".math.display.cells")) {
    const written = piece.querySelector(".katex-html");
    const formula = piece.querySelector(".katex");
    const moved = piece.querySelector(".katex-display");
    piece.classList.remove("squared", "small");
    piece.style.height = formula.style.zoom = moved.style.top = "";
    for (const part of written.querySelectorAll("[data-moved]")) part.style.transform = "";
    const room = piece.clientWidth;
    wholeCells(piece);
    // Where its ink is: the box around everything written in it. (Asked of
    // each part: what the whole says of itself leaves out, in some
    // browsers, the parts that KaTeX has moved up or down.)
    const box = () => {
      let [top, bottom] = [Infinity, -Infinity];
      for (const part of written.querySelectorAll("*")) {
        const rect = part.getBoundingClientRect();
        if (rect.width === 0 || rect.height === 0 || part.classList.contains("katex-strut") || part.classList.contains("pstrut") || part.classList.contains("vlist-s")) continue;
        if (part.children.length > 0 && !part.classList.contains("frac-line")) continue;
        [top, bottom] = [Math.min(top, rect.top), Math.max(bottom, rect.bottom)];
      }
      return { top, bottom, height: bottom - top };
    };
    let ink = box();
    const wide = Math.max(...[...written.querySelectorAll(".katex-base")].map((part) => part.getBoundingClientRect().right)) - written.getBoundingClientRect().left;
    if (wide > room + 0.5) {
      piece.classList.add("small");
      formula.style.zoom = (room - 24) / wide;
      continue; // snap() then gives it whole lines
    }
    piece.classList.add("squared");
    const table = written.querySelector(".mtable");
    const baseline = baselineOf(table?.querySelector(".vlist > span > .mord") ?? written.querySelector(".katex-base"));
    // The fractions of the line itself (not those within a fraction or a
    // power): what is over the bar goes on a rule and what is under it on
    // the next, with the bar between the two.
    const fractions = table ? [] : [...written.querySelectorAll(".mfrac")].filter((bar) => !bar.closest(".msupsub") && !bar.parentElement.closest(".mfrac"));
    for (const bar of fractions) {
      const parts = bar.querySelector(".vlist-r > .vlist")?.children;
      if (!parts || parts.length < 3) continue;
      const [under, over] = [parts[0], parts[parts.length - 1]];
      for (const [part, wanted] of [[over, baseline - BAR_BELOW], [under, baseline - BAR_BELOW + LINE]]) {
        const content = part.querySelector(".mord") ?? part;
        part.dataset.moved = "yes";
        part.style.transform = `translateY(${wanted - baselineOf(content)}px)`;
      }
    }
    ink = box();
    // (the box counts the room KaTeX leaves around the writing, not only its ink)
    let [above, below] = [baseline - ink.top, ink.bottom - baseline];
    // (a tall integral sign takes two lines as a fraction does)
    const tall = fractions.length > 0 || (!table && written.querySelector(".tall") !== null);
    if (tall) [above, below] = [Math.max(above, BAR_BELOW + MATH_SIZE), Math.max(below, LINE - BAR_BELOW + 4)];
    const shift = parseFloat(getComputedStyle(piece).getPropertyValue("--shift-text")) || 9;
    // Rule k is this far below the top of the block. Writing stands on a
    // rule; the line of a formula with a fraction in it is lower, so that
    // what is over the bar stands on the rule.
    const rule = (k) => k * LINE - shift - 1;
    const low = tall ? BAR_BELOW : 0;
    let line = 1;
    // (what reaches a little over the top rule, or under the bottom one, as
    // the limits of an integral do, has the empty line between blocks for it)
    while (rule(line) + low - above < -14) line++;
    const top = rule(line) + low - (baseline - piece.getBoundingClientRect().top);
    moved.style.top = `${top}px`;
    piece.style.height = `${Math.max(line, Math.ceil((rule(line) + low + below - 12) / LINE)) * LINE}px`;
  }
}

// -------------------------------------------------------------- the rules

/**
 * Keeps the writing on the rules. Most of a page is a whole number of lines
 * tall by its styling; math, tables and the like may not be, and are padded
 * to the next line so that what follows them is on the rules again.
 */
export function snap(root) {
  fitTables(root);
  for (const figure of root.querySelectorAll(".sketch.drawn")) fitSketch(figure);
  markTurns(root);
  squareMath(root);
  for (const block of root.children) {
    // (a diagram sets its own height, as does math on the squares, and code is whole lines by its styling)
    if (block.classList.contains("diagram") || block.classList.contains("sketch") || block.classList.contains("squared") || block.tagName === "PRE") continue;
    block.style.paddingTop = block.style.paddingBottom = "";
    const over = block.getBoundingClientRect().height % LINE;
    if (over < 0.5 || LINE - over < 0.5) continue;
    // A formula on lines of its own sits in the middle of them, and so
    // does a table that has been made smaller, with some room around it.
    const small = block.matches(".table.small, .math.small");
    const centred = small || block.matches(".math.display");
    const room = LINE - over + (small && LINE - over < 12 ? LINE : 0);
    block.style.paddingBottom = `${room / (centred ? 2 : 1)}px`;
    if (centred) block.style.paddingTop = block.style.paddingBottom;
  }
}

/**
 * A table too wide for the window is made smaller, writing and all, until
 * it fits. Its rows are then no longer the lines of the page, so it gets a
 * ground of its own (the "small" class).
 */
function fitTables(root) {
  for (const holder of root.querySelectorAll(".table")) {
    const table = holder.firstElementChild;
    holder.classList.remove("small");
    table.style.zoom = holder.style.marginLeft = holder.style.width = "";
    if (table.offsetWidth <= holder.clientWidth + 0.5) continue;
    holder.classList.add("small");
    // all of the window's width, from edge to edge (on a sheet of paper: all of the sheet's)
    if (!holder.closest(".leaf")) {
      holder.style.marginLeft = `${-holder.getBoundingClientRect().left}px`;
      holder.style.width = `${document.documentElement.clientWidth}px`;
    }
    const scale = holder.clientWidth / table.offsetWidth;
    if (scale < 1) table.style.zoom = scale;
  }
}

/** Links to another place on the page (footnotes) go there, not to another page. */
function followWithinPage(event) {
  const link = event.target.closest?.('a[href^="#"]');
  if (!link) return;
  event.preventDefault();
  const target = document.getElementById(decodeURIComponent(link.getAttribute("href").slice(1)));
  if (target && event.currentTarget.contains(target)) target.scrollIntoView({ block: "center", behavior: "smooth" });
}

// -------------------------------------------------------------- sketches

let rough; // rough.js, once a page has needed it
let roughLoading;

/**
 * Draws the sketch in `figure` from its source, which may still be arriving
 * (the page is being read out): it is then drawn as far as it has come.
 */
export function drawSketch(figure) {
  if (!rough) {
    roughLoading ??= import("roughjs").then((module) => { rough = module.default; });
    roughLoading.then(() => { if (figure.isConnected) drawSketch(figure); }, () => {});
    return;
  }
  const items = parseSketch(figure.dataset.source, figure.classList.contains("unfinished"));
  let picture = figure.querySelector("svg");
  if (!picture) {
    picture = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    figure.replaceChildren(picture);
  }
  const wide = Math.max(LINE, Math.ceil((extent(items).right + 5) / LINE) * LINE);
  const tall = linesOf(items) * LINE;
  picture.setAttribute("viewBox", `0 0 ${wide} ${tall}`);
  picture.setAttribute("width", wide);
  picture.setAttribute("height", tall);
  drawItems(picture, items, rough);
  figure.classList.add("drawn");
  fitSketch(figure);
}

/** A sketch takes whole lines; one wider than the window is made smaller, on a ground of its own. */
function fitSketch(figure) {
  const picture = figure.querySelector("svg");
  if (!picture || figure.getClientRects().length === 0) return;
  const [wide, tall] = [picture.width.baseVal.value, picture.viewBox.baseVal.height];
  figure.classList.remove("small");
  figure.style.height = `${tall}px`;
  const room = figure.clientWidth;
  if (wide <= room + 1) return;
  figure.classList.add("small");
  figure.style.height = `${Math.ceil((tall * (figure.clientWidth / wide) + 4) / LINE) * LINE}px`;
}

function drawSketches(root) {
  for (const figure of root.querySelectorAll(".sketch:not(.drawn)")) drawSketch(figure);
}

// ------------------------------------------------------------- diagrams

// Diagrams are drawn with these stand-in colours, which are then swapped for
// the page's own (CSS variables). A drawing so follows light and dark mode,
// and print, without being drawn again.
const STAND_INS = {
  "#010203": "var(--ink)",
  "#fdfeff": "var(--paper)",
  "#7b7c7d": "var(--faded-ink)",
  "#dbdcdd": "var(--rule)",
  "#c3c4c5": "var(--accent)",
  "#a3a4a5": "var(--code-blue)",
  "#b3b4b5": "var(--code-green)",
  "#939495": "var(--code-brown)",
};
const [INK, PAPER, FADED, RULE, ACCENT, BLUE, GREEN, BROWN] = Object.keys(STAND_INS);
// Some colours come back from the library written as rgb(r, g, b).
const SWAPS = new Map();
for (const [hex, colour] of Object.entries(STAND_INS)) {
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
  SWAPS.set(hex, colour);
  SWAPS.set(`rgb(${r},${g},${b})`, colour);
}
const STAND_IN = new RegExp(`${Object.keys(STAND_INS).join("|")}|rgb\\(\\s*\\d+\\s*,\\s*\\d+\\s*,\\s*\\d+\\s*\\)`, "gi");
// (the notebook's own emoji only where the browser can draw them: index.html)
const EMOJI = ["COLRv1", "sbix"].some((kind) => globalThis.CSS?.supports?.(`font-tech(color-${kind})`)) ? "'Noto Color Emoji', " : "";
const FONT = `Handlee, ${EMOJI}'Comic Sans MS', cursive`;

let mermaid;                    // the library, once a page has needed it
let drawing = Promise.resolve(); // it draws one diagram at a time
let drawn = 0;
const drawings = new Map();     // source -> the finished SVG, or null if it cannot be drawn

async function loadMermaid() {
  if (mermaid) return;
  const module = await import("mermaid");
  await document.fonts?.load(`19px Handlee`).catch(() => {});
  mermaid = module.default;
  const natural = { useMaxWidth: false };
  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    suppressErrorRendering: true,
    // Drawn by hand, in the handwriting of the page and at its size.
    look: "handDrawn",
    handDrawnSeed: 7,
    theme: "base",
    fontFamily: FONT,
    fontSize: 19,
    htmlLabels: false,
    flowchart: { ...natural, htmlLabels: false },
    sequence: {
      ...natural,
      actorFontFamily: FONT, noteFontFamily: FONT, messageFontFamily: FONT,
      actorFontSize: 19, noteFontSize: 19, messageFontSize: 19,
    },
    gantt: natural, journey: natural, class: natural, state: natural, er: natural,
    pie: natural, gitGraph: natural, mindmap: natural, timeline: natural, quadrantChart: natural,
    xyChart: natural, requirement: natural, c4: natural, sankey: natural, block: natural, kanban: natural,
    themeVariables: {
      fontFamily: FONT,
      fontSize: "19px",
      background: PAPER,
      primaryColor: PAPER, primaryTextColor: INK, primaryBorderColor: INK,
      secondaryColor: RULE, secondaryTextColor: INK, secondaryBorderColor: FADED,
      tertiaryColor: PAPER, tertiaryTextColor: INK, tertiaryBorderColor: FADED,
      lineColor: INK, textColor: INK, titleColor: INK,
      mainBkg: PAPER, nodeBorder: INK, nodeTextColor: INK,
      clusterBkg: PAPER, clusterBorder: FADED,
      edgeLabelBackground: PAPER, defaultLinkColor: INK,
      noteBkgColor: RULE, noteTextColor: INK, noteBorderColor: FADED,
      actorBkg: PAPER, actorBorder: INK, actorTextColor: INK, actorLineColor: FADED,
      signalColor: INK, signalTextColor: INK,
      labelBoxBkgColor: PAPER, labelBoxBorderColor: INK, labelTextColor: INK, loopTextColor: INK,
      activationBkgColor: RULE, activationBorderColor: INK, sequenceNumberColor: PAPER,
      classText: INK, labelColor: INK, altBackground: RULE, errorBkgColor: RULE, errorTextColor: ACCENT,
      pie1: BLUE, pie2: GREEN, pie3: BROWN, pie4: ACCENT, pie5: FADED, pie6: RULE, pie7: PAPER,
      pie8: BLUE, pie9: GREEN, pie10: BROWN, pie11: ACCENT, pie12: FADED,
      pieStrokeColor: INK, pieOuterStrokeColor: INK, pieStrokeWidth: "1.5px", pieOpacity: "0.55",
      pieTitleTextColor: INK, pieSectionTextColor: INK, pieLegendTextColor: INK,
    },
  });
}

/** Draws a diagram; resolves to its SVG, or null if the source is not a diagram. */
function draw(source) {
  if (!drawings.has(source)) {
    drawings.set(source, (drawing = drawing.then(async () => {
      try {
        await loadMermaid();
        const { svg } = await mermaid.render(`diagram-${++drawn}`, source);
        return svg.replace(STAND_IN, (colour) => SWAPS.get(colour.toLowerCase().replace(/\s/g, "")) ?? colour);
      } catch {
        return null;
      }
    })));
  }
  return drawings.get(source);
}

/**
 * Puts a drawing in its place. It keeps its own size, where the writing in it
 * is as large as the writing on the page, unless that is wider than the
 * window: then all of it shrinks to fit. It takes up whole lines. Its title
 * is taken out of the drawing and written on the page, on the rules, with
 * room between it and the drawing.
 */
function place(figure, svg) {
  // It is sized by looking at it, so not while the page is put away (for
  // editing): it is then drawn when the page is next shown.
  if (figure.getClientRects().length === 0) return;
  figure.innerHTML = svg;
  const picture = figure.querySelector("svg");
  if (!picture) return;
  // What is written in a drawing is not on the rules of the page, so where
  // it would stand on bare paper it gets a ground of its own: the key of a
  // pie chart, and the pie itself, which is see-through.
  const NS = "http://www.w3.org/2000/svg";
  for (const slice of picture.querySelectorAll(".pieCircle")) {
    const ground = slice.cloneNode(false);
    ground.setAttribute("class", "ground");
    ground.removeAttribute("style");
    slice.before(ground);
  }
  const key = [...picture.querySelectorAll("g.legend")];
  if (key.length > 0) {
    let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const entry of key) {
      const box = entry.getBoundingClientRect();
      [left, top, right, bottom] = [Math.min(left, box.left), Math.min(top, box.top), Math.max(right, box.right), Math.max(bottom, box.bottom)];
    }
    const [first, origin] = [key[0], key[0].parentNode.getScreenCTM()];
    const patch = document.createElementNS(NS, "rect");
    const pad = 8;
    patch.setAttribute("class", "ground");
    patch.setAttribute("x", (left - origin.e) / origin.a - pad);
    patch.setAttribute("y", (top - origin.f) / origin.d - pad);
    patch.setAttribute("width", (right - left) / origin.a + 2 * pad);
    patch.setAttribute("height", (bottom - top) / origin.d + 2 * pad);
    patch.setAttribute("rx", 8);
    first.before(patch);
  }
  picture.removeAttribute("style");
  figure.classList.add("drawn");
  const box = picture.viewBox.baseVal;
  let width = picture.width.baseVal.unitType === SVGLength.SVG_LENGTHTYPE_PERCENTAGE || !picture.getAttribute("width") ? box.width : picture.width.baseVal.value;
  let caption;
  const title = picture.querySelector('text[class$="TitleText"], text.titleText');
  if (title?.textContent.trim()) {
    caption = document.createElement("figcaption");
    caption.textContent = title.textContent.trim();
    title.remove();
    // the drawing is now only what is left of it
    const rest = picture.getBBox();
    if (rest.width > 0 && rest.height > 0) {
      const edge = 3; // the strokes are drawn a little outside their shapes
      picture.setAttribute("viewBox", `${rest.x - edge} ${rest.y - edge} ${rest.width + 2 * edge} ${rest.height + 2 * edge}`);
      width = rest.width + 2 * edge;
    }
    figure.prepend(caption);
  }
  picture.setAttribute("width", width);
  picture.removeAttribute("height");
  const fit = () => {
    const titled = caption ? caption.getBoundingClientRect().height : 0;
    // under a title, the drawing gets at least half a line above and below
    const drawing = picture.getBoundingClientRect().height + (caption ? LINE : 0);
    figure.style.height = `${titled + Math.ceil(drawing / LINE) * LINE}px`;
  };
  figure.style.height = "";
  fit();
  figure.refit = fit;
}

/** Draws the diagrams under `root`. Until one is drawn its source shows. */
function drawDiagrams(root) {
  // (one that is still being written is left as its source until it is whole)
  for (const figure of root.querySelectorAll(".diagram:not(.drawn):not(.unfinished), .diagram[data-stale]:not(.unfinished)")) {
    const source = figure.dataset.source;
    draw(source).then((svg) => {
      // The page may have changed while this was being drawn.
      if (!svg || !figure.isConnected || figure.dataset.source !== source) return;
      delete figure.dataset.stale;
      place(figure, svg);
    });
  }
}

/**
 * Puts the blocks of `html` into `container`, touching only those that
 * differ from what is shown: the rest stay as they are, drawn and typeset.
 * A sketch or a diagram that has changed is drawn again where it is (the
 * diagram keeps its old drawing until the new one is ready), so that a
 * page that is being read out, or whose sliders are being moved, changes
 * smoothly.
 */
export function patchBlocks(container, html) {
  const fresh = document.createElement("template");
  fresh.innerHTML = html;
  for (const node of [...container.childNodes]) if (node.renderedFrom === undefined) node.remove();
  const blocks = [...fresh.content.children];
  blocks.forEach((block, index) => {
    const source = block.outerHTML;
    const shown = container.children[index];
    if (shown?.renderedFrom === source) return;
    for (const kind of ["sketch", "diagram"]) {
      if (!shown?.classList.contains(kind) || !block.classList.contains(kind) || (kind === "diagram" && !shown.classList.contains("drawn"))) continue;
      shown.renderedFrom = source;
      shown.dataset.source = block.dataset.source;
      shown.classList.toggle("unfinished", block.classList.contains("unfinished"));
      if (kind === "sketch") drawSketch(shown);
      else shown.dataset.stale = "yes";
      return;
    }
    // A table of the same shape has only what is written in it changed.
    if (shown?.classList.contains("table") && block.classList.contains("table")) {
      const [before, after] = [shown.querySelectorAll("th, td"), block.querySelectorAll("th, td")];
      if (before.length === after.length && shown.querySelectorAll("tr").length === block.querySelectorAll("tr").length) {
        after.forEach((cell, at) => { if (before[at].innerHTML !== cell.innerHTML) before[at].innerHTML = cell.innerHTML; });
        shown.renderedFrom = source;
        return;
      }
    }
    block.renderedFrom = source;
    if (shown) shown.replaceWith(block);
    else container.append(block);
  });
  while (container.children.length > blocks.length) container.lastElementChild.remove();
}

const pages = new Set(); // the elements that pages have been rendered into

// A narrower window may shrink a drawing, which then needs fewer lines, and
// wraps the writing differently.
window.addEventListener("resize", () => {
  for (const figure of document.querySelectorAll(".diagram.drawn")) figure.refit?.();
  for (const root of pages) snap(root);
});

/** Dresses up a page that has just been rendered into `root`. */
export function enhance(root) {
  if (!pages.has(root)) {
    pages.add(root);
    // Much of this is done by measuring the page, which cannot be done
    // while it is put away for editing, and has to be done again when its
    // width changes: so, again whenever it is shown or resized.
    let width = root.clientWidth;
    new ResizeObserver(() => {
      if (root.clientWidth === width) return;
      width = root.clientWidth;
      if (width === 0) return;
      drawDiagrams(root);
      for (const figure of root.querySelectorAll(".diagram.drawn")) figure.refit?.();
      snap(root);
    }).observe(root);
    root.addEventListener("click", followWithinPage);
    // a folded section that opens or closes changes the height of its block
    root.addEventListener("toggle", () => snap(root), true);
  }
  dress(root);
}

/** Colours, typesets and draws what is under `root`, and stands it on the rules. */
export function dress(root) {
  colourCode(root);
  typesetMath(root);
  drawSketches(root);
  drawDiagrams(root);
  snap(root);
}
