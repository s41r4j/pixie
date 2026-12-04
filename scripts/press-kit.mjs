// Makes the press kit's logos. First the wordmark ("Pixie" in Press Start 2P, the pixel font the
// app and the site write the name in, traced pixel by pixel into wordmark-*.svg) and the lockup
// (the :) mark beside it, as in the site's header: lockup-*.svg). Then PNGs of every brand SVG
// (resources/icons/brand) into resources/press/png/, on a transparent background, pixel-sharp.
// Run it again after a logo changes: `node scripts/press-kit.mjs` (needs Google Chrome;
// CHROME=/path/to/chrome to use another). The website build zips them with everything else.
import { spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname), "..");
const brand = path.join(root, "resources/icons/brand");
const out = path.join(root, "resources/press/png");
const bin = process.env.CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

// [svg, colour, widths]; the height follows the logo's own shape.
const jobs = [];
for (const c of ["white", "black"]) {
  jobs.push([`mark-${c}.svg`, null, [256, 512, 1024, 2048]]);
  jobs.push([`wordmark-${c}.svg`, null, [640, 1280, 2560]]);
  jobs.push([`lockup-${c}.svg`, null, [800, 1600, 3200]]);
}
for (const f of ["eon", "inos", "xtrem"]) {
  jobs.push([`face-${f}.svg`, "white", [512, 1024]]);
  jobs.push([`face-${f}.svg`, "black", [512, 1024]]);
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const port = 9300 + Math.floor(Math.random() * 300);
const chrome = spawn(bin, ["--headless", `--remote-debugging-port=${port}`, "--hide-scrollbars", "about:blank"], { stdio: "ignore" });
let target;
for (let i = 0; i < 80 && !target; i++) {
  await sleep(150);
  try {
    target = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page");
  } catch {}
}
if (!target) throw new Error(`Chrome didn't start (${bin})`);
const ws = new WebSocket(target.webSocketDebuggerUrl);
let id = 0;
const waiting = new Map();
const send = (method, params = {}) => new Promise((r) => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id && waiting.has(d.id)) waiting.get(d.id)(d.result); };
await new Promise((r) => (ws.onopen = r));
await send("Page.enable");
await send("Runtime.enable");
await send("Emulation.setDefaultBackgroundColorOverride", { color: { r: 0, g: 0, b: 0, a: 0 } });

// The wordmark: "Pixie" drawn at the font's own 8-pixel size and read back pixel by pixel.
const font = fs.readFileSync(path.join(root, "resources/fonts/PressStart2P-Regular.ttf")).toString("base64");
await send("Page.navigate", { url: "about:blank" });
await sleep(200);
const traced = await send("Runtime.evaluate", {
  awaitPromise: true,
  returnByValue: true,
  expression: `(async () => {
    const f = new FontFace("P2P", "url(data:font/ttf;base64,${font})");
    await f.load();
    document.fonts.add(f);
    const c = document.createElement("canvas");
    c.width = 64; c.height = 12;
    const g = c.getContext("2d");
    g.font = "8px P2P"; g.textBaseline = "top"; g.fillStyle = "#000";
    g.fillText("Pixie", 0, 0);
    const d = g.getImageData(0, 0, c.width, c.height).data;
    const on = [];
    for (let y = 0; y < c.height; y++) for (let x = 0; x < c.width; x++) if (d[(y * c.width + x) * 4 + 3] > 127) on.push([x, y]);
    return on;
  })()`,
});
const px = traced.result.value;
const box = (pts) => [Math.min(...pts.map((p) => p[0])), Math.min(...pts.map((p) => p[1])), Math.max(...pts.map((p) => p[0])) + 1, Math.max(...pts.map((p) => p[1])) + 1];
const [wx0, wy0, wx1, wy1] = box(px);
/** Runs of lit pixels in each row, as one path of rectangles `scale` units a pixel, starting at (ox, oy). */
const runs = (pts, scale, ox, oy) => {
  const rows = new Map();
  for (const [x, y] of pts) rows.set(y, [...(rows.get(y) ?? []), x]);
  let d = "";
  for (const [y, xs] of [...rows].sort((a, b) => a[0] - b[0])) {
    xs.sort((a, b) => a - b);
    for (let i = 0; i < xs.length; ) {
      let j = i;
      while (j + 1 < xs.length && xs[j + 1] === xs[j] + 1) j++;
      d += `M${ox + xs[i] * scale} ${oy + y * scale}h${(j - i + 1) * scale}v${scale}h-${(j - i + 1) * scale}z `;
      i = j + 1;
    }
  }
  return d.trim();
};
const markPts = [];
for (const [, x, y, w] of fs.readFileSync(path.join(brand, "mark-white.svg"), "utf8").matchAll(/M(\d+) (\d+)h(\d+)v1h-\d+z/g))
  for (let i = 0; i < +w; i++) markPts.push([+x + i, +y]);
