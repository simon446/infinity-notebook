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
//   p 10,30 12,0 -6,-9 -6,9   straight lines from point to point: where
//                      they start, then each move from the point before
//                      (a polygon is one that comes back to its start)
//   s 10,10 2,3 4,1    a stroke drawn freehand, written the same way
//   t 12 30 Some words  writing, in the hand of the page: where its first
//                      letter stands (left, and the line it is written on),
//                      then the words
//
// The shapes are stored as what they are and drawn unsteadily when shown,
// which is both smaller and tidier than the points of a shape drawn by hand.

export const UNIT = 5;   // pixels per unit of a sketch
const LINE = 30;         // height of a ruled line, as in index.html

const num = (word) => /^-?\d+(?:\.\d+)?$/.test(word);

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
    if (kind === "t") {
      // (the words may still be arriving: they are written as far as they have come)
      const written = /^\s*t\s+(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)\s(.*)$/.exec(line);
      if (written && written[3].trim() !== "") items.push({ kind, at: [Number(written[1]), Number(written[2])], text: written[3].trim() });
      return;
    }
    if (kind === "s" || kind === "p" || kind === "c") {
      const moves = [];
      for (const pair of rest) {
        const [x, y, more] = pair.split(",");
        if (more !== undefined || !num(x ?? "") || !num(y ?? "")) break;
        moves.push([Number(x), Number(y)]);
      }
      if (moves.length === 0) return;
      const points = [moves[0]];
      for (const [dx, dy] of moves.slice(1)) points.push([points[points.length - 1][0] + dx, points[points.length - 1][1] + dy]);
      items.push({ kind, points });
    } else if (kind === "r" || kind === "e" || kind === "l" || kind === "d") {
      // (a shape is drawn once all of it has come)
      if (rest.length < 4 || !rest.slice(0, 4).every(num)) return;
      items.push({ kind, at: rest.slice(0, 4).map(Number) });
    }
  });
  return items;
}

/** Writes a sketch as text. */
export function write(items) {
  return items.map((item) => {
    if (item.kind === "t") return `t ${item.at.join(" ")} ${item.text.replace(/\s+/g, " ").trim()}`;
    if (!item.points) return `${item.kind} ${item.at.join(" ")}`;
    const moves = item.points.map(([x, y], index) => (index === 0 ? `${x},${y}` : `${x - item.points[index - 1][0]},${y - item.points[index - 1][1]}`));
    return `${item.kind} ${moves.join(" ")}`;
  }).join("\n");
}

