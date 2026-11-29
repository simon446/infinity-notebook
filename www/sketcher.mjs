// The drawing board: where a sketch is drawn or changed (see sketch.mjs for
// what a sketch is).

import { UNIT, draw, linesOf, parse, recognise, strokePath, write, writingAt } from "./sketch.mjs";

const LINE = 30;
const board = document.getElementById("sketcher");
const surface = document.getElementById("sketch-surface");
const tidyButton = document.getElementById("sketch-tidy");
const snapButton = document.getElementById("sketch-snap");
const textButton = document.getElementById("sketch-text");
const pressed = (button) => button.getAttribute("aria-pressed") === "true";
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

/** Opens a line to write on at `point`; what is written there becomes part of the sketch. */
function writeAt(point) {
  const [x, y] = writingAt(point, pressed(snapButton));
  const line = document.createElement("input");
  line.className = "sketch-words";
  line.setAttribute("aria-label", "Words for the sketch");
  for (const [attribute, value] of [["autocomplete", "off"], ["autocorrect", "off"], ["data-1p-ignore", ""], ["data-lpignore", "true"]]) line.setAttribute(attribute, value);
  line.style.left = `${x * UNIT}px`;
  line.style.top = `${y * UNIT}px`;
  surface.append(line);
  let done = false;
  const finish = (keep) => {
    if (done) return;
    done = true;
    const text = line.value.replace(/\s+/g, " ").trim();
    line.remove();
    if (keep && text !== "") items.push({ kind: "t", at: [x, y], text });
    textButton.setAttribute("aria-pressed", "false");
    size();
    show();
  };
  line.addEventListener("keydown", (event) => {
    if (event.key === "Enter") { event.preventDefault(); finish(true); }
    if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); finish(false); }
  });
  line.addEventListener("blur", () => finish(true));
  // (after this tap is over, or the tap takes the cursor away again)
  setTimeout(() => line.focus(), 0);
}

picture.addEventListener("pointerdown", (event) => {
  if (event.button > 0) return;
  event.preventDefault();
  if (pressed(textButton)) {
    writeAt(at(event));
    return;
  }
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
  const item = recognise(drawing, pressed(tidyButton), pressed(snapButton));
  drawing = undefined;
  if (item) items.push(item);
  size();
  show();
};
picture.addEventListener("pointerup", lift);
picture.addEventListener("pointercancel", lift);

for (const button of [tidyButton, snapButton, textButton]) button.addEventListener("click", () => button.setAttribute("aria-pressed", !pressed(button)));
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
  textButton.setAttribute("aria-pressed", "false");
  size();
  show();
  board.showModal();
  return new Promise((resolve) => { settle = resolve; });
}

export { UNIT };
