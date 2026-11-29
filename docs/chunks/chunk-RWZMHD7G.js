var p=`<!doctype html><meta charset="utf-8">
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
<\/script>`,t,d,u=0,s=new Map;function f(){return d??=(async()=>{let n=e=>fetch(new URL(`./micropython/${e}`,document.baseURI)),[o,r,i,c]=await Promise.all([n("micropython.mjs").then(e=>e.text()),n("micropython.wasm").then(e=>e.arrayBuffer()),n("compute.py").then(e=>e.text()),n("compute-worker.js").then(e=>e.text())]);t=document.createElement("iframe"),t.setAttribute("sandbox","allow-scripts"),t.setAttribute("aria-hidden","true"),t.style.display="none",t.srcdoc=p;let l=new Promise(e=>t.addEventListener("load",e,{once:!0})),m=new Promise((e,w)=>{window.addEventListener("message",a=>{a.source===t.contentWindow&&(a.data.ready?e():a.data.broken?w(new Error(a.data.broken)):s.has(a.data.id)&&(s.get(a.data.id)(a.data),s.delete(a.data.id)))})});document.body.append(t),await l,t.contentWindow.postMessage({loader:o,wasm:r,prelude:i,worker:c},"*"),await m})(),d}async function y(n){await f();let o=++u,r=await new Promise(i=>{s.set(o,i),t.contentWindow.postMessage({id:o,payload:JSON.stringify(n)},"*")});if(r.failed!==void 0)throw new Error(r.failed);return JSON.parse(r.result)}export{y as a};