/** How far a sketch reaches to the right and down, in pixels. */
export function extent(items) {
  let [right, bottom] = [0, 0];
  for (const item of items) {
    // (how wide writing is can only be guessed here: about half its height for each letter)
    const corners = item.kind === "t" ? [[item.at[0] + [...item.text].length * 2, item.at[1] + 1]]
      : item.points ? item.points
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
    const at = item.points ? [] : item.at.map((value) => value * UNIT);
    if (item.kind === "t") {
      const words = document.createElementNS(SVG, "text");
      words.setAttribute("x", at[0]);
      words.setAttribute("y", at[1] - 1); // on the line, as the page's writing is
      words.setAttribute("class", "words");
      words.textContent = item.text;
      return words;
    }
    if (item.kind === "r") return pen.rectangle(at[0], at[1], at[2], at[3], how);
    if (item.kind === "e") return pen.ellipse(at[0], at[1], 2 * at[2], 2 * at[3], how);
    if (item.kind === "d") {
      const line = document.createElementNS(SVG, "line");
      line.setAttribute("x1", at[0]);
      line.setAttribute("y1", at[1]);
      line.setAttribute("x2", at[2]);
      line.setAttribute("y2", at[3]);
      line.setAttribute("stroke", "var(--faded-ink)");
      line.setAttribute("stroke-width", "1");
      line.setAttribute("stroke-dasharray", "3 4");
      return line;
    }
    if (item.kind === "l") return pen.line(at[0], at[1], at[2], at[3], how);
    if (item.kind === "p") {
      const corners = item.points.map(([x, y]) => [x * UNIT, y * UNIT]);
      const [first, last] = [corners[0], corners[corners.length - 1]];
      const closed = corners.length > 3 && first[0] === last[0] && first[1] === last[1];
      return closed ? pen.polygon(corners.slice(0, -1), how) : pen.linearPath(corners, how);
    }
    const line = document.createElementNS(SVG, "path");
    line.setAttribute("d", strokePath(item.points.map(([x, y]) => [x * UNIT, y * UNIT])));
    line.setAttribute("class", "stroke");
    if (item.kind === "c") {
      line.setAttribute("stroke", "var(--code-blue)");
      line.setAttribute("stroke-width", "2");
    }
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

const GRID = 6; // units from one line of the squared paper to the next

/** How far `point` is from the line from `from` to `to`. */
function offLine([x, y], from, to) {
  const [dx, dy] = [to[0] - from[0], to[1] - from[1]];
  const along = dx * dx + dy * dy === 0 ? 0 : Math.max(0, Math.min(1, ((x - from[0]) * dx + (y - from[1]) * dy) / (dx * dx + dy * dy)));
  return Math.hypot(x - from[0] - along * dx, y - from[1] - along * dy);
}

/** The turn at `corner` between the way in and the way out, in degrees. */
function turn(before, corner, after) {
  const [inX, inY, outX, outY] = [corner[0] - before[0], corner[1] - before[1], after[0] - corner[0], after[1] - corner[1]];
  const straight = (inX * outX + inY * outY) / (Math.hypot(inX, inY) * Math.hypot(outX, outY) || 1);
  return Math.acos(Math.max(-1, Math.min(1, straight))) * 180 / Math.PI;
}

/**
 * What a line drawn by hand through `points` (in pixels) is kept as.
 *
 * With `tidy`, what was meant as a shape becomes that shape: a nearly
 * straight line, straight lines from corner to corner (a polygon, if they
 * come back to where they began), a rectangle, an ellipse. Anything else is
 * a stroke: the points it needs, and no more.
 *
 * With `onLines`, it is put on the lines of the squared paper: the corners
 * of shapes go to where lines cross, and the points of a stroke to a line
 * that they are close to. Without it they go to the fine grid of UNIT.
 *
 * Nothing is ever reordered: everything goes the way it was drawn.
 */
export function recognise(points, tidy = true, onLines = true) {
  if (points.length === 0) return undefined;
  const corner = (value) => (onLines ? GRID * Math.round(value / (GRID * UNIT)) : snap(value, 1));
  const [first, last] = [points[0], points[points.length - 1]];
  let length = 0;
  for (let index = 1; index < points.length; index++) length += distance(points[index - 1], points[index]);
  const chord = distance(first, last);
  const mean = (values) => values.reduce((sum, value) => sum + value, 0) / values.length;
  // written without the corners that snapping has put on top of each other
  const cornered = (corners, closed) => {
    const kept = [];
    for (const [x, y] of corners) {
      const point = [corner(x), corner(y)];
      const before = kept[kept.length - 1];
      if (!before || before[0] !== point[0] || before[1] !== point[1]) kept.push(point);
    }
    if (closed && kept.length > 1 && kept[0][0] === kept[kept.length - 1][0] && kept[0][1] === kept[kept.length - 1][1]) kept.pop();
    return kept;
  };
  if (tidy && length > 0) {
    const off = Math.max(...points.map((point) => offLine(point, first, last)));
    if (chord > 20 && length < 1.12 * chord && off <= Math.max(5, 0.05 * length)) {
      const ends = cornered([first, last], false);
      if (ends.length === 2) return { kind: "l", at: [...ends[0], ...ends[1]] };
    }
    const closed = length > 90 && chord < Math.max(22, 0.18 * length);
    // its corners: the points a line through fewer of them needs, less those it only bends at
    const loop = closed ? [...points, first] : points;
    let corners = simplify(loop, Math.max(6, 0.035 * length));
    if (closed) corners = corners.slice(0, -1);
    const sharp = (index) => {
      const count = corners.length;
      if (!closed && (index === 0 || index === count - 1)) return true;
      return turn(corners[(index - 1 + count) % count], corners[index], corners[(index + 1) % count]) > 22;
    };
    corners = corners.filter((_, index) => sharp(index));
    const sides = corners.map((from, index) => [from, corners[(index + 1) % corners.length]]).slice(0, closed ? corners.length : -1);
    // how far the drawn line is from straight lines between those corners: on the whole, and at worst
    const offSides = sides.length === 0 ? [Infinity] : points.map((point) => Math.min(...sides.map(([from, to]) => offLine(point, from, to))));
    const fit = mean(offSides);
    const straightSided = corners.length >= 3 && corners.length <= 9 && fit < Math.max(2.6, 0.008 * length) && Math.max(...offSides) < Math.max(7, 0.028 * length);

    let round = Infinity;
    let box;
    if (closed) {
      const xs = points.map(([x]) => x);
      const ys = points.map(([, y]) => y);
      const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
      box = { left, right, top, bottom, midX: (left + right) / 2, midY: (top + bottom) / 2, halfX: (right - left) / 2, halfY: (bottom - top) / 2 };
      if (box.halfX > 8 && box.halfY > 8) round = mean(points.map(([x, y]) => Math.abs(Math.hypot((x - box.midX) / box.halfX, (y - box.midY) / box.halfY) - 1)));
    }
    // (a circle drawn by hand also has a few "corners": it is told from a polygon by how round it is)
    // A circle drawn by hand has a few "corners" too. It is a polygon only
    // if straight sides fit it clearly better than an ellipse does.
    const roundFit = closed && round < Infinity ? round * (box.halfX + box.halfY) / 2 : Infinity;
    if (closed && straightSided && (corners.length < 5 ? round > 0.075 : fit < 0.6 * roundFit)) {
      // four corners with level and upright sides are a rectangle
      const upright = corners.length === 4 && sides.every(([from, to]) => {
        const lean = Math.abs(Math.atan2(to[1] - from[1], to[0] - from[0]) * 180 / Math.PI) % 90;
        return Math.min(lean, 90 - lean) < 14;
      });
      if (upright) {
        const [left, top, right, bottom] = [corner(box.left), corner(box.top), corner(box.right), corner(box.bottom)];
        if (right > left && bottom > top) return { kind: "r", at: [left, top, right - left, bottom - top] };
      }
      const kept = cornered(corners, true);
      if (kept.length >= 3) return { kind: "p", points: [...kept, kept[0]] };
    }
    if (closed && round < 0.17) {
      const [left, top, right, bottom] = [corner(box.left), corner(box.top), corner(box.right), corner(box.bottom)];
      // (halves of a square are allowed: a circle may sit in one square)
      if (right > left && bottom > top) return { kind: "e", at: [(left + right) / 2, (top + bottom) / 2, (right - left) / 2, (bottom - top) / 2].map(Math.round) };
    }
    if (!closed && straightSided) {
      const kept = cornered(corners, false);
      if (kept.length >= 3) return { kind: "p", points: kept };
      if (kept.length === 2) return { kind: "l", at: [...kept[0], ...kept[1]] };
    }
  }
  // a stroke: each of its points goes to a line of the paper that it is close to
  const near = (value) => {
    const fine = snap(value, 1);
    const line = GRID * Math.round(value / (GRID * UNIT));
    return onLines && Math.abs(value - line * UNIT) <= 7 ? line : fine;
  };
  const kept = [];
  for (const [x, y] of simplify(points, 2.5)) {
    const point = [near(x), near(y)];
    const before = kept[kept.length - 1];
    if (!before || before[0] !== point[0] || before[1] !== point[1]) kept.push(point);
  }
  return { kind: "s", points: kept };
}

/**
 * Where writing put down at `point` (in pixels) goes. With `onLines` it
 * stands on a rule of the paper, as the page's writing does, and starts at
 * one of the cells that code is written in (a third of a square), so that
 * it can stand a little inside a box.
 */
export function writingAt([x, y], onLines = true) {
  return onLines ? [snap(x, 2), GRID * Math.round(y / (GRID * UNIT))] : [snap(x, 1), snap(y, 1)];
}

/** How many lines of the page a sketch takes. */
export const linesOf = (items) => Math.max(1, Math.ceil((extent(items).bottom + UNIT) / LINE));