const [mx0, my0, mx1, my1] = box(markPts);
// In the lockup the name's strokes are as thick as the mark's (the font draws 2 pixels thick,
// the mark 5), four of its pixels to the right, both centred in a frame as tall as the taller.
const s = Math.ceil(5 / 2);
const tx = mx1 - mx0 + 4 * s;
const H = Math.max(my1 - my0, (wy1 - wy0) * s);
const markY = Math.floor((H - (my1 - my0)) / 2);
const textY = Math.floor((H - (wy1 - wy0) * s) / 2);
const text = px.map(([x, y]) => [x - wx0, y - wy0]);
for (const [colour, fill] of [["white", "#FFFFFF"], ["black", "#000000"]]) {
  const svg = (vb, d) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" shape-rendering="crispEdges" aria-hidden="true">\n<path fill="${fill}" d="${d}"/>\n</svg>\n`;
  fs.writeFileSync(path.join(brand, `wordmark-${colour}.svg`), svg(`0 0 ${wx1 - wx0} ${wy1 - wy0}`, runs(text, 1, 0, 0)));
  const lockup = runs(markPts, 1, -mx0, markY - my0) + " " + runs(text, s, tx, textY);
  fs.writeFileSync(path.join(brand, `lockup-${colour}.svg`), svg(`0 0 ${tx + (wx1 - wx0) * s} ${H}`, lockup));
}
console.log(`wordmark ${wx1 - wx0}x${wy1 - wy0} pixels, lockup ${tx + (wx1 - wx0) * s}x${H}`);

fs.mkdirSync(out, { recursive: true });
let n = 0;
for (const [file, colour, widths] of jobs) {
  let svg = fs.readFileSync(path.join(brand, file), "utf8");
  // The faces are drawn in white; the black ones are the same pixels recoloured.
  if (colour === "black") svg = svg.replace(/#FFFFFF/gi, "#000000");
  const [, , vw, vh] = svg.match(/viewBox="([^"]+)"/)[1].split(/\s+/).map(Number);
  const name = file.replace(".svg", "") + (colour ? `-${colour}` : "");
  for (const w of widths) {
    const h = Math.round((w * vh) / vw);
    await send("Emulation.setDeviceMetricsOverride", { width: w, height: h, deviceScaleFactor: 1, mobile: false });
    const html = `<!doctype html><html><body style="margin:0;background:transparent"><img style="display:block;width:${w}px;height:${h}px" src="data:image/svg+xml;base64,${Buffer.from(svg).toString("base64")}"></body></html>`;
    await send("Page.navigate", { url: `data:text/html;base64,${Buffer.from(html).toString("base64")}` });
    await sleep(250);
    const shot = await send("Page.captureScreenshot", { format: "png", clip: { x: 0, y: 0, width: w, height: h, scale: 1 } });
    fs.writeFileSync(path.join(out, `${name}-${w}.png`), Buffer.from(shot.data, "base64"));
    n++;
  }
}
chrome.kill();
console.log(`${n} PNGs → ${path.relative(root, out)}/`);
process.exit(0);
