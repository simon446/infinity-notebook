import{c as y,e as b,f as w}from"./chunk-UI4PJVQL.js";import"./chunk-JLOH654G.js";import"./chunk-EMBIDUMY.js";var{escapeHtml:x}=w.utils,A=`<!doctype html><meta charset="utf-8">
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
<\/script>`,u,v,L=0,p=new Map;function N(){return v??=(async()=>{let r=n=>fetch(new URL(`./micropython/${n}`,document.baseURI)),[t,l,i,o]=await Promise.all([r("micropython.mjs").then(n=>n.text()),r("micropython.wasm").then(n=>n.arrayBuffer()),r("compute.py").then(n=>n.text()),r("compute-worker.js").then(n=>n.text())]);u=document.createElement("iframe"),u.setAttribute("sandbox","allow-scripts"),u.setAttribute("aria-hidden","true"),u.style.display="none",u.srcdoc=A;let e=new Promise(n=>u.addEventListener("load",n,{once:!0})),a=new Promise((n,s)=>{window.addEventListener("message",c=>{c.source===u.contentWindow&&(c.data.ready?n():c.data.broken?s(new Error(c.data.broken)):p.has(c.data.id)&&(p.get(c.data.id)(c.data),p.delete(c.data.id)))})});document.body.append(u),await e,u.contentWindow.postMessage({loader:t,wasm:l,prelude:i,worker:o},"*"),await a})(),v}async function R(r){await N();let t=++L,l=await new Promise(i=>{p.set(t,i),u.contentWindow.postMessage({id:t,payload:JSON.stringify(r)},"*")});if(l.failed!==void 0)throw new Error(l.failed);return JSON.parse(l.result)}var E=new WeakMap,q=/^\s*([A-Za-z_]\w*)\s*=\s*(?:slider|number|text|checkbox)\s*\(/gm;function C(r,t,l){let i=document.createElement("div");i.className=`control ${r.kind}`;let o=document.createElement("span");o.className="control-name",o.textContent=t,o.setAttribute("aria-hidden","true");let e=document.createElement("input");e.type={slider:"range",number:"number",text:"search",checkbox:"checkbox"}[r.kind],e.setAttribute("aria-label",`Value of the variable ${t}`);for(let[s,c]of[["autocomplete","off"],["autocorrect","off"],["autocapitalize","off"],["spellcheck","false"],["data-1p-ignore",""],["data-lpignore","true"],["data-form-type","other"]])e.setAttribute(s,c);r.kind==="number"&&(e.step="any"),i.append(o,e);let a;r.kind==="slider"&&(a=document.createElement("output"),i.append(a));let n=()=>r.kind==="checkbox"?e.checked:r.kind==="text"?e.value:e.value===""?null:Number(e.value);return e.addEventListener("input",()=>{a&&(a.textContent=e.value),l(n())}),i.update=s=>{s.kind==="slider"&&([e.min,e.max,e.step]=[s.low,s.high,s.step]),document.activeElement!==e&&(s.kind==="checkbox"?e.checked=!!s.value:String(e.value)!==String(s.value)&&(e.value=s.value)),a&&(a.textContent=e.value)},i.update(r),i}function h(r,t,l){t.answer=l,[...r.querySelectorAll(".cell[data-cell]")].forEach((o,e)=>{let a=l.cells[e];if(!a)return;let n=o.querySelector(":scope > .controls"),s=o.querySelector(":scope > .out");n||(n=document.createElement("div"),n.className="controls",s=document.createElement("div"),s.className="out",o.append(n,s));let c=l.controls.map((d,m)=>({spec:d,at:m})).filter(({spec:d})=>d.cell===e),g=[...o.dataset.source.matchAll(q)].map(d=>d[1]),k=c.map(({spec:d})=>d.kind).join();n.dataset.kinds!==k?(n.dataset.kinds=k,n.replaceChildren(...c.map(({spec:d,at:m},M)=>C(d,g.length===c.length?g[M]:d.kind,S=>{t.values[m]=S,t.again()})))):c.forEach(({spec:d},m)=>n.children[m].update(d));let f=a.out.map(d=>d.kind==="markdown"?w.render(d.text,{nested:!0}):`<p class="answer">${x(d.text.replace(/\n+$/,"")).replace(/\n/g,"<br>")}</p>`);a.error&&f.push(`<p class="answer wrong">${x(a.error)}</p>`),y(s,f.join(`
`)),b(s),o.classList.toggle("blank",c.length===0&&f.length===0)}),[...r.querySelectorAll(".computed")].forEach((o,e)=>{let a=l.values[e];if(!a)return;let n=a.error===void 0?a.text:`{${o.dataset.expr}}`;o.textContent!==n&&(o.textContent=n),o.classList.toggle("wrong",a.error!==void 0),o.title=a.error??"",t.written.set(o.dataset.expr,a.error===void 0?a.text:void 0)})}function P(r){let t=E.get(r);t||(t={cells:void 0,values:[],written:new Map,running:!1,wanted:!1},E.set(r,t),t.again=async()=>{if(t.running){t.wanted=!0;return}t.running=!0;do{t.wanted=!1;let e=[...r.querySelectorAll(".cell[data-cell]")].map(n=>n.dataset.source),a=[...r.querySelectorAll(".computed")].map(n=>n.dataset.expr);if(e.length+a.length===0)break;try{h(r,t,await R({cells:e,exprs:a,values:t.values}))}catch(n){h(r,t,{controls:[],cells:e.map(()=>({out:[],error:n.message})),values:a.map(()=>({error:n.message}))})}}while(t.wanted);t.running=!1});let l=[...r.querySelectorAll(".cell[data-cell]")].map(e=>e.dataset.source),i=t.cells??[],o=0;for(;o<l.length&&o<i.length&&l[o]===i[o];)o++;if(o<i.length||l.length!==i.length){let e=(t.answer?.controls??[]).filter(a=>a.cell<o).length;t.values=t.values.slice(0,e)}t.cells=l;for(let e of r.querySelectorAll(".computed")){let a=t.written.get(e.dataset.expr);a!==void 0&&e.textContent!==a&&(e.textContent=a)}t.answer&&r.querySelector(".cell[data-cell]:empty")&&h(r,t,t.answer),t.again()}export{P as compute};
