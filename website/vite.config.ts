import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import mdx from "@mdx-js/rollup";
import {
  remarkHeading,
  remarkStructure,
  rehypeCode,
  rehypeToc,
} from "fumadocs-core/mdx-plugins";

export default defineConfig(({ isSsrBuild }) => ({
  plugins: [
    {
      ...mdx({
        remarkPlugins: [
          remarkHeading,
          [remarkStructure, { exportAs: "structuredData" }],
        ],
        rehypePlugins: [rehypeCode, rehypeToc],
      }),
      enforce: "pre",
    },
    react(),
    tailwindcss(),
    {
      name: "docs-routes",
      configureServer(server) {
        server.middlewares.use((req, _res, next) => {
          if (
            req.url?.match(/^\/docs(?:\/|\?|$)/) &&
            req.headers.accept?.includes("text/html")
          )
            req.url = "/docs.html";
          next();
        });
      },
    },
  ],
  build: isSsrBuild
    ? { copyPublicDir: false }
    : { rolldownOptions: { input: ["index.html", "docs.html"] } },
  resolve: { alias: { "@": import.meta.dirname + "/src" } },
}));
