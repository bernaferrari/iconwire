import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { renderToString } from "react-dom/server";
import { Docs, guides } from "./Docs";
const template = readFileSync("dist/docs.html", "utf8");
const origin = "https://iconwire.vercel.app";
mkdirSync("dist/docs", { recursive: true });
for (const { url, title, description } of guides) {
  const html = template
    .replaceAll("IconWire Docs", title + " | IconWire Docs")
    .replaceAll("Guide summary", description)
    .replaceAll(origin + "/docs", origin + url)
    .replace("<!--app-->", () => renderToString(<Docs path={url} />));
  writeFileSync("dist" + url + ".html", html);
}
writeFileSync(
  "dist/sitemap.xml",
  readFileSync("public/sitemap.xml", "utf8").replace(
    "</urlset>",
    guides
      .map(({ url }) => "  <url><loc>" + origin + url + "</loc></url>")
      .join("\n") + "\n</urlset>",
  ),
);
