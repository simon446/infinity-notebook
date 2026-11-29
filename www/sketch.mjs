// Sketches: small drawings on the squared paper, kept on a page as text.
//
// A sketch is a ```sketch block with a line for each thing drawn, in the
// order it was drawn (a page that is being read out draws them in that
// order). Every number is whole and counts fifths of the squares' side
// (UNIT pixels), which is as fine as a drawing by hand needs and keeps the
// text short, and so its page number small:
//
//   r 4 6 20 12        a rectangle: left, top, width, height
//   e 30 12 8 6        an ellipse: its middle, and half its width and height
//   l 4 20 40 20       a straight line from one point to another
//   s 10,10 2,3 4,1    a stroke drawn freehand: where it starts, then each
//                      move from the point before
//
// The shapes are stored as what they are and drawn unsteadily when shown,
// which is both smaller and tidier than the points of a shape drawn by hand.

export const UNIT = 5;   // pixels per unit of a sketch
const LINE = 30;         // height of a ruled line, as in index.html

const whole = (word) => /^-?\d+$/.test(word);

/**
 * Reads a sketch. With `growing`, the text is still arriving: the last
 * thing in it is taken only as far as it is certainly all there.
 */
export function parse(text, growing = false) {
  const items = [];
  const lines = text.split("\n");
  lines.forEach((line, index) => {
    let words = line.trim().split(/\s+/).filter(Boolean);
    const last = growing && index === lines.length - 1;
    // the last word of a line that is still being written may get longer
    if (last && !/\s$/.test(line)) words = words.slice(0, -1);
    const [kind, ...rest] = words;
    if (kind === "s") {
      const moves = [];
      for (const pair of rest) {
        const [x, y, more] = pair.split(",");
        if (more !== undefined || !whole(x ?? "") || !whole(y ?? "")) break;
        moves.push([Number(x), Number(y)]);
      }
      if (moves.length === 0) return;
      const points = [moves[0]];
      for (const [dx, dy] of moves.slice(1)) points.push([points[points.length - 1][0] + dx, points[points.length - 1][1] + dy]);
      items.push({ kind, points });
    } else if (kind === "r" || kind === "e" || kind === "l") {
      // (a shape is drawn once all of it has come)
      if (rest.length < 4 || !rest.slice(0, 4).every(whole)) return;
      items.push({ kind, at: rest.slice(0, 4).map(Number) });
    }
  });
  return items;
}

/** Writes a sketch as text. */
export function write(items) {
  return items.map((item) => {
    if (item.kind !== "s") return `${item.kind} ${item.at.join(" ")}`;
    const moves = item.points.map(([x, y], index) => (index === 0 ? `${x},${y}` : `${x - item.points[index - 1][0]},${y - item.points[index - 1][1]}`));
    return `s ${moves.join(" ")}`;
  }).join("\n");
}

/** How far a sketch reaches to the right and down, in pixels. */
export function extent(items) {
  let [right, bottom] = [0, 0];
  for (const item of items) {
    const corners = item.kind === "s" ? item.points
      : item.kind === "r" ? [[item.at[0] + item.at[2], item.at[1] + item.at[3]]]
      : item.kind === "e" ? [[item.at[0] + item.at[2], item.at[1] + item.at[3]]]
      : [[item.at[0], item.at[1]], [item.at[2], item.at[3]]];
    for (const [x, y] of corners) [right, bottom] = [Math.max(right, x * UNIT), Math.max(bottom, y * UNIT)];
  }
  return { right, bottom };
}

const SVG = "http://www.w3.org/2000/svg";

/**
 * A stroke as a line through its points: rounded where it bends gently, as
 * a pen goes, and with a corner where it turns sharply, as the hand meant.
 */
export function strokePath(points) {
  if (points.length === 1) return `M${points[0][0]} ${points[0][1]}l0.01 0`;
  let path = `M${points[0][0]} ${points[0][1]}`;
  for (let index = 1; index < points.length - 1; index++) {
    const [beforeX, beforeY] = points[index - 1];
    const [x, y] = points[index];
    const [nextX, nextY] = points[index + 1];
    const [inX, inY, outX, outY] = [x - beforeX, y - beforeY, nextX - x, nextY - y];
    const straight = (inX * outX + inY * outY) / (Math.hypot(inX, inY) * Math.hypot(outX, outY) || 1);
    const middle = `${(x + nextX) / 2} ${(y + nextY) / 2}`;
    // (a turn of more than about 50 degrees is a corner)
    path += straight < 0.64 ? `L${x} ${y}L${middle}` : `Q${x} ${y} ${middle}`;
  }
  const [endX, endY] = points[points.length - 1];
  return `${path}L${endX} ${endY}`;
}

/**
 * Draws a sketch into `picture` (an SVG element), by hand: `rough` is
 * rough.js, which draws the shapes unsteadily, each the same way every time.
 */
