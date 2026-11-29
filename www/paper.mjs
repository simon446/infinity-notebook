// A page on paper: laid out in sheets before it is printed.
//
// A browser asked to print a long page cuts it where its sheets end, and
// the rules and squares of the notebook with it: each browser differently,
// and none of them on a rule. So the page is not left to the browser. What
// is read is copied into leaves the size of a sheet (index.html: .leaf),
// each with its own rules and as many whole lines as go on it, and those
// are what is printed: one leaf to a sheet, nothing for the browser to cut.

import { snap } from "./extras.mjs";

const LINE = 30;
const LINES = 32;            // lines of writing on a leaf (of its 34: one is left empty above, one below)
const MOST = 400;            // leaves, at the very most
const WHOLE = "figure, svg, .math, .control, tr, thead, li, .row, h1, h2, h3, h4, h5, h6, hr, summary";

let paper = null;

/** Lays what is read in `reading` out in leaves, and shows those in place of the page. */
export function layInSheets(reading) {
  backFromSheets();
  document.documentElement.classList.add("paged");
  paper = document.createElement("div");
  paper.id = "paper";
  // (before the page itself: what a drawing refers to by name is then found in its copy here)
  document.body.prepend(paper);

  let page = leaf();
  for (const block of reading.children) page.append(block.cloneNode(true));
  // (a copy has what was written in the page's source, not what a control has been set to since)
  const controls = reading.querySelectorAll("input, textarea, select");
  page.querySelectorAll("input, textarea, select").forEach((copy, index) => {
    copy.value = controls[index].value;
    copy.checked = controls[index].checked;
    copy.removeAttribute("id");
  });
  snap(page);

  for (let count = 1; count < MOST; count++) {
    const rest = over(page);
    if (!rest) break;
    const next = leaf();
    next.append(...rest);
    snap(page);
    snap(next);
    page = next;
  }
  for (const sheet of paper.children) rule(sheet);
}

/**
 * The rules of a leaf, and the squares of what is on it. On screen these
 * are a background, repeated; a browser printing may draw a repeated
 * background a little larger or smaller than it is (Safari does), and ten
 * lines down the writing is no longer on the rules. So on a leaf every rule
 * and every line of a square is a line of its own, exactly where it belongs.
 */
function rule(sheet) {
  const lines = (parent, count, place) => {
    const holder = document.createElement("div");
    holder.className = "lines";
    for (let index = 0; index < count; index++) place(holder.appendChild(document.createElement("i")), index);
    parent.prepend(holder);
    return holder;
  };
  for (const squared of sheet.querySelectorAll(".reading > pre, .sketch, .math.display.squared")) {
    // (where the squares are on screen: what the background is on)
    const ground = getComputedStyle(squared, "::before");
    const [top, wide, tall] = [parseFloat(ground.top), parseFloat(ground.width), parseFloat(ground.height)];
    if (!(wide > 0 && tall > 0)) continue;
    const holder = lines(squared, Math.floor((wide - 1) / LINE) + 1, (line, index) => {
      line.className = "down";
      line.style.left = `${index * LINE}px`;
    });
    Object.assign(holder.style, { top: `${top}px`, height: `${tall}px` });
  }
  lines(sheet, Math.floor(sheet.clientHeight / LINE), (line, index) => {
    line.style.top = `${(index + 1) * LINE - 1}px`;
  });
}

/** The page as it was. */
export function backFromSheets() {
  paper?.remove();
  paper = null;
  document.documentElement.classList.remove("paged");
}

function leaf() {
  const sheet = document.createElement("div");
  sheet.className = "sheet leaf";
  const page = document.createElement("article");
  page.className = "content reading";
  sheet.append(page);
  paper.append(sheet);
  return page;
}

/** The blocks of a leaf that do not go on it any more: taken off it, a block cut in two where it can be. */
function over(page) {
  const blocks = [...page.children];
  // (blocks are whole lines; what stands out under one, as the tail of code's squares, is less than half)
  const foot = page.getBoundingClientRect().top + parseFloat(getComputedStyle(page).paddingTop) + LINES * LINE + LINE / 2;
  let first = blocks.findIndex((block) => block.getBoundingClientRect().bottom > foot);
  if (first < 0) return null;
  const rest = cut(blocks[first], foot);
  if (rest) return [rest, ...blocks.slice(first + 1)];
  // (a heading is not left behind at the foot of a leaf)
  while (first > 1 && /^H[1-6]$/.test(blocks[first - 1].tagName)) first--;
  // (what is taller than a leaf by itself stays on one, as much as there is room for)
  if (first === 0) first = 1;
  return first < blocks.length ? blocks.slice(first) : null;
}

/** Cuts a block where the leaf ends: the block keeps what goes on the leaf, the rest is given back (or nothing, when it cannot be cut). */
function cut(block, foot) {
  if (block.matches(WHOLE)) return null;
  if (block.tagName === "P") return cutLines(block, foot);
  const parts = [...block.children];
  if (parts.length === 0) return null;
  const at = parts.findIndex((part) => part.getBoundingClientRect().bottom > foot);
  if (at < 0) return null;
  const inner = cut(parts[at], foot);
  const from = inner ? at + 1 : at;
  // (nothing of it would stay, or only the head of a table)
  if (!inner && (at === 0 || parts[at - 1].tagName === "THEAD" || parts[at - 1].tagName === "SUMMARY")) return null;
  const rest = block.cloneNode(false);
  rest.removeAttribute("id");
  if (block.tagName === "TABLE" && block.tHead) rest.append(block.tHead.cloneNode(true));
  if (inner) rest.append(inner);
  rest.append(...parts.slice(from));
  if (block.tagName === "OL") rest.start = (block.start || 1) + parts.slice(0, from).filter((part) => part.tagName === "LI").length;
  if (block.tagName === "DETAILS") rest.open = true;
  return rest;
}

/** A paragraph, cut between two of its lines. */
function cutLines(block, foot) {
  const limit = foot - LINE;  // a line that starts below this is over
  const range = document.createRange();
  const top = (node, offset) => {
    range.setStart(node, offset);
    range.setEnd(node, offset + 1);
    const box = range.getClientRects()[0];
    return box ? box.top : -Infinity;
  };
  const texts = document.createTreeWalker(block, NodeFilter.SHOW_TEXT);
  for (let node = texts.nextNode(); node; node = texts.nextNode()) {
    const length = node.data.length;
    if (length === 0 || top(node, length - 1) <= limit) continue;
    let [low, high] = [0, length - 1];  // the first character below the limit
    while (low < high) {
      const middle = (low + high) >> 1;
      if (top(node, middle) > limit) high = middle;
      else low = middle + 1;
    }
    // (math, and what is worked out, is not cut: it goes over whole)
    const whole = node.parentElement.closest(".math, .computed, a, code");
    if (whole && block.contains(whole) && whole !== block) range.setStartBefore(whole);
    else range.setStart(node, low);
    range.setEndAfter(block.lastChild);
    const before = document.createRange();
    before.selectNodeContents(block);
    before.setEnd(range.startContainer, range.startOffset);
    if (before.toString().trim() === "") return null;  // nothing of it would stay
    const rest = block.cloneNode(false);
    rest.removeAttribute("id");
    rest.append(range.extractContents());
    return rest;
  }
  return null;
}
