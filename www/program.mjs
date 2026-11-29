// The page's program, run.
//
// A page's ```python run blocks are one program, run from top to bottom by
// MicroPython (compute.py), and the {values} in its writing are worked out
// after them. A page can come from anywhere (any link, any page number), so
// its program is run where it can reach nothing: in a worker inside a frame
// that has no origin, no network and no storage, and that is stopped if it
// takes long. This module is that and nothing else: a program goes in as
// text, what it answers comes back as text, and whoever shows the page
// (the paper, or the page as it was read before) decides what to do with it.
//
// Moving a control does not run the whole page again: the worker
// (compute-worker.js) remembers how everything was after each block, and
// runs on from the block that asked for the control.

// The frame. It starts the worker from what it is handed, passes runs on to
// it, and starts it afresh if a run does not come back in time.
const FRAME = `<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval' blob:; worker-src blob:; connect-src blob:">
<script>
let worker, made, running, watch;
addEventListener("securitypolicyviolation", (event) => parent.postMessage({ broken: "blocked: " + event.violatedDirective + " " + event.blockedURI }, "*"));
const LONG = 3000;
function start() {
  worker = new Worker(made);
  worker.onmessage = (event) => {
    if (event.data.ready) { parent.postMessage({ ready: true }, "*"); return; }
    if (!running || event.data.id !== running) return;
    clearTimeout(watch);
    running = undefined;
    parent.postMessage(event.data, "*");
  };
  worker.onerror = (event) => parent.postMessage({ broken: "The page's program could not be started: " + (event.message || "its worker failed") }, "*");
}
onmessage = (event) => {
  const asked = event.data;
  if (asked.loader) {
    const wasm = URL.createObjectURL(new Blob([asked.wasm], { type: "application/wasm" }));
    // (The loader is a module, and a frame like this one can only start
    // workers that are not: so it is written into the worker, without what
    // makes it a module.)
    const loader = asked.loader.replace(/export default [^;]*;/, "").replace("export async function loadMicroPython", "async function loadMicroPython")
      .split("import.meta.url").join("self.location.href")
      // (and it is made to hand out the interpreter's memory itself, which the worker marks pieces of)
      .replace("wasmMemory=wasmExports.memory", "wasmMemory=Module.memoryItself=wasmExports.memory");
    const code = '(async () => {' + loader + ';\\n' +
      'const WASM = "' + wasm + '"; const PRELUDE = ' + JSON.stringify(asked.prelude) + ';\\n' +
      asked.worker + '\\n})();';
    made = URL.createObjectURL(new Blob([code], { type: "text/javascript" }));
    start();
    return;
  }
  running = asked.id;
  worker.postMessage(asked);
  watch = setTimeout(() => {
    worker.terminate();
    running = undefined;
    parent.postMessage({ id: asked.id, failed: "It took too long, and was stopped." }, "*");
    start();
  }, LONG);
};
</script>`;

let frame;
let starting;
let asked = 0;
const waiting = new Map();

function sandbox() {
  starting ??= (async () => {
    const file = (name) => fetch(new URL(`./micropython/${name}`, document.baseURI));
    const [loader, wasm, prelude, worker] = await Promise.all([
      file("micropython.mjs").then((got) => got.text()),
      file("micropython.wasm").then((got) => got.arrayBuffer()),
      file("compute.py").then((got) => got.text()),
      file("compute-worker.js").then((got) => got.text()),
    ]);
    frame = document.createElement("iframe");
    frame.setAttribute("sandbox", "allow-scripts");
    frame.setAttribute("aria-hidden", "true");
    frame.style.display = "none";
    frame.srcdoc = FRAME;
    const loaded = new Promise((resolve) => frame.addEventListener("load", resolve, { once: true }));
    const ready = new Promise((resolve, reject) => {
      window.addEventListener("message", (event) => {
        if (event.source !== frame.contentWindow) return;
        if (event.data.ready) resolve();
        else if (event.data.broken) reject(new Error(event.data.broken));
        else if (waiting.has(event.data.id)) {
          waiting.get(event.data.id)(event.data);
          waiting.delete(event.data.id);
        }
      });
    });
    document.body.append(frame);
    await loaded;
    frame.contentWindow.postMessage({ loader, wasm, prelude, worker }, "*");
    await ready;
  })();
  return starting;
}

/** Runs a page's program; resolves to what compute.py answers. */
export async function run(program) {
  await sandbox();
  const id = ++asked;
  const answer = await new Promise((resolve) => {
    waiting.set(id, resolve);
    frame.contentWindow.postMessage({ id, payload: JSON.stringify(program) }, "*");
  });
  if (answer.failed !== undefined) throw new Error(answer.failed);
  return JSON.parse(answer.result);
}

