import * as crypto from "crypto";
import * as path from "path";
import * as vscode from "vscode";
import { IconWireCli } from "./cli";
import { insertCode, popularIcons } from "./config";
import { BrowserState, ProjectConfig, SymbolEntry } from "./types";
import { matchRanges, rankIcons } from "./iconSearch";
import { addFlutterSymbols, describeFlutterSymbol, flutterRoot, insertFlutterSymbol } from "./flutter";
import { isGitSafetyFailure } from "./safety";

interface WebviewMessage {
  type: string;
  [key: string]: unknown;
}

export class SymbolBrowserProvider implements vscode.WebviewViewProvider {
  public static readonly viewType = "iconwire.symbolBrowser";

  private view?: vscode.WebviewView;
  private index: SymbolEntry[] = [];
  private config: ProjectConfig = {};
  private state: BrowserState = this.initialBrowserState();
  private filtersChanged = false;
  private catalogRevision = 0;
  private previewRevision = 0;
  private lastSelection?: SymbolEntry;
  private visibleIcons: SymbolEntry[] = [];

  constructor(
    private readonly extensionUri: vscode.Uri,
    private readonly getCli: () => IconWireCli | undefined,
    private readonly catalogCli = getCli,
    private readonly storage?: vscode.Memento,
  ) {}

