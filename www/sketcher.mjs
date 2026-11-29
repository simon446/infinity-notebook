// The drawing board: where a sketch is drawn or changed (see sketch.mjs for
// what a sketch is).

import { UNIT, draw, linesOf, parse, recognise, strokePath, write } from "./sketch.mjs";

const LINE = 30;
const board = document.getElementById("sketcher");
const surface = document.getElementById("sketch-surface");
const tidyButton = document.getElementById("sketch-tidy");
const snapButton = document.getElementById("sketch-snap");
const SVG = "http://www.w3.org/2000/svg";

let rough;          // rough.js, once the board has been opened
let items = [];     // what has been drawn, in the order it was drawn
let settle;         // called with the sketch's text, or undefined, when the board closes
let drawing;        // the points of the line being drawn, if one is

const picture = document.createElementNS(SVG, "svg");
const underPen = document.createElementNS(SVG, "path");
underPen.setAttribute("class", "stroke");
surface.append(picture);

function show() {
  draw(picture, items, rough);
  picture.append(underPen);
  underPen.setAttribute("d", "");
  document.getElementById("sketch-undo").disabled = document.getElementById("sketch-clear").disabled = items.length === 0;
}

/** Sizes the board: as wide as the page's writing, and tall enough for the sketch and more. */
function size() {
  const wide = Math.max(8 * LINE, Math.floor(Math.min(720, window.innerWidth - 24) / LINE) * LINE);
  const tall = Math.max(10, linesOf(items) + 3) * LINE;
  surface.style.width = `${wide}px`;
  surface.style.height = `${tall}px`;
  picture.setAttribute("width", wide);
  picture.setAttribute("height", tall);
  picture.setAttribute("viewBox", `0 0 ${wide} ${tall}`);
}

const at = (event) => {
  const box = picture.getBoundingClientRect();
  return [event.clientX - box.left, event.clientY - box.top];
};

picture.addEventListener("pointerdown", (event) => {
  if (event.button > 0) return;
  event.preventDefault();
  picture.setPointerCapture(event.pointerId);
  drawing = [at(event)];
});
picture.addEventListener("pointermove", (event) => {
  if (!drawing) return;
  // (a pen or a fast finger reports more points than one for each frame)
  for (const move of event.getCoalescedEvents?.() ?? [event]) drawing.push(at(move));
  underPen.setAttribute("d", strokePath(drawing));
});
const lift = () => {
  if (!drawing) return;
  const item = recognise(drawing, tidyButton.getAttribute("aria-pressed") === "true", snapButton.getAttribute("aria-pressed") === "true");
  drawing = undefined;
  if (item) items.push(item);
  size();
  show();
};
picture.addEventListener("pointerup", lift);
picture.addEventListener("pointercancel", lift);

for (const button of [tidyButton, snapButton]) button.addEventListener("click", () => button.setAttribute("aria-pressed", button.getAttribute("aria-pressed") !== "true"));
document.getElementById("sketch-undo").addEventListener("click", () => { items.pop(); show(); });
document.getElementById("sketch-clear").addEventListener("click", () => { items = []; show(); });
document.getElementById("sketch-cancel").addEventListener("click", () => board.close());
document.getElementById("sketch-done").addEventListener("click", () => board.close("done"));
board.addEventListener("close", () => {
  settle?.(board.returnValue === "done" ? write(items) : undefined);
  settle = undefined;
});
window.addEventListener("resize", () => { if (board.open) size(); });

/**
 * Opens the board on the sketch `text` (empty for a new one). Resolves to
 * the sketch as it is when "Done" is pressed, or to undefined if the board
 * is closed any other way.
 */
export async function openSketcher(text) {
  rough ??= (await import("roughjs")).default;
  items = parse(text);
  board.returnValue = "";
  size();
  show();
  board.showModal();
  return new Promise((resolve) => { settle = resolve; });
}

export { UNIT };
