import * as fs from "fs";
import * as path from "path";
import * as vscode from "vscode";
import { IconWireCli } from "./cli";
import { insertCode, popularIcons } from "./config";
import { BrowserState, ProjectConfig, SymbolEntry } from "./types";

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
  private lastSelection?: SymbolEntry;

  constructor(
    private readonly extensionUri: vscode.Uri,
    private readonly getCli: () => IconWireCli | undefined,
  ) {}

  resolveWebviewView(
    webviewView: vscode.WebviewView,
    _context: vscode.WebviewViewResolveContext,
    _token: vscode.CancellationToken,
  ): void {
    this.view = webviewView;
    const cli = this.getCli();
    const fontDir = cli?.fontCacheDir() ?? "";

    webviewView.webview.options = {
      enableScripts: true,
      localResourceRoots: [
        this.extensionUri,
        vscode.Uri.file(fontDir),
      ],
    };

    webviewView.webview.html = this.renderHtml(webviewView.webview, fontDir);
    webviewView.webview.onDidReceiveMessage((message: WebviewMessage) => {
      void this.handleMessage(message);
    });

    void this.bootstrap();
  }

  async refresh(): Promise<void> {
    await this.bootstrap(true);
  }

  async insertFromContext(importFirst: boolean): Promise<void> {
    if (!this.lastSelection) {
      await vscode.commands.executeCommand("workbench.view.extension.iconwire");
      vscode.window.showInformationMessage(
        "Select a symbol in the Material Symbols panel, then try again.",
      );
      return;
    }
    await this.insertAtCursor(importFirst);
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
    const cli = this.getCli();
    if (!cli) {
      this.post({ type: "status", message: "Open a workspace folder first." });
      return;
    }

    this.post({ type: "status", message: "Loading Material Symbols…" });

    const [index, config] = await Promise.all([
      cli.indexExport(refresh),
      cli.exportConfig(),
    ]);

    if (config) {
      this.config = config;
      this.applyEditorDefaults(config);
    }

    if (index?.icons?.length) {
      this.index = index.icons;
      this.postIcons(this.filteredIcons());
      this.post({
        type: "status",
        message: `${index.icons.length.toLocaleString()} symbols loaded`,
      });
    } else {
      this.post({
        type: "status",
        message: "No symbol index found. Run “Refresh Symbol Index”.",
      });
    }
  }

  private async handleMessage(message: WebviewMessage): Promise<void> {
    switch (message.type) {
      case "search":
        this.state.query = String(message.query ?? "");
        this.postIcons(this.filteredIcons());
        break;
      case "filter":
        this.state.style = (message.style as BrowserState["style"]) ?? "outlined";
        this.state.filled = Boolean(message.filled);
        this.state.size = Number(message.size ?? 24);
        this.postIcons(this.filteredIcons());
        break;
      case "select":
        this.lastSelection = this.index.find((e) => e.name === message.name);
        if (this.lastSelection) {
          this.postPreview(this.lastSelection);
        }
        break;
      case "insert":
        await this.insertAtCursor(false);
        break;
      case "importInsert":
        await this.insertAtCursor(true);
        break;
      case "refresh":
        await this.bootstrap(true);
        break;
    }
  }

  private filteredIcons(): SymbolEntry[] {
    const query = this.state.query.trim().toLowerCase();
    if (!query) {
      const popular = new Set(popularIcons());
      const curated = this.index.filter((icon) => popular.has(icon.name));
      return (curated.length > 0 ? curated : this.index.slice(0, 48)).slice(0, 200);
    }
    return this.index
      .filter((icon) => icon.name.includes(query))
      .slice(0, 200);
  }

  private postPreview(entry: SymbolEntry): void {
    const code = insertCode(
      entry.name,
      this.state.style,
      this.state.filled,
      this.state.size,
      this.config,
    );
    this.post({
      type: "preview",
      name: entry.name,
      codepoint: entry.codepoint,
      code,
      glyph: codepointToChar(entry.codepoint),
      style: this.state.style,
      filled: this.state.filled,
      size: this.state.size,
    });
  }

  private postIcons(icons: SymbolEntry[]): void {
    this.post({
      type: "icons",
      icons: icons.map((icon) => ({
        name: icon.name,
        codepoint: icon.codepoint,
        glyph: codepointToChar(icon.codepoint),
        displayName: icon.name.replace(/_/g, " "),
      })),
    });
  }

  private post(payload: Record<string, unknown>): void {
    this.view?.webview.postMessage(payload);
  }

  private async insertAtCursor(withImport: boolean): Promise<void> {
    const entry = this.lastSelection;
    const cli = this.getCli();
    const editor = vscode.window.activeTextEditor;
    if (!entry || !cli || !editor || editor.document.languageId !== "kotlin") {
      vscode.window.showWarningMessage(
        "Select a symbol and open a Kotlin file to insert.",
      );
      return;
    }

    if (withImport) {
      await vscode.window.withProgress(
        {
          location: vscode.ProgressLocation.Notification,
          title: `Importing ${entry.name}…`,
        },
        async () => {
          const result = await cli.importIcon(
            entry.name,
            this.state.style,
            this.state.filled,
            this.state.size,
          );
          if (!result.success) {
            vscode.window.showErrorMessage(
              `Import failed: ${result.stderr || result.stdout}`,
            );
          }
        },
      );
    }

    const code = insertCode(
      entry.name,
      this.state.style,
      this.state.filled,
      this.state.size,
      this.config,
    );

    const success = await editor.edit((builder) => {
      builder.insert(editor.selection.active, code);
    });

    if (success && code.startsWith("AppIcons.")) {
      await this.ensureAppIconsImport(editor);
    }

    this.post({ type: "status", message: `Inserted ${code}` });
  }

  private async ensureAppIconsImport(
    editor: vscode.TextEditor,
  ): Promise<void> {
    const text = editor.document.getText();
    const importLine = await this.resolveAppIconsImportLine();
    if (!importLine || text.includes(importLine)) {
      return;
    }

    const pkgMatch = text.match(/^package\s+.+$/m);
    const insertPos = pkgMatch
      ? editor.document.positionAt(text.indexOf("\n", pkgMatch.index ?? 0) + 1)
      : new vscode.Position(0, 0);

    await editor.edit((builder) => {
      builder.insert(insertPos, `${importLine}\n`);
    });
  }

  private async resolveAppIconsImportLine(): Promise<string | null> {
    const cli = this.getCli();
    if (!cli) {
      return null;
    }
    const config = (await cli.exportConfig()) ?? this.config;
    if (!config.app_icons_path) {
      return null;
    }

    const workspace = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
    if (!workspace) {
      return null;
    }

    const module = (config.module ?? ":app").replace(/^:/, "");
    const appIconsPath = path.join(
      workspace,
      module,
      config.app_icons_path,
    );

    if (fs.existsSync(appIconsPath)) {
      const pkg = fs
        .readFileSync(appIconsPath, "utf8")
        .match(/^package\s+([a-zA-Z0-9_.]+)/m)?.[1];
      if (pkg) {
        return `import ${pkg}.AppIcons`;
      }
    }

    const pkgFromPath = config.app_icons_path
      .replace(/^src\/main\/kotlin\//, "")
      .replace(/\/[^/]+\.kt$/, "")
      .replace(/\//g, ".");
    return pkgFromPath ? `import ${pkgFromPath}.AppIcons` : null;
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

    const nonce = String(Date.now());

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
  <div class="toolbar">
    <input id="search" type="search" placeholder="Search 4,000+ symbols…" />
    <div class="filters">
      <select id="style">
        <option value="outlined">Outlined</option>
        <option value="rounded">Rounded</option>
        <option value="sharp">Sharp</option>
      </select>
      <label><input id="filled" type="checkbox" /> Filled</label>
      <input id="size" type="number" min="20" max="48" step="4" value="24" />
      <button id="refresh">Refresh</button>
    </div>
    <div id="status" class="status"></div>
  </div>
  <div class="layout">
    <div id="grid" class="grid"></div>
    <aside class="preview">
      <div id="glyph" class="glyph">◌</div>
      <h2 id="name">Select an icon</h2>
      <p id="meta"></p>
      <code id="code"></code>
      <div class="actions">
        <button id="insert">Insert at Cursor</button>
        <button id="importInsert">Import &amp; Insert</button>
      </div>
    </aside>
  </div>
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
    if (!fs.existsSync(fullPath)) {
      return null;
    }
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

