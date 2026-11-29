// QR codes for links to pages.

import qrcode from "qrcode-generator";

const QUIET = 4; // modules of white around the code, which scanners need

/**
 * A link to page `number` under `base` (the address of the notebook, without
 * its "#"), as the pieces a QR code holds it in. A QR code writes digits in
 * 3 1/3 bits each, capitals and digits in 5 1/2, and anything else in 8, so
 * the link is one made for it, not the short link that people pass around:
 *
 *   HTTPS://SIMON446.ME/   in capitals (a scheme and a host may be), 5 1/2 bits a character
 *   #.                     as it is, 8 bits a character ("." says digits follow)
 *   123456789...           the page number in decimal, 3 1/3 bits a digit
 *
 * Of the ways tried (the short link as it is, base 36 or base 43 in capitals,
 * "#page=" before the digits) this is the smallest for every size of page, and
 * holds a third more than the short link does.
 */
export function qrPieces(base, number) {
  const address = /^(https?:\/\/[a-z0-9.:-]+\/)(.*)$/i.exec(base);
  const pieces = address ? [[address[1].toUpperCase(), "Alphanumeric"], [`${address[2]}#.`, "Byte"]] : [[`${base}#.`, "Byte"]];
  return [...pieces, [String(number), "Numeric"]];
}

/** The link that `qrPieces` holds, as text. */
export const qrLink = (base, number) => qrPieces(base, number).map(([text]) => text).join("");

/**
 * How many bits a page number may have for its link to fit in the largest QR
 * code (version 40 with the least error correction: 23648 bits of data).
 */
export function qrCapacity(base) {
  const pieces = qrPieces(base, "");
  let room = 23648 - (4 + 14); // less the heading of the digits
  for (const [text, mode] of pieces.slice(0, -1)) {
    room -= mode === "Byte" ? 4 + 16 + 8 * new TextEncoder().encode(text).length : 4 + 13 + 11 * Math.floor(text.length / 2) + 6 * (text.length % 2);
  }
  // three digits take 10 bits, two take 7, one takes 4
  const digits = 3 * Math.floor(room / 10) + (room % 10 >= 7 ? 2 : room % 10 >= 4 ? 1 : 0);
  // every number of this many bits has at most that many digits
  return Math.floor(digits * Math.log2(10));
}

/**
 * The QR code for `pieces` (see qrPieces): its width in modules (quiet zone
 * included) and a test for which of them are dark.
 */
function modules(pieces) {
  // As much error correction as still fits; a long link leaves room for little.
  for (const level of ["M", "L"]) {
    try {
      const code = qrcode(0, level);
      for (const [text, mode] of pieces) code.addData(text, mode);
      code.make();
      const count = code.getModuleCount();
      return {
        size: count + 2 * QUIET,
        dark: (x, y) => x >= QUIET && y >= QUIET && x < count + QUIET && y < count + QUIET && code.isDark(y - QUIET, x - QUIET),
      };
    } catch {
      // too long for this level
    }
  }
  throw new Error("too long for a QR code");
}

/** The code as an SVG picture: black on white, sharp at any size. */
export function qrSvg(pieces) {
  const { size, dark } = modules(pieces);
  let path = "";
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      if (!dark(x, y)) continue;
      // one rectangle for each run of dark modules in a row
      let end = x;
      while (dark(end + 1, y)) end++;
      path += `M${x} ${y}h${end - x + 1}v1h-${end - x + 1}z`;
      x = end;
    }
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}" width="${size * 8}" height="${size * 8}" shape-rendering="crispEdges"><path fill="#fff" d="M0 0h${size}v${size}H0z"/><path d="${path}"/></svg>`;
}

/** The code as a PNG picture, about `pixels` wide, for where SVG is not taken. */
export function qrPng(pieces, pixels = 1024) {
  const { size, dark } = modules(pieces);
  const scale = Math.max(1, Math.round(pixels / size));
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size * scale;
  const context = canvas.getContext("2d");
  context.fillStyle = "#fff";
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.fillStyle = "#000";
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      if (dark(x, y)) context.fillRect(x * scale, y * scale, scale, scale);
    }
  }
  return new Promise((resolve, reject) => canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error("no picture"))), "image/png"));
}