  resolveWebviewView(
    webviewView: vscode.WebviewView,
    _context: vscode.WebviewViewResolveContext,
    _token: vscode.CancellationToken,
  ): void {
    this.view = webviewView;
    const cli = this.catalogCli();
    const fontDir = cli?.fontCacheDir() ?? "";

    webviewView.webview.options = {
      enableScripts: true,
      localResourceRoots: [
        this.extensionUri,
        vscode.Uri.file(fontDir),
      ],
    };

    webviewView.webview.onDidReceiveMessage((message: WebviewMessage) => {
      void this.handleMessage(message);
    });
    webviewView.webview.html = this.renderHtml(webviewView.webview, fontDir);
    const configListener = vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration("iconwire.showNames")) this.post({ type: "names", value: this.showNames() });
    });
    webviewView.onDidDispose(() => {
      configListener.dispose();
      if (this.view === webviewView) {
        this.view = undefined;
        this.catalogRevision++;
        this.previewRevision++;
      }
    });
  }

  updateEditorPreview(): void {
    if (this.lastSelection) this.postPreview(this.lastSelection);
  }

  async refresh(): Promise<void> {
    await this.bootstrap(true);
  }

  async insertFromContext(): Promise<void> {
    if (!this.lastSelection) {
      await vscode.commands.executeCommand("workbench.view.extension.iconwire");
      vscode.window.showInformationMessage(
        "Select a symbol in the Material Symbols panel, then try again.",
      );
      return;
    }
    await this.insertAtCursor();
  }

  private initialBrowserState(): BrowserState {
    const settings = vscode.workspace.getConfiguration("iconwire");
    const style = settings.get<string>("defaultStyle", "outlined");
    const size = settings.get<number>("defaultSize", 24);
    const filled = settings.get<boolean>("preferFilled", false);
    return {
      query: "",
      style: (["outlined", "rounded", "sharp"].includes(style)
        ? style
        : "outlined") as BrowserState["style"],
      filled,
      size,
    };
  }

  private applyEditorDefaults(config: ProjectConfig): void {
    const settings = vscode.workspace.getConfiguration("iconwire");
    const style =
      settings.get<string>("defaultStyle") ??
      (config.default_style as BrowserState["style"] | undefined) ??
      this.state.style;
    const size = settings.get<number>("defaultSize") ?? config.default_size ?? this.state.size;
    const filled = settings.get<boolean>("preferFilled") ?? this.state.filled;

    this.state.style = (["outlined", "rounded", "sharp"].includes(style)
      ? style
      : "outlined") as BrowserState["style"];
    this.state.size = size;
    this.state.filled = filled;
  }

  private async bootstrap(refresh = false): Promise<void> {
    const revision = ++this.catalogRevision;
    const cli = this.catalogCli();
    if (!cli) {
      this.post({ type: "status", kind: "error", message: "Open a workspace folder to browse symbols." });
      return;
    }

    this.post({ type: "status", kind: "loading", message: "Loading Material Symbols…" });

    const [index, config] = await Promise.all([
      cli.indexExport(refresh),
      cli.exportConfig(),
    ]);
    if (revision !== this.catalogRevision) return;

    if (config) {
      this.config = config;
      if (!refresh && !this.filtersChanged) { this.applyEditorDefaults(config); }
    }

    this.post({ type: "defaults", ...this.state, showNames: this.showNames() });
    if (index?.icons?.length) {
      this.index = index.icons;
      this.updateResults();
      if (this.lastSelection) { this.postPreview(this.lastSelection); }
      this.postResultCount();
    } else {
      this.post({
        type: "status",
        kind: "error",
        message: "Catalog unavailable. Run iconwire doctor and refresh after caching the fonts online.",
      });
    }
  }

  private async handleMessage(message: WebviewMessage): Promise<void> {
    switch (message.type) {
      case "favorite": {
        const name = this.lastSelection?.name;
        if (!name || !this.storage) return;
        const favorites = new Set(this.storage.get<string[]>("favorites", []));
        if (favorites.has(name)) favorites.delete(name);
        else favorites.add(name);
        await this.storage.update("favorites", [...favorites]);
        this.updateResults();
        if (this.lastSelection) this.postPreview(this.lastSelection);
        break;
      }
      case "ready":
        await this.bootstrap();
        break;
      case "search":
        this.state.query = String(message.query ?? "");
        if (this.index.length) {
          this.updateResults();
          this.postResultCount();
        }
        break;
      case "filter":
        if (message.style !== "outlined" && message.style !== "rounded" && message.style !== "sharp") { return; }
        this.filtersChanged = true;
        this.state.style = message.style;
        this.state.filled = Boolean(message.filled);
        const size = Number(message.size);
        this.state.size = Number.isFinite(size) ? Math.max(20, Math.min(48, size)) : 24;
        if (this.lastSelection) this.postPreview(this.lastSelection);
        break;
      case "select":
        this.lastSelection = this.visibleIcons.find((e) => e.name === message.name);
        if (this.lastSelection) {
          this.postPreview(this.lastSelection);
        }
        break;
      case "deselect":
        this.lastSelection = undefined;
        this.post({ type: "clearPreview" });
        break;
      case "copy":
        if (typeof message.code === "string" && message.code) {
          await vscode.env.clipboard.writeText(message.code);
          this.post({ type: "status", kind: "toast", message: "Copied to clipboard" });
        }
        break;
      case "insert":
        await this.insertAtCursor();
        break;
      case "addMultiple": {
        const root = flutterRoot(vscode.window.activeTextEditor?.document);
        if (!root) return;
        const variant = { ...this.state };
        const items = this.index.map(({ name }) => ({ label: name.replaceAll("_", " "), name, picked: name === this.lastSelection?.name }));
        const selected = await vscode.window.showQuickPick(items, { canPickMany: true, title: "Add Flutter symbols", placeHolder: "Select symbols to preview together" });
        if (selected?.length) await addFlutterSymbols(root, selected.map((item) => item.name), variant);
        break;
      }
      case "showNames":
        await vscode.workspace
          .getConfiguration("iconwire")
          .update("showNames", Boolean(message.value), vscode.ConfigurationTarget.Global);
        break;
      case "retryPreview":
        this.updateEditorPreview();
        break;
      case "refresh":
        await this.bootstrap(true);
        break;
    }
  }

  private updateResults(): void {
    this.visibleIcons = this.filteredIcons();
    const selectedName = this.lastSelection?.name;
    this.lastSelection = this.visibleIcons.find((icon) => icon.name === selectedName);
    if (!this.lastSelection) {
      this.post({ type: "clearPreview" });
    }
    this.postIcons(this.visibleIcons);
  }

  private postResultCount(): void {
    const count = this.visibleIcons.length;
    const message = this.state.query.trim()
      ? `${count.toLocaleString()} ${count === 1 ? "result" : "results"}`
      : `${this.index.length.toLocaleString()} symbols loaded`;
    this.post({ type: "status", kind: "count", query: this.state.query, message });
  }

  private savedNames() {
    return [...new Set([...(this.storage?.get<string[]>("favorites", []) ?? []),
      ...(this.storage?.get<string[]>("recent", []) ?? [])])];
  }

  private remember(name: string) {
    const recent = this.storage?.get<string[]>("recent", []) ?? [];
    void this.storage?.update("recent", [name, ...recent.filter(item => item !== name)].slice(0, 12));
  }

  private filteredIcons(): SymbolEntry[] {
    const query = this.state.query.trim().toLowerCase();
    if (!query) {
      const saved = this.savedNames();
      const byName = new Map(this.index.map(icon => [icon.name, icon]));
      const ordered = [...new Set([...saved, ...popularIcons()])];
      const pinned = new Set(ordered);
      return [
        ...ordered.flatMap(name => byName.get(name) ?? []),
        ...this.index.filter(icon => !pinned.has(icon.name)),
      ];
    }
    return rankIcons(this.index, query);
  }

  private postPreview(entry: SymbolEntry): void {
    const revision = ++this.previewRevision;
    const active = vscode.window.activeTextEditor?.document;
    const root = active?.languageId === "dart" ? flutterRoot(active) : undefined;
    const target = active?.languageId === "kotlin" ? "kotlin" : root ? "flutter" : undefined;
    const code = target
      ? ""
      : insertCode(entry.name, this.state.style, this.state.filled, this.state.size, this.config);
    const preview = {
      type: "preview",
      favorite: this.storage?.get<string[]>("favorites", []).includes(entry.name),
      checking: !!target,
      name: entry.name,
      codepoint: entry.codepoint,
      code,
      glyph: codepointToChar(entry.codepoint),
      style: this.state.style,
      filled: this.state.filled,
      size: this.state.size,
      target,
    };
    this.post(preview);
    if (target === "kotlin") {
      const cli = this.getCli();
      const current = () => revision === this.previewRevision && this.lastSelection?.name === entry.name;
      if (!cli) {
        this.post({ ...preview, checking: false, target: undefined, hint: "Open a Kotlin file in a workspace folder." });
      } else {
        void this.kotlinSymbol(cli, entry, { ...this.state }).then((symbol) => {
          if (current()) this.post({ ...preview, checking: false, code: symbol.code, needsImport: !symbol.exists, destination: symbol.destination, backend: symbol.backend });
        }, (error: unknown) => {
          if (current()) this.post({ ...preview, checking: false, target: undefined, retry: true,
            hint: error instanceof Error ? error.message : "Could not read the active project." });
        });
      }
    }
    if (target === "flutter" && root) {
      void describeFlutterSymbol(root, entry.name, this.state).then((description) => {
        if (revision === this.previewRevision && this.lastSelection?.name === entry.name) {
          this.post({ ...preview, ...description, checking: false });
        }
      }, () => {
        if (revision === this.previewRevision && this.lastSelection?.name === entry.name) {
          this.post({ ...preview, checking: false, retry: true, hint: "Could not read the Flutter project. Run iconwire doctor.", target: undefined });
        }
      });
    }
  }

  private showNames(): boolean {
    return vscode.workspace.getConfiguration("iconwire").get<boolean>("showNames", true);
  }

  private postIcons(icons: SymbolEntry[]): void {
    const query = this.state.query.trim();
    const popular = this.state.query.trim() ? new Set<string>() : new Set(popularIcons());
    const saved = new Set(query ? [] : this.savedNames());
    const savedCount = icons.filter(icon => saved.has(icon.name)).length;
    let popularCount = savedCount;
    while (popularCount < icons.length && popular.has(icons[popularCount].name)) popularCount++;
    this.post({
      type: "icons",
      query: this.state.query,
      popularCount,
      savedCount,
      total: this.index.length,
      icons: icons.map((icon) => ({
        name: icon.name,
        codepoint: icon.codepoint,
        glyph: codepointToChar(icon.codepoint),
        displayName: icon.name.replace(/_/g, " ").replace(/^./, first => first.toUpperCase()),
        ...(query ? { matches: matchRanges(icon.name, query) } : {}),
      })),
    });
  }

  private post(payload: Record<string, unknown>): void {
    this.view?.webview.postMessage(payload);
  }

  private async kotlinSymbol(cli: IconWireCli, entry: SymbolEntry, variant: BrowserState) {
    return cli.resolveSymbol(entry.name, variant.style, variant.filled, variant.size);
  }

  private async insertAtCursor(): Promise<void> {
    const entry = this.lastSelection;
    const cli = this.getCli();
    const editor = vscode.window.activeTextEditor;
    if (entry && editor?.document.languageId === "dart") {
      const root = flutterRoot(editor.document);
      if (!root) {
        vscode.window.showWarningMessage("Open a Dart file in a Flutter package to insert a symbol.");
        return;
      }
      const code = await insertFlutterSymbol(editor, root, entry.name, { ...this.state });
      if (code) {
        this.remember(entry.name);
        this.post({ type: "status", kind: "toast", message: `Inserted ${code}` });
        this.updateEditorPreview();
      }
      return;
    }
    if (!entry || !cli || !editor || editor.document.languageId !== "kotlin") {
      vscode.window.showWarningMessage(
        "Select a symbol and open a Kotlin or Flutter Dart file to insert.",
      );
      return;
    }

    const { style, filled, size } = this.state;
    const version = editor.document.version;
    const selection = editor.selection;
    try {
      let symbol = await this.kotlinSymbol(cli, entry, { ...this.state });
      if (!symbol.exists) {
        const imported = await vscode.window.withProgress(
          {
            location: vscode.ProgressLocation.Notification,
            title: `Adding ${entry.name.replaceAll("_", " ")} to your project…`,
          },
          async () => {
            const result = await cli.importIcon(
              entry.name,
              style,
              filled,
              size,
            );
            if (!result.success) {
              const detail = result.stderr || result.stdout;
              if (isGitSafetyFailure(detail)) {
                const action = await vscode.window.showWarningMessage(
                  "Adding this icon updates Kotlin project files. Commit or stash your changes in Source Control and try again.",
                  "Open Source Control",
                );
                if (action === "Open Source Control") await vscode.commands.executeCommand("workbench.view.scm");
              } else {
                vscode.window.showErrorMessage(`Could not add the icon to your project. ${detail}`);
              }
            }
            return result.success;
          },
        );
        if (!imported) {
          return;
        }
        symbol = await this.kotlinSymbol(cli, entry, { style, filled, size, query: "" });
      }
      if (!symbol.exists) throw new Error("The generated symbol could not be located in this project.");
      if (vscode.window.activeTextEditor !== editor || editor.document.version !== version ||
          !editor.selection.isEqual(selection)) throw new Error("The editor or selection changed. Choose the insertion point again.");
      const text = editor.document.getText();
      const pkg = /^package[^\S\r\n]+[^\r\n]+\r?\n/m.exec(text);
      const offset = pkg ? pkg.index + pkg[0].length : 0;
      const samePackage = !!symbol.importLine && pkg?.[0].trim() === `package ${symbol.importLine.slice(7, symbol.importLine.lastIndexOf("."))}`;
      const importText = symbol.importLine && !samePackage && !text.split(/\r?\n/).includes(symbol.importLine) ? symbol.importLine + "\n" : "";
      const success = await editor.edit((builder) => {
        if (importText && editor.document.offsetAt(selection.start) === offset) {
          builder.replace(selection, importText + symbol.code);
        } else {
          if (importText) builder.insert(editor.document.positionAt(offset), importText);
          builder.replace(selection, symbol.code);
        }
      });
      if (!success) throw new Error("Unable to insert the icon into the editor.");
      this.remember(entry.name);
      this.post({ type: "status", kind: "toast", message: `Inserted ${symbol.code}` });
      this.updateEditorPreview();
    } catch (error) {
      void vscode.window.showErrorMessage(error instanceof Error ? error.message : String(error));
    }
  }

  private renderHtml(webview: vscode.Webview, fontDir: string): string {
    const scriptUri = webview.asWebviewUri(
      vscode.Uri.joinPath(this.extensionUri, "media", "symbolBrowser.js"),
    );
    const styleUri = webview.asWebviewUri(
      vscode.Uri.joinPath(this.extensionUri, "media", "symbolBrowser.css"),
    );

    const fontUris = {
      outlined: this.fontUri(webview, fontDir, "MaterialSymbolsOutlined[FILL,GRAD,opsz,wght].ttf"),
      rounded: this.fontUri(webview, fontDir, "MaterialSymbolsRounded[FILL,GRAD,opsz,wght].ttf"),
      sharp: this.fontUri(webview, fontDir, "MaterialSymbolsSharp[FILL,GRAD,opsz,wght].ttf"),
    };

    const nonce = crypto.randomBytes(16).toString("base64");

    return `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}'; font-src ${webview.cspSource};">
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <link rel="stylesheet" href="${styleUri}">
  <title>Material Symbols</title>
</head>
<body>
  <div id="progress" class="progress" hidden></div>
  <header class="toolbar">
    <div class="search">
      <svg class="search-icon" viewBox="0 0 16 16" aria-hidden="true"><circle cx="6.75" cy="6.75" r="4.25"/><path d="m10 10 4 4"/></svg>
      <input id="search" aria-label="Search symbols" type="search" placeholder="Search symbols…" spellcheck="false" autocomplete="off" />
      <button id="clear" class="icon-button" type="button" aria-label="Clear search" title="Clear search" hidden>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m8 8.7 3.65 3.65.7-.7L8.7 8l3.65-3.65-.7-.7L8 7.3 4.35 3.65l-.7.7L7.3 8l-3.65 3.65.7.7L8 8.7Z"/></svg>
      </button>
    </div>
    <div class="controls">
      <label class="chip select-chip style-chip">
        <span id="styleValue" aria-hidden="true">Outlined</span>
        <select id="style" aria-label="Symbol style">
          <option value="outlined">Outlined</option>
          <option value="rounded">Rounded</option>
          <option value="sharp">Sharp</option>
        </select>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 6 4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>
      </label>
      <button id="filled" aria-label="Fill" class="chip" type="button" aria-pressed="false" title="Use the filled variant">
        <svg class="fill-off" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11ZM1.5 8a6.5 6.5 0 1 1 13 0 6.5 6.5 0 0 1-13 0Z"/></svg>
        <svg class="fill-on" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6.5"/></svg>
        <span>Fill</span>
      </button>
      <label class="chip select-chip" title="Optical size: tunes stroke weight and detail for the size it will be shown at">
        <span id="sizeValue" class="chip-value" aria-hidden="true">24 dp</span>
        <select id="size" aria-label="Optical size">
          <option value="20">20dp</option>
          <option value="24">24dp</option>
          <option value="28">28dp</option>
          <option value="32">32dp</option>
          <option value="36">36dp</option>
          <option value="40">40dp</option>
          <option value="44">44dp</option>
          <option value="48">48dp</option>
        </select>
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 10.7 3.65 6.35l.7-.7L8 9.29l3.65-3.64.7.7L8 10.71Z"/></svg>
      </label>
      <button type="button" id="view" class="icon-button" aria-label="Show icon names" aria-pressed="true" title="Hide icon names">
        <svg viewBox="0 0 18 18" aria-hidden="true" fill="none">
          <g stroke="currentColor" fill="none" stroke-width="1.4" stroke-linecap="round">
            <rect x="2" y="2" width="5" height="5" rx="1"/><rect x="11" y="2" width="5" height="5" rx="1"/>
            <rect x="2" y="11" width="5" height="5" rx="1"/><rect x="11" y="11" width="5" height="5" rx="1"/>
          </g>
        </svg>
      </button>
    </div>
  </header>
  <div class="results-pane">
  <main id="results" class="results">
    <div id="summary" class="summary" role="status" aria-live="polite"></div>
    <div id="grid" class="grid" aria-label="Symbols"></div>
    <div id="empty" class="empty" hidden>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M10.02 10.73a5 5 0 1 1 .7-.7l3.63 3.62-.7.7-3.63-3.62ZM6.5 10.5a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z"/></svg>
      <p id="emptyTitle" class="empty-title"></p>
      <p id="emptyBody" class="empty-body"></p>
      <div id="suggestions" class="suggestions" hidden></div>
      <button id="emptyAction" class="button secondary" type="button" hidden>Refresh symbol index</button>
    </div>
  </main>
  </div>
  <footer id="detail" class="detail" hidden>
    <div class="detail-head">
      <div id="glyph" class="detail-glyph g" aria-hidden="true"></div>
      <div class="detail-text">
        <h2 id="name"></h2>
        <div class="snippet">
          <code id="code"></code>
          <button id="copy" class="icon-button" type="button" aria-label="Copy code" title="Copy code">
            <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 4V2.5A1.5 1.5 0 0 1 5.5 1h7A1.5 1.5 0 0 1 14 2.5v7a1.5 1.5 0 0 1-1.5 1.5H11v1.5A1.5 1.5 0 0 1 9.5 14h-7A1.5 1.5 0 0 1 1 12.5v-7A1.5 1.5 0 0 1 2.5 4H4Zm1 0h4.5A1.5 1.5 0 0 1 11 5.5V10h1.5a.5.5 0 0 0 .5-.5v-7a.5.5 0 0 0-.5-.5h-7a.5.5 0 0 0-.5.5V4ZM2.5 5a.5.5 0 0 0-.5.5v7a.5.5 0 0 0 .5.5h7a.5.5 0 0 0 .5-.5v-7a.5.5 0 0 0-.5-.5h-7Z"/></svg>
          </button>
        </div>
      </div>
      <button id="favorite" class="icon-button" type="button" aria-pressed="false" aria-label="Favorite" title="Add to favorites">
        <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M10 2.1 12.44 7l5.43.8-3.93 3.84.93 5.42L10 14.5l-4.87 2.56.93-5.42L2.13 7.8 7.56 7Z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>
      </button>
      <button id="deselect" class="icon-button" type="button" aria-label="Close details" title="Close (Esc)">
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="m8 8.7 3.65 3.65.7-.7L8.7 8l3.65-3.65-.7-.7L8 7.3 4.35 3.65l-.7.7L7.3 8l-3.65 3.65.7.7L8 8.7Z"/></svg>
      </button>
    </div>
    <div class="actions" hidden>
      <button id="insert" class="button primary" type="button" disabled>Insert icon</button>
      <button id="addMultiple" class="button secondary" type="button" hidden disabled>Add multiple…</button>
    </div>
    <button id="retryPreview" class="button secondary" type="button" hidden>Retry preview</button>
    <p id="actionHint" class="hint" role="status" hidden>Open a Kotlin or Flutter Dart file to insert this icon.</p>
  </footer>
  <div id="toast" class="toast" role="status" aria-live="polite" hidden></div>
  <script nonce="${nonce}">
    window.ICONWIRE_FONTS = ${JSON.stringify(fontUris)};
  </script>
  <script nonce="${nonce}" src="${scriptUri}"></script>
</body>
</html>`;
  }

  private fontUri(
    webview: vscode.Webview,
    fontDir: string,
    fileName: string,
  ): string | null {
    const fullPath = path.join(fontDir, fileName);
    if (!fontDir) { return null; }
    return webview.asWebviewUri(vscode.Uri.file(fullPath)).toString();
  }
}

function codepointToChar(codepoint: string): string {
  const value = parseInt(codepoint.replace(/^0x/i, ""), 16);
  if (Number.isNaN(value)) {
    return "?";
  }
  return String.fromCodePoint(value);
}
