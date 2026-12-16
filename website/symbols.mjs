import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
const root = "node_modules/@material-symbols/svg-400";
const featured =
  "home favorite star search settings notifications person mail shopping_cart check_circle delete add_circle bookmark send photo_camera local_fire_department cloud download lock bolt schedule share thumb_up music_note flight explore calendar_today visibility language chat android code palette dark_mode key rocket_launch".split(
    " ",
  );
const names = [
  ...new Set([
    ...featured,
    ...readdirSync(root + "/outlined")
      .filter((f) => f.endsWith(".svg") && !f.endsWith("-fill.svg"))
      .map((f) => f.slice(0, -4)),
  ]),
];
function path(style, name) {
  const svg = readFileSync(root + "/" + style + "/" + name + ".svg", "utf8");
  return [...svg.matchAll(/<path d="([^"]+)"/g)].map((m) => m[1]).join(" ");
}
const batch = 96;
mkdirSync("public/symbols", { recursive: true });
for (const style of ["outlined", "rounded", "sharp"]) {
  for (let i = 0; i < names.length; i += batch) {
    const data = names
      .slice(i, i + batch)
      .map((name) => [path(style, name), path(style, name + "-fill")]);
    writeFileSync(
      "public/symbols/" + style + "-" + i / batch + ".json",
      JSON.stringify(data),
    );
  }
}
const artwork = Object.fromEntries(
  [
    "favorite",
    "star",
    "bolt",
    "cloud",
    "music_note",
    "chat",
    "code",
    "rocket_launch",
  ].map((name) => [name, path("rounded", name + "-fill")]),
);
writeFileSync(
  "src/catalog.json",
  JSON.stringify({
    names,
    batch,
    artwork,
    initial: featured.map((name) => path("outlined", name)),
  }),
);
