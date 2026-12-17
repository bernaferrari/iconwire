import { ArrowRight, ArrowUpRight, Terminal, Download } from "lucide-react";
import type { ReactNode } from "react";

const editors = {
  vscode: {
    title: "VS Code",
    platforms: "Flutter and Compose",
    width: 720,
    height: 1576,
    url: "https://marketplace.visualstudio.com/items?itemName=bernaferrari.iconwire",
    description: {
      light:
        "Rounded Arrow Forward selected in VS Code’s search results for arrow.",
      dark: "Rounded Arrow Forward selected in VS Code’s search results for arrow.",
    },
    caption: "Arrow Forward in the Rounded style.",
  },
  "android-studio": {
    title: "Android Studio",
    platforms: "Jetpack Compose and Multiplatform",
    width: 912,
    height: 1768,
    url: "https://plugins.jetbrains.com/plugin/37413-iconwire",
    description: {
      light:
        "Map Pin Heart selected in Android Studio’s search results for heart.",
      dark: "Favorite selected with Fill enabled in Android Studio’s Material Symbols panel.",
    },
    caption:
      "The bottom panel shows the selected icon and its Kotlin reference.",
  },
};
type Editor = keyof typeof editors;
function Screenshot({ editor }: { editor: Editor }) {
  const { width, height, description } = editors[editor];
  return (
    <div className={"iw-shot " + editor}>
      <div className="iw-screen">
        {(["light", "dark"] as const).map((theme) => (
          <img
            key={theme}
            className={"iw-" + theme}
            src={"/screenshots/" + editor + "-" + theme + ".png"}
            loading="lazy"
            alt={description[theme]}
            width={width}
            height={height}
          />
        ))}
      </div>
    </div>
  );
}

export function EditorPreview({
  editor,
  children,
}: {
  editor: Editor;
  children: ReactNode;
}) {
  return (
    <div className="iw-walkthrough">
      <div>{children}</div>
      <figure className="not-prose iw-preview">
        <Screenshot editor={editor} />
        <figcaption>{editors[editor].caption}</figcaption>
      </figure>
    </div>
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
