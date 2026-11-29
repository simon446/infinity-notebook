import{c as y,e as b,f as w}from"./chunk-FJX22ECK.js";import"./chunk-JLOH654G.js";import"./chunk-EMBIDUMY.js";var{escapeHtml:x}=w.utils,A=`<!doctype html><meta charset="utf-8">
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
<\/script>`,u,v,L=0,p=new Map;function N(){return v??=(async()=>{let n=r=>fetch(new URL(`./micropython/${r}`,document.baseURI)),[e,d,o,a]=await Promise.all([n("micropython.mjs").then(r=>r.text()),n("micropython.wasm").then(r=>r.arrayBuffer()),n("compute.py").then(r=>r.text()),n("compute-worker.js").then(r=>r.text())]);u=document.createElement("iframe"),u.setAttribute("sandbox","allow-scripts"),u.setAttribute("aria-hidden","true"),u.style.display="none",u.srcdoc=A;let t=new Promise(r=>u.addEventListener("load",r,{once:!0})),s=new Promise((r,i)=>{window.addEventListener("message",l=>{l.source===u.contentWindow&&(l.data.ready?r():l.data.broken?i(new Error(l.data.broken)):p.has(l.data.id)&&(p.get(l.data.id)(l.data),p.delete(l.data.id)))})});document.body.append(u),await t,u.contentWindow.postMessage({loader:e,wasm:d,prelude:o,worker:a},"*"),await s})(),v}async function R(n){await N();let e=++L,d=await new Promise(o=>{p.set(e,o),u.contentWindow.postMessage({id:e,payload:JSON.stringify(n)},"*")});if(d.failed!==void 0)throw new Error(d.failed);return JSON.parse(d.result)}var E=new WeakMap,q=/^\s*([A-Za-z_]\w*)\s*=\s*(?:slider|number|text|checkbox)\s*\(/gm;function C(n,e,d){let o=document.createElement("div");o.className=`control ${n.kind}`;let a=document.createElement("span");a.className="control-name",a.textContent=e,a.setAttribute("aria-hidden","true");let t=document.createElement("input");t.type={slider:"range",number:"number",text:"search",checkbox:"checkbox"}[n.kind],t.setAttribute("aria-label",`Value of the variable ${e}`);for(let[i,l]of[["autocomplete","off"],["autocorrect","off"],["autocapitalize","off"],["spellcheck","false"],["data-1p-ignore",""],["data-lpignore","true"],["data-form-type","other"]])t.setAttribute(i,l);n.kind==="number"&&(t.step="any"),o.append(a,t);let s;n.kind==="slider"&&(s=document.createElement("output"),o.append(s));let r=()=>n.kind==="checkbox"?t.checked:n.kind==="text"?t.value:t.value===""?null:Number(t.value);return t.addEventListener("input",()=>{s&&(s.textContent=t.value),d(r())}),o.update=i=>{i.kind==="slider"&&([t.min,t.max,t.step]=[i.low,i.high,i.step]),document.activeElement!==t&&(i.kind==="checkbox"?t.checked=!!i.value:String(t.value)!==String(i.value)&&(t.value=i.value)),s&&(s.textContent=t.value)},o.update(n),o}function k(n,e,d){e.answer=d,[...n.querySelectorAll(".cell[data-cell]")].forEach((a,t)=>{let s=d.cells[t];if(!s)return;let r=a.querySelector(":scope > .controls"),i=a.querySelector(":scope > .out");r||(r=document.createElement("div"),r.className="controls",i=document.createElement("div"),i.className="out",a.append(r,i));let l=d.controls.map((c,m)=>({spec:c,at:m})).filter(({spec:c})=>c.cell===t),h=[...a.dataset.source.matchAll(q)].map(c=>c[1]),g=l.map(({spec:c})=>c.kind).join();r.dataset.kinds!==g?(r.dataset.kinds=g,r.replaceChildren(...l.map(({spec:c,at:m},M)=>C(c,h.length===l.length?h[M]:c.kind,S=>{e.values[m]=S,e.again()})))):l.forEach(({spec:c},m)=>r.children[m].update(c));let f=s.out.map(c=>c.kind==="markdown"?w.render(c.text,{nested:!0}):`<p class="answer">${x(c.text.replace(/\n+$/,"")).replace(/\n/g,"<br>")}</p>`);s.error&&f.push(`<p class="answer wrong">${x(s.error)}</p>`),y(i,f.join(`
`)),b(i),a.classList.toggle("blank",l.length===0&&f.length===0)}),[...n.querySelectorAll(".computed")].forEach((a,t)=>{let s=d.values[t];if(!s)return;let r=s.error===void 0?s.text:`{${a.dataset.expr}}`;a.textContent!==r&&(a.textContent=r),a.classList.toggle("wrong",s.error!==void 0),a.title=s.error??"",e.written.set(a.dataset.expr,s.error===void 0?s.text:void 0)})}function P(n){let e=E.get(n);e||(e={key:void 0,values:[],written:new Map,running:!1,wanted:!1},E.set(n,e),e.again=async()=>{if(e.running){e.wanted=!0;return}e.running=!0;do{e.wanted=!1;let o=[...n.querySelectorAll(".cell[data-cell]")].map(t=>t.dataset.source),a=[...n.querySelectorAll(".computed")].map(t=>t.dataset.expr);if(o.length+a.length===0)break;try{k(n,e,await R({cells:o,exprs:a,values:e.values}))}catch(t){k(n,e,{controls:[],cells:o.map(()=>({out:[],error:t.message})),values:a.map(()=>({error:t.message}))})}}while(e.wanted);e.running=!1});let d=JSON.stringify([...n.querySelectorAll(".cell[data-cell]")].map(o=>o.dataset.source));d!==e.key&&(e.key=d,e.values=[]);for(let o of n.querySelectorAll(".computed")){let a=e.written.get(o.dataset.expr);a!==void 0&&o.textContent!==a&&(o.textContent=a)}e.answer&&n.querySelector(".cell[data-cell]:empty")&&k(n,e,e.answer),e.again()}export{P as compute};
