# IconWire website

Run `pnpm install` and `pnpm dev` in this directory with Node.js 24.
For a production preview, run `pnpm build` followed by `pnpm preview`.

## Vercel

Vercel deploys pushes to `main` from the `website` directory of
`bernaferrari/iconwire` to https://iconwire.vercel.app/.
The site is static and requires no environment variables.

## Symbol catalog

The dev and build scripts generate a searchable catalog from the installed
`@material-symbols/svg-400` package. The initial icons ship in the page and
the browser loads additional SVG path data by style and batch. The catalog
is a snapshot and can differ from the CLI's online index. The playground
only copies commands. Run them from the target project to preview changes.

Material Symbols are distributed under the [Apache 2.0 license](public/material-symbols-license.txt).

## Documentation

Edit the MDX guides in `src/docs/pages`. Register new pages in the ordered
`guides` array in `src/docs/Docs.tsx`. Fumadocs builds the navigation and
section search from this content. Vite compiles the docs separately from
the playground. The static render step writes HTML for each guide and adds
its URL to the sitemap. Vercel serves the pages without the .html suffix.

## Promotional images

Run `pnpm graphics` from this directory with Chrome installed. Set
`CHROME_PATH` if the browser is in a custom location. Edit the layouts in
`graphics.mjs` and the shared colors, shapes and typography in `graphics.css`.
This regenerates `public/og.png` and the social preview, banner, how-it-works
guide, editor screenshots, style comparison and migration examples in
`../docs/images`. The three README graphics have light and dark versions.
The editor pairs use
the same source screenshots as the website in `public/screenshots`.
