// Impagina in SVG ogni formula a blocco ($$…$$) dei libri in books/**.md e dei formulari
// in content/formulari/*.md.
// Uso (dalla radice del repo):  npm --prefix tools install && node tools/mathsvg.mjs
// Scrive books/_math/<sha1(tex)>.svg (stesso nome calcolato da prep-core/src/latex.rs).
// Gli SVG usano currentColor: l'app li colora secondo il tema chiaro/scuro.
// Formule troppo larghe per un telefono: oltre all'SVG intero scrive le righe (a capo prima
// di =, frecce, \approx… o al posto di \quad) e le elenca nell'attributo data-righe
// dell'SVG intero (sha1 di ogni riga, separati da spazi; vuoto se non si può spezzare).
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync, readdirSync, statSync, mkdirSync, existsSync } from "node:fs";
import { join } from "node:path";
import { mathjax } from "mathjax-full/js/mathjax.js";
import { TeX } from "mathjax-full/js/input/tex.js";
import { SVG } from "mathjax-full/js/output/svg.js";
import { liteAdaptor } from "mathjax-full/js/adaptors/liteAdaptor.js";
import { RegisterHTMLHandler } from "mathjax-full/js/handlers/html.js";
import { AllPackages } from "mathjax-full/js/input/tex/AllPackages.js";

const EX_PX = 8.5; // 1ex in px a corpo 16-17px
const RIGA_PX = 270; // larghezza massima di una riga (px dell'SVG): ~310 px sullo schermo di un telefono
const adaptor = liteAdaptor();
RegisterHTMLHandler(adaptor);
const doc = mathjax.document("", {
  InputJax: new TeX({ packages: AllPackages.filter((p) => p !== "bussproofs") }),
  OutputJax: new SVG({ fontCache: "none" }),
});

function walk(dir, out = []) {
  for (const f of readdirSync(dir)) {
    const p = join(dir, f);
    if (statSync(p).isDirectory()) walk(p, out);
    else if (p.endsWith(".md")) out.push(p);
  }
  return out;
}

function formulas(md) {
  const res = [];
  const lines = md.split("\n");
  for (let i = 0; i < lines.length; i++) {
    const t = lines[i].trim();
    const m = t.match(/^\$\$(.+)\$\$$/);
    if (m && !m[1].includes("$$") && m[1].trim()) res.push(m[1].trim());
    else if (t === "$$") {
      const buf = [];
      for (i++; i < lines.length && lines[i].trim() !== "$$"; i++) buf.push(lines[i].trim());
      res.push(buf.join(" ").trim());
    }
  }
  return res;
}

// «\\comando» scritto per errore vale «\comando» (come in prep-core/src/latex.rs)
const fixTex = (tex) => tex.replace(/\\\\(?=[A-Za-z])/g, "\\");

const GAPS = ["qquad", "quad"];
const RELS = ["to", "rightarrow", "longrightarrow", "Rightarrow", "Longrightarrow", "leftrightarrow",
  "Leftrightarrow", "longleftrightarrow", "Longleftrightarrow", "rightleftharpoons", "xrightarrow",
  "xleftarrow", "xrightleftharpoons", "mapsto", "longmapsto", "implies", "iff", "approx", "gg", "ll"];

// Pezzi al livello più esterno (fuori da graffe, parentesi, \left…\right, \begin…\end):
// [{ tex, gap }] dove gap dice che prima del pezzo c'era un \quad/\qquad.
function pieces(tex) {
  const out = [];
  let cur = "", gap = false, depth = 0, env = 0, lr = 0;
  const cut = (nextGap) => {
    if (cur.trim() && cur.trim() !== ",") out.push({ tex: cur.trim(), gap });
    cur = ""; gap = nextGap;
  };
  for (let i = 0; i < tex.length;) {
    const c = tex[i];
    const top = depth === 0 && env === 0 && lr === 0;
    if (c === "\\") {
      const w = (tex.slice(i + 1).match(/^[A-Za-z]+/) || [""])[0];
      if (!w) { cur += tex.slice(i, i + 2); i += 2; continue; }
      if (w === "begin") env++; else if (w === "end") env--;
      else if (w === "left") lr++; else if (w === "right") lr--;
      if (top && GAPS.includes(w)) { cut(true); i += 1 + w.length; continue; }
      if (top && RELS.includes(w) && cur.trim()) cut(false);
      cur += "\\" + w; i += 1 + w.length; continue;
    }
    if (top && c === "=" && cur.trim() && !/[<>!:=]$/.test(cur.trim()) && tex[i + 1] !== "=") cut(false);
    if (c === "{" || c === "(" || c === "[") depth++;
    else if (c === "}" || c === ")" || c === "]") depth--;
    cur += c; i++;
  }
  cut(false);
  return out;
}

