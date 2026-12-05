// Computing on a page.
//
// A page's ```python run blocks are one program, run from top to bottom by
// MicroPython (compute.py), and the {values} in its writing are worked out
// after them. The blocks may ask for controls (a slider, a number, some
// text, a tick); moving one runs the page again with it where it now is.
// That changes only what is shown: the page, and its number, stay as they
// were written.
//
// A page can come from anywhere (any link, any page number), so its program
// is run where it can reach nothing: in a worker inside a frame that has no
// origin, no network and no storage, and that is stopped if it takes long.
//
// Moving a control does not run the whole page again: the worker
// (compute-worker.js) remembers how everything was after each block, and
// runs on from the block that asked for the control.

import { dress, patchBlocks } from "./extras.mjs";
import { markdownIt } from "./markdown.mjs";
import { run } from "./program.mjs";

const { escapeHtml } = markdownIt.utils;

// ------------------------------------------------------------- the page

const pages = new WeakMap(); // what is known of each page that computes

/** Called whenever a page's program finishes running in ?old mode, with its live scope. */
export const scoped = { call: () => {} };

const CONTROL = /^\s*([A-Za-z_]\w*)\s*=\s*(?:slider|number|text|checkbox)\s*\(/gm;

/** The row of a control: its name, the control, and for a slider where it is. */
function controlRow(spec, name, onChange) {
  // (Not a <label>, and no name on the field: a browser that sees a field
  // called "name" or "price" offers to fill in the reader's own, which is
  // not what a page's variables are. Saying so with autocomplete alone is
  // not enough for every browser.)
  const row = document.createElement("div");
  row.className = `control ${spec.kind}`;
  const label = document.createElement("span");
  label.className = "control-name";
  label.textContent = name;
  label.setAttribute("aria-hidden", "true");
  const input = document.createElement("input");
  input.type = { slider: "range", number: "number", text: "search", checkbox: "checkbox" }[spec.kind];
  input.setAttribute("aria-label", `Value of the variable ${name}`);
  for (const [attribute, value] of [["autocomplete", "off"], ["autocorrect", "off"], ["autocapitalize", "off"], ["spellcheck", "false"], ["data-1p-ignore", ""], ["data-lpignore", "true"], ["data-form-type", "other"]]) {
    input.setAttribute(attribute, value);
  }
  if (spec.kind === "number") input.step = "any";
  row.append(label, input);
  let shown;
  if (spec.kind === "slider") {
    shown = document.createElement("output");
    row.append(shown);
  }
  const read = () => (spec.kind === "checkbox" ? input.checked : spec.kind === "text" ? input.value : input.value === "" ? null : Number(input.value));
  input.addEventListener("input", () => {
    if (shown) shown.textContent = input.value;
    onChange(read());
  });
  row.update = (now) => {
    if (now.kind === "slider") [input.min, input.max, input.step] = [now.low, now.high, now.step];
    // (not under the hand that is moving it)
    if (document.activeElement !== input) {
      if (now.kind === "checkbox") input.checked = Boolean(now.value);
      else if (String(input.value) !== String(now.value)) input.value = now.value;
    }
    if (shown) shown.textContent = input.value;
  };
  row.update(spec);
  return row;
}

/** Puts what a run answered on the page, touching only what differs from what is there. */
function show(root, state, answer) {
  state.answer = answer;
  scoped.call(answer.scope ?? null);
  const cells = [...root.querySelectorAll(".cell[data-cell]")];
  cells.forEach((cell, index) => {
    const got = answer.cells[index];
    if (!got) return;
    let controls = cell.querySelector(":scope > .controls");
    let out = cell.querySelector(":scope > .out");
    if (!controls) {
      controls = document.createElement("div");
      controls.className = "controls";
      out = document.createElement("div");
      out.className = "out";
      cell.append(controls, out);
    }
    const mine = answer.controls.map((spec, at) => ({ spec, at })).filter(({ spec }) => spec.cell === index);
    const names = [...cell.dataset.source.matchAll(CONTROL)].map((found) => found[1]);
    const kinds = mine.map(({ spec }) => spec.kind).join();
    if (controls.dataset.kinds !== kinds) {
      controls.dataset.kinds = kinds;
      controls.replaceChildren(...mine.map(({ spec, at }, order) => controlRow(spec, names.length === mine.length ? names[order] : spec.kind, (value) => {
        state.values[at] = value;
        state.again();
      })));
    } else {
      mine.forEach(({ spec }, order) => controls.children[order].update(spec));
    }
    const parts = got.out.map((part) => (part.kind === "markdown"
      ? markdownIt.render(part.text, { nested: true })
      : `<p class="answer">${escapeHtml(part.text.replace(/\n+$/, "")).replace(/\n/g, "<br>")}</p>`));
    if (got.error) parts.push(`<p class="answer wrong">${escapeHtml(got.error)}</p>`);
    patchBlocks(out, parts.join("\n"));
    dress(out);
    cell.classList.toggle("blank", mine.length === 0 && parts.length === 0);
  });
  [...root.querySelectorAll(".computed")].forEach((value, index) => {
    const got = answer.values[index];
    if (!got) return;
    const text = got.error === undefined ? got.text : `{${value.dataset.expr}}`;
    if (value.textContent !== text) value.textContent = text;
    value.classList.toggle("wrong", got.error !== undefined);
    value.title = got.error ?? "";
    state.written.set(value.dataset.expr, got.error === undefined ? got.text : undefined);
  });
}

/**
 * Runs the program of the page rendered into `root`, and shows what it
 * answers. Called after every rendering of the page; the positions of its
 * controls are kept for as long as its program stays the same.
 */
export function compute(root) {
  let state = pages.get(root);
  if (!state) {
    state = { cells: undefined, values: [], written: new Map(), running: false, wanted: false };
    pages.set(root, state);
    state.again = async () => {
      if (state.running) {
        state.wanted = true;
        return;
      }
      state.running = true;
      do {
        state.wanted = false;
        const cellNodes = [...root.querySelectorAll(".cell[data-cell]")];
        const cells = cellNodes.map((cell) => cell.dataset.source);
        const math = cellNodes.map((cell) => cell.dataset.math === "1");
        const exprs = [...root.querySelectorAll(".computed")].map((value) => value.dataset.expr);
        if (cells.length + exprs.length === 0) break;
        try {
          show(root, state, await run({ cells, math, exprs, values: state.values }));
        } catch (problem) {
          show(root, state, { controls: [], cells: cells.map(() => ({ out: [], error: problem.message })), values: exprs.map(() => ({ error: problem.message })) });
        }
      } while (state.wanted);
      state.running = false;
    };
  }
  // The program may have changed: more of the page has been read out, or it
  // has been edited. The controls of the blocks before the first that
  // differs are the same controls, and stay where the reader put them;
  // those from there on start afresh.
  const cellNodes = [...root.querySelectorAll(".cell[data-cell]")];
  const cells = cellNodes.map((cell) => cell.dataset.source);
  const math = cellNodes.map((cell) => cell.dataset.math === "1");
  const before = state.cells ?? [];
  const beforeMath = state.math ?? [];
  let same = 0;
  while (same < cells.length && same < before.length && cells[same] === before[same] && math[same] === beforeMath[same]) same++;
  if (same < before.length || cells.length !== before.length) {
    const kept = (state.answer?.controls ?? []).filter((control) => control.cell < same).length;
    state.values = state.values.slice(0, kept);
  }
  state.cells = cells;
  state.math = math;
  // What was there before the page was rendered again goes straight back,
  // so that nothing blinks while the program runs.
  for (const value of root.querySelectorAll(".computed")) {
    const before = state.written.get(value.dataset.expr);
    if (before !== undefined && value.textContent !== before) value.textContent = before;
  }
  if (state.answer && root.querySelector(".cell[data-cell]:empty")) show(root, state, state.answer);
  state.again();
}
