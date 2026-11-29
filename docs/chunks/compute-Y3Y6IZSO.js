import{c as k,e as b,f as g}from"./chunk-FJX22ECK.js";import"./chunk-JLOH654G.js";import"./chunk-EMBIDUMY.js";var{escapeHtml:v}=g.utils,A=`<!doctype html><meta charset="utf-8">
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
      .split("import.meta.url").join("self.location.href");
    const code = '(async () => {' + loader + ';\\n' +
      'const python = await loadMicroPython({ url: "' + wasm + '", heapsize: 16 * 1024 * 1024, stdout() {}, stderr() {} });' +
      'python.runPython(' + JSON.stringify(asked.prelude) + ');' +
      'onmessage = (event) => { try { python.globals.set("__payload", event.data.payload); python.runPython("__result = __run(__payload)");' +
      ' postMessage({ id: event.data.id, result: python.globals.get("__result") }); } catch (problem) { postMessage({ id: event.data.id, failed: String(problem) }); } };' +
      'postMessage({ ready: true }); })();';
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
<\/script>`,c,x,L=0,m=new Map;function N(){return x??=(async()=>{let a=n=>fetch(new URL(`./micropython/${n}`,document.baseURI)),[e,l,s]=await Promise.all([a("micropython.mjs").then(n=>n.text()),a("micropython.wasm").then(n=>n.arrayBuffer()),a("compute.py").then(n=>n.text())]);c=document.createElement("iframe"),c.setAttribute("sandbox","allow-scripts"),c.setAttribute("aria-hidden","true"),c.style.display="none",c.srcdoc=A;let r=new Promise(n=>c.addEventListener("load",n,{once:!0})),t=new Promise((n,d)=>{window.addEventListener("message",o=>{o.source===c.contentWindow&&(o.data.ready?n():o.data.broken?d(new Error(o.data.broken)):m.has(o.data.id)&&(m.get(o.data.id)(o.data),m.delete(o.data.id)))})});document.body.append(c),await r,c.contentWindow.postMessage({loader:e,wasm:l,prelude:s},"*"),await t})(),x}async function _(a){await N();let e=++L,l=await new Promise(s=>{m.set(e,s),c.contentWindow.postMessage({id:e,payload:JSON.stringify(a)},"*")});if(l.failed!==void 0)throw new Error(l.failed);return JSON.parse(l.result)}var E=new WeakMap,q=/^\s*([A-Za-z_]\w*)\s*=\s*(?:slider|number|text|checkbox)\s*\(/gm;function C(a,e,l){let s=document.createElement("div");s.className=`control ${a.kind}`;let r=document.createElement("span");r.className="control-name",r.textContent=e,r.setAttribute("aria-hidden","true");let t=document.createElement("input");t.type={slider:"range",number:"number",text:"search",checkbox:"checkbox"}[a.kind],t.setAttribute("aria-label",`Value of the variable ${e}`);for(let[o,u]of[["autocomplete","off"],["autocorrect","off"],["autocapitalize","off"],["spellcheck","false"],["data-1p-ignore",""],["data-lpignore","true"],["data-form-type","other"]])t.setAttribute(o,u);a.kind==="number"&&(t.step="any"),s.append(r,t);let n;a.kind==="slider"&&(n=document.createElement("output"),s.append(n));let d=()=>a.kind==="checkbox"?t.checked:a.kind==="text"?t.value:t.value===""?null:Number(t.value);return t.addEventListener("input",()=>{n&&(n.textContent=t.value),l(d())}),s.update=o=>{o.kind==="slider"&&([t.min,t.max,t.step]=[o.low,o.high,o.step]),document.activeElement!==t&&(o.kind==="checkbox"?t.checked=!!o.value:String(t.value)!==String(o.value)&&(t.value=o.value)),n&&(n.textContent=t.value)},s.update(a),s}function h(a,e,l){e.answer=l,[...a.querySelectorAll(".cell[data-cell]")].forEach((r,t)=>{let n=l.cells[t];if(!n)return;let d=r.querySelector(":scope > .controls"),o=r.querySelector(":scope > .out");d||(d=document.createElement("div"),d.className="controls",o=document.createElement("div"),o.className="out",r.append(d,o));let u=l.controls.map((i,p)=>({spec:i,at:p})).filter(({spec:i})=>i.cell===t),w=[...r.dataset.source.matchAll(q)].map(i=>i[1]),y=u.map(({spec:i})=>i.kind).join();d.dataset.kinds!==y?(d.dataset.kinds=y,d.replaceChildren(...u.map(({spec:i,at:p},M)=>C(i,w.length===u.length?w[M]:i.kind,S=>{e.values[p]=S,e.again()})))):u.forEach(({spec:i},p)=>d.children[p].update(i));let f=n.out.map(i=>i.kind==="markdown"?g.render(i.text,{nested:!0}):`<p class="answer">${v(i.text.replace(/\n+$/,"")).replace(/\n/g,"<br>")}</p>`);n.error&&f.push(`<p class="answer wrong">${v(n.error)}</p>`),k(o,f.join(`
`)),b(o),r.classList.toggle("blank",u.length===0&&f.length===0)}),[...a.querySelectorAll(".computed")].forEach((r,t)=>{let n=l.values[t];if(!n)return;let d=n.error===void 0?n.text:`{${r.dataset.expr}}`;r.textContent!==d&&(r.textContent=d),r.classList.toggle("wrong",n.error!==void 0),r.title=n.error??"",e.written.set(r.dataset.expr,n.error===void 0?n.text:void 0)})}function R(a){let e=E.get(a);e||(e={key:void 0,values:[],written:new Map,running:!1,wanted:!1},E.set(a,e),e.again=async()=>{if(e.running){e.wanted=!0;return}e.running=!0;do{e.wanted=!1;let s=[...a.querySelectorAll(".cell[data-cell]")].map(t=>t.dataset.source),r=[...a.querySelectorAll(".computed")].map(t=>t.dataset.expr);if(s.length+r.length===0)break;try{h(a,e,await _({cells:s,exprs:r,values:e.values}))}catch(t){h(a,e,{controls:[],cells:s.map(()=>({out:[],error:t.message})),values:r.map(()=>({error:t.message}))})}}while(e.wanted);e.running=!1});let l=JSON.stringify([...a.querySelectorAll(".cell[data-cell]")].map(s=>s.dataset.source));l!==e.key&&(e.key=l,e.values=[]);for(let s of a.querySelectorAll(".computed")){let r=e.written.get(s.dataset.expr);r!==void 0&&s.textContent!==r&&(s.textContent=r)}e.answer&&a.querySelector(".cell[data-cell]:empty")&&h(a,e,e.answer),e.again()}export{R as compute};
