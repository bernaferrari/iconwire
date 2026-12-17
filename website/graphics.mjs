// Run with pnpm graphics. Set CHROME_PATH to use another Chromium installation.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const chrome =
  process.env.CHROME_PATH ||
  (process.platform === "darwin"
    ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
    : "google-chrome");
const brand = '<header><img src="public/icon.svg" alt="">IconWire</header>';
const title = "<h1>Material Symbols<br><em>as source code.</em></h1>";

function symbol(name, style = "rounded", filled = true) {
  const svg = readFileSync(
    `node_modules/@material-symbols/svg-400/${style}/${name}${filled ? "-fill" : ""}.svg`,
    "utf8",
  );
  return `<i class="${name}">${svg}</i>`;
}

// Distances use a 1200-unit canvas. The wire and tile share a local center,
// so changing the preview's aspect ratio only moves the pair vertically.
function wiredSymbol(name, side, row, tilt, color, edge = tilt) {
  const { center, size, rise } = {
    top: { center: 186, size: 108, rise: 60 },
    middle: { center: 96, size: 96, rise: 0 },
    bottom: { center: 206.4, size: 100.8, rise: -65 },
  }[row];
  // Approach perpendicular to the rotated edge, with a straight final run.
  const angle = ((side === "left" ? edge : -edge) * Math.PI) / 180;
  const x = center - (size / 2 + 22) * Math.cos(angle);
  const y = -(size / 2 + 22) * Math.sin(angle);
  const lead =
    rise === 0
      ? `M0 ${-center * Math.tan(angle)}`
      : `M0 ${rise} H${x * 0.22} C${x * 0.55} ${rise} ${x - 32} ${y - 32 * Math.tan(angle)} ${x} ${y}`;
  return `<div class="tile ${row} ${side}" style="width:${center / 12}vw;height:${size / 12}vw">
    <svg viewBox="0 -90 ${center} 180" fill="none" stroke="${color}" stroke-width="2.5">
      <path d="${lead} L${center} 0"/>
    </svg>
    <div style="rotate:${tilt}deg">${symbol(name)}</div>
  </div>`;
}

const layouts = {
  migration: `<section>
    <strong>Before</strong><strong>After</strong>
    <div>${symbol("home")}Flutter</div>
    <code>Icon(Icons.home)</code><span>→</span><code>HomeIcon()</code>
    <div>${symbol("settings", "outlined", false)}Compose</div>
    <code>Icon(Icons.Outlined.Settings, …)</code><span>→</span><code>Icon(OutlinedSettings, …)</code>
  </section>`,
  editors: (theme) => `
    <section>Android Studio<div class="android-studio" style="--shot: url(public/screenshots/android-studio-${theme}.png)"></div></section>
    <section>VS Code<div class="vscode" style="--shot: url(public/screenshots/vscode-${theme}.png)"></div></section>`,
  variants: ["outlined", "rounded", "sharp"]
    .map(
      (style) =>
        `<section class="${style}"><div>${symbol("chat", style, false)}${symbol("chat", style)}</div>${style}</section>`,
    )
    .join(""),
  social: `<section>${brand}${title}<p>For Flutter and Compose</p></section>
    ${wiredSymbol("favorite", "left", "top", -12, "#fac1d1")}
    ${wiredSymbol("cloud", "left", "middle", 8, "#bad5fe", 0)}
    ${wiredSymbol("star", "left", "bottom", 9, "#ffdf94")}
    ${wiredSymbol("bolt", "right", "top", 13, "#cec5ff", 0)}
    ${wiredSymbol("chat", "right", "middle", -8, "#a9ead5")}
    ${wiredSymbol("code", "right", "bottom", -10, "#cec5ff")}`,
  banner: `<section>${brand}${title}
    <p>Generate Dart widgets for Flutter<br>or Kotlin vectors for Compose.</p></section>
    <aside>${["favorite", "bolt", "cloud", "chat", "home", "star", "music_note", "code", "folder"].map((name) => symbol(name)).join("")}</aside>`,
  guide: `<section>
    ${brand}
    <h1>Import a <em>Material Symbol</em></h1>
    <div>${symbol("visibility")} Preview the files <code>iconwire import home --dry-run</code></div>
    <div>${symbol("folder")} Generate the code <code>iconwire import home --auto-yes</code></div>
    <div>${symbol("home")} Use it in your app <code>HomeIcon() <span>or</span> OutlinedHome</code></div>
  </section>`,
};

const outputs = [
  ...["light", "dark"].flatMap((theme) => [
    ["editors", 760, 743, 2, `../docs/images/editors-${theme}.png`, theme],
    ["migration", 760, 188, 2, `../docs/images/migration-${theme}.png`, theme],
    ["variants", 760, 174, 2, `../docs/images/variants-${theme}.png`, theme],
  ]),
  ["social", 1200, 630, 1, "public/og.png"],
  ["social", 1280, 640, 2, "../docs/images/social-preview.png"],
  ["banner", 1280, 640, 2, "../docs/images/banner.png"],
  ["banner", 1280, 640, 2, "../docs/images/banner-dark.png", "dark"],
  ["guide", 1280, 604, 2, "../docs/images/how-it-works.png"],
];
const dir = mkdtempSync(join(tmpdir(), "iconwire-graphics-"));
const page = join(dir, "preview.html");
try {
  for (const [
    layout,
    width,
    height,
    scale,
    output,
    theme = "light",
  ] of outputs) {
    writeFileSync(
      page,
      `<!doctype html><meta charset="utf-8">
      <base href="${pathToFileURL(process.cwd() + "/")}">
      <link rel="stylesheet" href="graphics.css">
      <body class="${layout} ${theme}">${layout === "editors" ? layouts.editors(theme) : layouts[layout]}</body>`,
    );
    execFileSync(
      chrome,
      [
        "--headless",
        "--no-first-run",
        "--disable-gpu",
        "--hide-scrollbars",
        `--user-data-dir=${dir}/profile`,
        `--window-size=${width},${height}`,
        `--force-device-scale-factor=${scale}`,
        "--virtual-time-budget=1500",
        `--screenshot=${resolve(output)}`,
        pathToFileURL(page).href,
      ],
      { stdio: "pipe" },
    );
    console.log(output);
  }
} finally {
  rmSync(dir, { recursive: true, force: true });
}
