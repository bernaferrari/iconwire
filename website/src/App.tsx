import {
  ArrowRight,
  BookOpen,
  Download,
  Terminal,
  CodeXml,
  Smartphone,
  Moon,
  Sun,
} from "lucide-react";
import { GitHubIcon } from "./components/github-icon";
import { Button, buttonVariants } from "./components/ui/button";
import { Playground, Glyph, CopyButton } from "./Playground";
import { artwork } from "./catalog.json";
const repo = "https://github.com/bernaferrari/iconwire";
const docs = "/docs";
const downloads = docs + "#downloads";
export const markdown = `# IconWire

Generate local Dart widgets or Kotlin ImageVectors for Flutter, Jetpack Compose, and Compose Multiplatform. Only the icons you use go into your project.

[Download IconWire](https://iconwire.vercel.app/docs#downloads) · [Read the docs](https://iconwire.vercel.app/docs)

Preview an import from your project root.

    iconwire import favorite --dry-run

Preview an existing app's migration before applying changes from a clean Git worktree.

    iconwire migrate --dry-run

[Migration guide](https://iconwire.vercel.app/docs/migration)
`;
function ThemeToggle() {
  function toggle() {
    const root = document.documentElement;
    const choice =
      getComputedStyle(root).colorScheme === "dark" ? "light" : "dark";
    root.dataset.theme = choice;
    try {
      localStorage.setItem("iconwire-theme", choice);
    } catch {
      // Keep the choice for this page when storage is unavailable.
    }
  }
  return (
    <Button
      className="theme-toggle"
      variant="ghost"
      size="icon"
      onClick={toggle}
    >
      <span className="to-dark">
        <Moon aria-hidden />
        <span className="sr-only">Switch to dark mode</span>
      </span>
      <span className="to-light">
        <Sun aria-hidden />
        <span className="sr-only">Switch to light mode</span>
      </span>
    </Button>
  );
}
function Brand() {
  return (
    <a href="#" className="brand">
      <img src="/icon.svg" alt="" width="29" height="29" />
      IconWire
    </a>
  );
}
function Wires({ right = false }: { right?: boolean }) {
  const symbols: (keyof typeof artwork)[] = right
    ? ["bolt", "chat", "code"]
    : ["favorite", "cloud", "star"];
  return (
    <div className={"wires " + (right ? "right" : "left")} aria-hidden="true">
      <svg
        viewBox="0 0 440 470"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
      >
        <path d="M0 111H116Q138 111 153 96L178 71Q193 56 215 56H257Q278 56 278 77V122M0 263H105Q126 263 141 248L193 196Q208 181 230 181H288Q309 181 309 160V110M0 297H182Q203 297 218 312L251 345Q266 360 287 360H354M0 418H119Q140 418 155 403L189 369Q204 354 225 354H253" />
        <path
          strokeDasharray="4 6"
          d="M0 151H93Q115 151 130 166L192 228Q207 243 228 243H262M0 383H72Q93 383 108 368L157 319Q172 304 194 304H225"
        />
        {[
          [354, 360],
          [262, 243],
          [225, 304],
          [278, 122],
        ].map(([x, y]) => (
          <circle
            key={x}
            cx={x}
            cy={y}
            r="4.5"
            fill="var(--canvas)"
            strokeWidth="2"
          />
        ))}
      </svg>
      {symbols.map((s) => (
        <div key={s} className={"key " + s}>
          <div>
            <Glyph path={artwork[s]} />
          </div>
        </div>
      ))}
    </div>
  );
}
const installs = [
  {
    title: "VS Code",
    icon: CodeXml,
    body: "Install IconWire from Extensions, then open it in the Activity Bar.",
    path: "vscode",
  },
  {
    title: "Android Studio",
    icon: Smartphone,
    body: "Find IconWire in Settings → Plugins → Marketplace, then open Material Symbols.",
    path: "android-studio",
  },
  {
    title: "Command line",
    icon: Terminal,
    body: "Download the binary for your platform, rename it to iconwire and add it to your PATH.",
    path: "cli",
  },
];
export default function App() {
  return (
    <>
      <header>
        <Brand />
        <nav>
          {[
            ["#playground", "Playground"],
            ["#install", "Installation"],
            [docs, "Docs"],
          ].map(([url, text]) => (
            <a key={text} href={url}>
              {text}
            </a>
          ))}
        </nav>
        <div className="header-actions">
          <ThemeToggle />
          <a
            className={buttonVariants({ variant: "outline" }) + " github"}
            href={repo}
            aria-label="GitHub"
          >
            <GitHubIcon />
            <span>GitHub</span>
          </a>
        </div>
      </header>
      <main>
        <div className="backdrop">
          <section className="hero">
            <Wires />
            <Wires right />
            <h1>
              Material Symbols,
              <br />
              <span>as source code.</span>
            </h1>
            <p>
              Generate just the icons you use for Flutter, Jetpack Compose, and
              Compose Multiplatform.
            </p>
            <div className="actions">
              <a
                href="#install"
                className={buttonVariants({ size: "lg" }) + " primary"}
              >
                <Download />
                Install IconWire
              </a>
              <a
                href={docs}
                className={buttonVariants({ size: "lg", variant: "outline" })}
              >
                <BookOpen />
                Read docs
              </a>
            </div>
          </section>
          <Playground />
        </div>
        <section id="install">
          <h2>Install IconWire</h2>
          <p>Download the latest release for your editor or terminal.</p>
          <a
            className={buttonVariants({ size: "lg" }) + " primary"}
            href={downloads}
          >
            View downloads <ArrowRight />
          </a>
          <div className="install-grid">
            {installs.map(({ title, icon: Icon, body, path }) => (
              <article key={title}>
                <Icon />
                <h3>{title}</h3>
                <p>{body}</p>
                <a href={docs + "/" + path}>
                  Setup guide <ArrowRight size={15} />
                </a>
              </article>
            ))}
          </div>
          <p className="note">Both editor extensions include the CLI.</p>
        </section>
        <section className="migration">
          <div>
            <h2>Already using Material Icons?</h2>
            <p>
              Preview replacements and dependency changes before you edit a
              file. Apply the migration from a clean Git worktree.
            </p>
            <a href={docs + "/migration"}>
              Migration guide <ArrowRight size={15} />
            </a>
          </div>
          <div className="command">
            <code>iconwire migrate --dry-run</code>
            <CopyButton value="iconwire migrate --dry-run" />
          </div>
        </section>
      </main>
      <footer>
        <Brand />
        <a href={repo + "/blob/main/LICENSE"}>MIT license</a>
        <a href="/material-symbols-license.txt">Material Symbols license</a>
        <CopyButton label="Copy as Markdown" value={markdown} />
      </footer>
    </>
  );
}
