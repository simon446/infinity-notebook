// Runs a page's program, a block at a time, and remembers how everything
// was after each block (see compute.py and compute.mjs).
//
// This is the inside of a worker: compute.mjs puts MicroPython's loader in
// front of it, and WASM (where MicroPython itself is) and PRELUDE
// (compute.py) in its reach.
//
// "How everything was" is the whole of the interpreter's memory: every
// variable, object and half-run generator, exactly. Going back to it is
// putting that memory back. So a block never sees what a later block, or
// an earlier run of itself, did to the things it uses: the page always
// shows what running it from the top would show, without running it from
// the top.
//
// A picture of the memory is kept as pieces of 64 KB, and a piece that has
// not changed since the picture before is the same piece in both. A large
// thing made by the first block is so kept once, however many blocks
// follow it, not once for each.

/* global loadMicroPython, WASM, PRELUDE */

const PIECE = 65536;

const python = await loadMicroPython({ url: WASM, heapsize: 4 * 1024 * 1024, stdout() {}, stderr() {} });
const memory = () => python._module.HEAPU8;

// Telling whether a piece has changed is done by a mark made of its 64 KB
// (64 bits that any change to the piece changes, but for a chance in
// billions of billions), not by reading both pieces side by side: the mark
// is made by a few instructions of WebAssembly that read the interpreter's
// own memory at full speed. (tools/memory-mark.wat is their source.)
const MARKER = "AGFzbQEAAAABBwFgAn9/AX4CDwEDaXRzBm1lbW9yeQIAAQMCAQAHCAEEbWFyawAACoQCAYECAQR+QtORjK2I0dqfJCECQsTmwZvgxeKMEyEDQtDj/MyihM6EpH8hBEKJ2bnijtO+lwghBSAAIAFqIQEDQCAAIAFPRQRAIAIgACkDAIVClfip+pe33puef35CHYkhAiADIAApAwiFQpX4qfqXt96bnn9+Qh2JIQMgBCAAKQMQhUKV+Kn6l7fem55/fkIdiSEEIAUgACkDGIVClfip+pe33puef35CHYkhBSAAQSBqIQAMAQsLIAJCucuT59Htkay/f34gA0IRiYVC66PEmbG3kuiUf34gBEIfiYVCucuT59Htkay/f34gBUIviYUiAkIgiCAChULro8SZsbeS6JR/fgs=";
const { mark } = new WebAssembly.Instance(
  new WebAssembly.Module(Uint8Array.from(atob(MARKER), (letter) => letter.charCodeAt(0))),
  { its: { memory: python._module.memoryItself } },
).exports;

const NOTHING = { mark: undefined, bytes: new Uint8Array(PIECE) }; // a piece with nothing in it, shared by all

/** A picture of the memory: its pieces, those unchanged since `before` being the very ones of `before`. */
function picture(before) {
  const bytes = memory();
  const pieces = new Array(Math.ceil(bytes.length / PIECE));
  for (let index = 0; index < pieces.length; index++) {
    const made = mark(index * PIECE, PIECE);
    const known = before?.[index] ?? NOTHING;
    pieces[index] = made === known.mark ? known
      : made === NOTHING.mark ? NOTHING
      : { mark: made, bytes: bytes.slice(index * PIECE, (index + 1) * PIECE) };
  }
  return pieces;
}

let known; // the picture the memory is known to be exactly as, if any

/**
 * Puts the memory back as it is in `pieces`. Where it is known to be as in
 * another picture, only the pieces in which the two differ are put back.
 * (Memory can have grown since a picture; what is beyond the picture was
 * empty.)
 */
function putBack(pieces) {
  const bytes = memory();
  const count = Math.ceil(bytes.length / PIECE);
  for (let index = 0; index < count; index++) {
    const piece = pieces[index] ?? NOTHING;
    if (known === undefined || (known[index] ?? NOTHING) !== piece) bytes.set(piece.bytes, index * PIECE);
  }
  known = pieces;
}

function call(name, argument) {
  python.globals.set("__payload", JSON.stringify(argument));
  python.runPython(`__result = ${name}(__payload)`);
  return JSON.parse(python.globals.get("__result"));
}

python.runPython(PRELUDE);
python.runPython("__begin()");
{
  // the mark of a piece with nothing in it: of any that is all zeros now, or failing that of one emptied for a moment
  const bytes = memory();
  const kept = bytes.slice(bytes.length - PIECE);
  bytes.fill(0, bytes.length - PIECE);
  NOTHING.mark = mark(bytes.length - PIECE, PIECE);
  bytes.set(kept, bytes.length - PIECE);
}
const start = picture();   // before any block
known = start;
let done = [];             // for each block that has been run: its source, what it answered, the picture after it
let positions = [];        // where the controls were when they were
// A page whose program takes no time to speak of is simply run from the top
// each time, which is quicker than taking pictures of it. One that takes
// longer is run with a picture after each block, and from then on only
// from the block that something changed in.
const LONG = 12; // milliseconds
let careful = false;

const alike = (one, other) => (one ?? null) === (other ?? null);

onmessage = (event) => {
  const { id, payload } = event.data;
  try {
    const { cells, exprs, values } = JSON.parse(payload);
    // From which block on must the page be run? From the first whose source
    // has changed, or that asked for a control which has been moved since.
    let from = 0;
    let control = 0;
    for (; careful && from < done.length && from < cells.length && done[from].source === cells[from] && done[from].after; from++) {
      const asked = done[from].answer.controls.length;
      let moved = false;
      for (let index = control; index < control + asked; index++) moved ||= !alike(values[index], positions[index]);
      if (moved) break;
      control += asked;
    }
    done.length = from;
    putBack(from === 0 ? start : done[from - 1].after);
    const began = performance.now();
    // (a number made of the program up to and with each block, for its chance: see compute.py)
    let seed = 2166136261;
    const seeds = cells.map((source) => {
      for (const letter of `${source}\u0000`) seed = Math.imul(seed ^ letter.codePointAt(0), 16777619) >>> 0;
      return seed;
    });
    for (let cell = from; cell < cells.length; cell++) {
      known = undefined; // (the block changes the memory)
      const answer = call("__cell", { source: cells[cell], values, cell, seed: seeds[cell] });
      const after = careful ? picture(cell === 0 ? start : done[cell - 1].after) : undefined;
      if (after) known = after;
      done.push({ source: cells[cell], answer, after });
    }
    const took = performance.now() - began;
    // The values in the writing are worked out last, and leave no trace:
    // the memory is put back before anything else is run.
    known = undefined;
    const worked = call("__values", exprs);
    positions = values.slice();
    const kept = new Set(start);
    for (const { after } of done) for (const piece of after ?? []) kept.add(piece);
    kept.delete(NOTHING);
    postMessage({
      id,
      result: JSON.stringify({
        cells: done.map(({ answer }) => ({ out: answer.out, error: answer.error })),
        controls: done.flatMap(({ answer }) => answer.controls),
        values: worked,
        ran: cells.length - from,
        kept: kept.size * PIECE,
      }),
    });
    if (!careful && from === 0 && took > LONG) careful = true;
  } catch (problem) {
    // (nothing can be trusted now: from the top, next time)
    done = [];
    known = undefined;
    postMessage({ id, failed: String(problem) });
  }
};
postMessage({ ready: true });
