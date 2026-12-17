import { ArrowRight, ArrowUpRight, Terminal, Download } from "lucide-react";
const android = "/screenshots/android-studio-browse.png";
const vscode = "/screenshots/symbol-browser.png";

const editors = {
  vscode: {
    title: "VS Code",
    platforms: "Flutter and Compose",
    image: vscode,
    url: "https://marketplace.visualstudio.com/items?itemName=bernaferrari.iconwire",
    description:
      "Search results for arrow with the rounded Arrow Forward symbol selected in VS Code.",
    caption:
      "Arrow Forward in the Rounded style. Add & insert creates the missing symbol and inserts its reference.",
  },
  "android-studio": {
    title: "Android Studio",
    platforms: "Jetpack Compose and Multiplatform",
    image: android,
    url: "https://plugins.jetbrains.com/plugin/37413-iconwire",
    description:
      "Android Studio’s Material Symbols panel with Favorite selected and Fill enabled.",
    caption:
      "Favorite with Fill enabled. The star saves the symbol and the copy button copies the Kotlin reference.",
  },
};
type Editor = keyof typeof editors;
function Screenshot({ editor }: { editor: Editor }) {
  const { image, description } = editors[editor];
  return (
    <div className={"iw-shot " + editor}>
      <div className="iw-screen">
        <img
          src={image}
          loading="lazy"
          alt={description}
          width={editor === "vscode" ? 1584 : 912}
          height={editor === "vscode" ? 1680 : 1768}
        />
      </div>
    </div>
  );
}

export function EditorPreview({ editor }: { editor: Editor }) {
  return (
    <figure className="not-prose iw-preview">
      <Screenshot editor={editor} />
      <figcaption>{editors[editor].caption}</figcaption>
    </figure>
  );
}

export function InstallOptions() {
  return (
    <div className="not-prose iw-options">
      {(Object.keys(editors) as Editor[]).map((editor) => {
        const { title, platforms, url } = editors[editor];
        return (
          <div className="iw-editor" key={editor}>
            <Screenshot editor={editor} />
            <div className="iw-details">
              <strong>{title}</strong>
              <p>{platforms}</p>
              <div className="iw-links">
                <a
                  className="iw-install"
                  href={url}
                  aria-label={"Install IconWire for " + title}
                >
                  Install <ArrowUpRight size={16} />
                </a>
                <a href={"/docs/" + editor} aria-label={title + " setup guide"}>
                  Setup guide <ArrowRight size={15} />
                </a>
              </div>
            </div>
          </div>
        );
      })}
      <a href="/docs/cli#download-the-cli" className="iw-cli">
        <Terminal size={22} />
        <span>
          <strong>Command line</strong>
          <small>macOS, Linux and Windows</small>
        </span>
        <span>
          <Download size={16} /> CLI downloads
        </span>
      </a>
    </div>
  );
}