const widthOf = (svg) => parseFloat((svg.match(/<svg[^>]*?\swidth="([\d.]+)"/) || [0, "0"])[1]);

// Righe (testo TeX) che stanno in RIGA_PX, unendo i pezzi finché entrano; null se non serve o non si può.
function lines(tex) {
  const ps = pieces(fixTex(tex));
  if (ps.length < 2) return null;
  const res = [];
  let cur = ps[0].tex;
  for (const p of ps.slice(1)) {
    const cand = cur + (p.gap ? " \\quad " : " ") + p.tex;
    if (widthOf(render(cand)) <= RIGA_PX) cur = cand;
    else { res.push(cur); cur = p.tex; }
  }
  res.push(cur);
  return res.length > 1 ? res : null;
}

function render(tex) {
  const node = doc.convert(fixTex(tex), { display: true });
  let svg = adaptor.innerHTML(node);
  // ex -> px (resvg/Slint non conoscono la dimensione del font MathJax)
  svg = svg.replace(/(width|height)="([\d.]+)ex"/g, (_, a, v) => `${a}="${(parseFloat(v) * EX_PX).toFixed(2)}"`);
  svg = svg.replace(/ style="[^"]*"/, "");
  if (!svg.includes("xmlns=")) svg = svg.replace("<svg", '<svg xmlns="http://www.w3.org/2000/svg"');
  // colore pieno: l'app ricolora l'immagine
  svg = svg.replaceAll("currentColor", "#000");
  return svg;
}

const keyOf = (tex) => createHash("sha1").update(tex.trim()).digest("hex");

// SVG intero, con le righe se è troppo largo (le righe sono scritte accanto)
function toSvg(tex) {
  let svg = render(tex);
  if (svg.includes("merror")) throw new Error("errore TeX");
  if (widthOf(svg) > RIGA_PX) {
    const ls = lines(tex) || [];
    const keys = [];
    for (const l of ls) {
      const s = render(l);
      if (s.includes("merror")) { keys.length = 0; break; }
      const out = join(outDir, `${keyOf(l)}.svg`);
      if (!existsSync(out)) writeFileSync(out, s + "\n");
      keys.push(keyOf(l));
    }
    svg = svg.replace("<svg", `<svg data-righe="${keys.join(" ")}"`);
  }
  return svg + "\n";
}

const root = process.argv[2] || ".";
const books = join(root, "books");
const outDir = join(books, "_math");
mkdirSync(outDir, { recursive: true });
let made = 0, skipped = 0, failed = 0;
const formulari = join(root, "content", "formulari");
const sources = [...walk(books), ...(existsSync(formulari) ? walk(formulari) : [])];
for (const f of sources) {
  for (const tex of formulas(readFileSync(f, "utf8"))) {
    const out = join(outDir, `${keyOf(tex)}.svg`);
    // già fatto, oppure largo ma già con le righe: niente da rifare (si rifanno sempre quelle
    // con «\\comando», impaginate male dalle versioni precedenti di questo script)
    if (existsSync(out) && !/\\\\[A-Za-z]/.test(tex)) {
      const old = readFileSync(out, "utf8");
      if (old.includes("data-righe=") || widthOf(old) <= RIGA_PX) { skipped++; continue; }
    }
    try {
      writeFileSync(out, toSvg(tex));
      made++;
    } catch (e) {
      failed++;
      console.error(`✗ ${f}: ${tex}  (${e.message})`);
    }
  }
}
console.log(`formule: ${made} nuove, ${skipped} già presenti, ${failed} non valide`);