export function draw(picture, items, rough) {
  const pen = rough.svg(picture);
  const nodes = items.map((item, index) => {
    const how = { seed: index + 1, roughness: 0.9, bowing: 1.2, stroke: "currentColor", strokeWidth: 1.3 };
    const at = item.kind === "s" ? [] : item.at.map((value) => value * UNIT);
    if (item.kind === "r") return pen.rectangle(at[0], at[1], at[2], at[3], how);
    if (item.kind === "e") return pen.ellipse(at[0], at[1], 2 * at[2], 2 * at[3], how);
    if (item.kind === "l") return pen.line(at[0], at[1], at[2], at[3], how);
    const line = document.createElementNS(SVG, "path");
    line.setAttribute("d", strokePath(item.points.map(([x, y]) => [x * UNIT, y * UNIT])));
    line.setAttribute("class", "stroke");
    return line;
  });
  picture.replaceChildren(...nodes);
}

// ---------------------------------------------------------------- drawing

const distance = ([ax, ay], [bx, by]) => Math.hypot(bx - ax, by - ay);
const snap = (value, to) => Math.round(value / (to * UNIT)) * to;

/** A line through fewer of its points, none of the others further from it than `within`. */
function simplify(points, within) {
  if (points.length < 3) return points;
  const [first, last] = [points[0], points[points.length - 1]];
  const length = distance(first, last);
  let [worst, far] = [0, 0];
  for (let index = 1; index < points.length - 1; index++) {
    const [x, y] = points[index];
    const off = length === 0 ? distance(first, points[index])
      : Math.abs((last[0] - first[0]) * (first[1] - y) - (first[0] - x) * (last[1] - first[1])) / length;
    if (off > far) [worst, far] = [index, off];
  }
  if (far <= within) return [first, last];
  return [...simplify(points.slice(0, worst + 1), within).slice(0, -1), ...simplify(points.slice(worst), within)];
}

/**
 * What a line drawn by hand through `points` (in pixels) is kept as. With
 * `tidy`, one that is nearly straight is a straight line, and one that
 * comes back to where it began as a rectangle or an ellipse is that shape.
 * Anything else is a stroke: the points it needs, and no more, on the
 * grid. Nothing is ever reordered: a stroke goes the way it was drawn.
 */
export function recognise(points, tidy = true) {
  if (points.length === 0) return undefined;
  const [first, last] = [points[0], points[points.length - 1]];
  let length = 0;
  for (let index = 1; index < points.length; index++) length += distance(points[index - 1], points[index]);
  const chord = distance(first, last);
  if (tidy && length > 0) {
    const off = Math.max(...points.map(([x, y]) => (chord === 0 ? 0
      : Math.abs((last[0] - first[0]) * (first[1] - y) - (first[0] - x) * (last[1] - first[1])) / chord)));
    if (chord > 20 && length < 1.12 * chord && off <= Math.max(5, 0.05 * length)) {
      return { kind: "l", at: [snap(first[0], 2), snap(first[1], 2), snap(last[0], 2), snap(last[1], 2)] };
    }
    if (length > 90 && chord < Math.max(22, 0.18 * length)) {
      const xs = points.map(([x]) => x);
      const ys = points.map(([, y]) => y);
      const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
      const [midX, midY, halfX, halfY] = [(left + right) / 2, (top + bottom) / 2, (right - left) / 2, (bottom - top) / 2];
      if (halfX > 8 && halfY > 8) {
        const mean = (values) => values.reduce((sum, value) => sum + value, 0) / values.length;
        const round = mean(points.map(([x, y]) => Math.abs(Math.hypot((x - midX) / halfX, (y - midY) / halfY) - 1)));
        const square = mean(points.map(([x, y]) => Math.min(x - left, right - x, y - top, bottom - y))) / Math.min(halfX, halfY);
        if (Math.min(round, square) < 0.17) {
          if (square < round) return { kind: "r", at: [snap(left, 2), snap(top, 2), Math.max(2, snap(right - left, 2)), Math.max(2, snap(bottom - top, 2))] };
          return { kind: "e", at: [snap(midX, 1), snap(midY, 1), Math.max(1, snap(halfX, 1)), Math.max(1, snap(halfY, 1))] };
        }
      }
    }
  }
  const kept = [];
  for (const [x, y] of simplify(points, 2.5)) {
    const point = [snap(x, 1), snap(y, 1)];
    const before = kept[kept.length - 1];
    if (!before || before[0] !== point[0] || before[1] !== point[1]) kept.push(point);
  }
  return { kind: "s", points: kept };
}

/** How many lines of the page a sketch takes. */
export const linesOf = (items) => Math.max(1, Math.ceil((extent(items).bottom + UNIT) / LINE));
