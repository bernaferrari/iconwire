import * as vscode from "vscode";
import * as path from "path";
import { IconWireCodeActionProvider, getOutputChannel, runQuickFixMigrate, runQuickFixPreview } from "./codeActions";
import { CliResult, IconWireCli } from "./cli";
import { IconWireDiagnostics } from "./diagnostics";
import { SymbolBrowserProvider } from "./symbolPanel";
import { isGitSafetyFailure } from "./safety";
import { FlutterDiagnostics, FlutterIconSource, flutterRoot } from "./flutter";

let flutterDiagnostics: FlutterDiagnostics | undefined;
let diagnostics: IconWireDiagnostics | undefined;
let symbolProvider: SymbolBrowserProvider | undefined;
let saveScanTimer: ReturnType<typeof setTimeout> | undefined;
let saveScanDisposable: vscode.Disposable | undefined;

const SCAN_DEBOUNCE_MS = 600;
const flutterDefaults = [
  "[flutter]",
  'file_layout = "compact"',
  'file_case = "snake_case"',
  "",
].join("\n");

const composeDestinations = [
  { label: "Local Kotlin vectors", description: "ImageVector code in your project", backend: "vector" },
  { label: "Android drawable XML", description: "VectorDrawable resources", backend: "xml" },
  { label: "Material Symbols library", description: "Compose Multiplatform via compose-icons", backend: "library" },
] as const;

function activeFlutterRoot(): string | undefined {
  const document = vscode.window.activeTextEditor?.document;
  return document && (path.basename(document.uri.fsPath) === "iconwire.toml" ||
    ["dart", "kotlin"].includes(document.languageId))
    ? flutterRoot(document)
    : flutterRoot();
}

async function openFlutterSettings(): Promise<void> {
  const root = activeFlutterRoot();
  if (!root) {
    void vscode.window.showWarningMessage("Open a Flutter package to configure IconWire.");
    return;
  }
  let uri = vscode.Uri.joinPath(vscode.Uri.file(root), "iconwire.toml");
  try {
    await vscode.workspace.fs.stat(uri);
  } catch (error) {
    if (!(error instanceof vscode.FileSystemError) || error.code !== "FileNotFound") throw error;
    uri = uri.with({ scheme: "untitled" });
  }
  const document = await vscode.workspace.openTextDocument(uri);
  const editor = await vscode.window.showTextDocument(document);
  if (document.isUntitled && document.getText().length === 0) {
    await editor.edit((edit) => edit.insert(new vscode.Position(0, 0), flutterDefaults));
  }
}

async function openIconWireSettings(): Promise<void> {
  const options = [{ label: "Migrate Icons…", command: "iconwire.migrate" }];
  if (activeFlutterRoot()) {
    options.push({ label: "Flutter File and Naming Settings", command: "iconwire.openFlutterSettings" });
  }
  options.push({ label: "Extension Settings", command: "iconwire.openExtensionSettings" });
  const selected = await vscode.window.showQuickPick(options, { title: "IconWire settings" });
  if (selected) await vscode.commands.executeCommand(selected.command);
}

export function workspaceRoot(document = vscode.window.activeTextEditor?.document): string | undefined {
  const folders = vscode.workspace.workspaceFolders;
  const folder = document && vscode.workspace.getWorkspaceFolder(document.uri);
  return folder?.uri.fsPath ?? (folders?.length === 1 && (!document || document.uri.scheme !== "file") ? folders[0].uri.fsPath : undefined);
}

function getCli(): IconWireCli | undefined {
  const root = workspaceRoot();
  if (!root) {
    return undefined;
  }
  return new IconWireCli(root);
}

function bindScanOnSave(context: vscode.ExtensionContext): void {
  saveScanDisposable?.dispose();
  const enabled = vscode.workspace
    .getConfiguration("iconwire")
    .get<boolean>("scanOnSave", true);

  if (!enabled) {
    return;
  }

  saveScanDisposable = vscode.workspace.onDidSaveTextDocument((doc) => {
    if (doc.languageId !== "kotlin" && doc.languageId !== "dart") {
      return;
    }
    if (saveScanTimer) {
      clearTimeout(saveScanTimer);
    }
    saveScanTimer = setTimeout(() => {
      saveScanTimer = undefined;
      const root = flutterRoot(doc);
      if (root) {
        void flutterDiagnostics?.scan(root, false);
      } else if (doc.languageId === "kotlin") {
        void runScan(false, doc);
      }
    }, SCAN_DEBOUNCE_MS);
  });
  context.subscriptions.push(saveScanDisposable);
}

export function activate(context: vscode.ExtensionContext): void {
  diagnostics = new IconWireDiagnostics();
  flutterDiagnostics = new FlutterDiagnostics();
  symbolProvider = new SymbolBrowserProvider(
    context.extensionUri,
    getCli,
    () => {
      const folder = vscode.workspace.workspaceFolders?.[0];
      return getCli() ?? (folder && new IconWireCli(folder.uri.fsPath));
    },
    context.globalState,
  );

  context.subscriptions.push(
    diagnostics,
    flutterDiagnostics,
    vscode.languages.registerCodeActionsProvider({ language: "dart", scheme: "file" }, flutterDiagnostics, {
      providedCodeActionKinds: [vscode.CodeActionKind.QuickFix],
    }),
    vscode.window.onDidChangeActiveTextEditor(() => symbolProvider?.updateEditorPreview()),
    vscode.commands.registerCommand("iconwire.flutterMigrateIcon", (uri: vscode.Uri, source: FlutterIconSource, name: string) => {
      const document = vscode.workspace.textDocuments.find((doc) => doc.uri.toString() === uri.toString());
      const root = document && flutterRoot(document);
      if (root) return flutterDiagnostics?.migrate(root, false, source, name);
    }),
    vscode.window.registerWebviewViewProvider(
      SymbolBrowserProvider.viewType,
      symbolProvider,
    ),
    vscode.languages.registerCodeActionsProvider(
      { language: "kotlin", scheme: "file" },
      new IconWireCodeActionProvider(getCli),
      { providedCodeActionKinds: IconWireCodeActionProvider.providedCodeActionKinds },
    ),
    vscode.commands.registerCommand("iconwire.scan", () => runScan()),
    vscode.commands.registerCommand("iconwire.migrateDryRun", () => runMigrate(true)),
    vscode.commands.registerCommand("iconwire.migrate", (settings?: vscode.Uri) => runMigrate(false, settings)),
    vscode.commands.registerCommand("iconwire.openSettings", openIconWireSettings),
    vscode.commands.registerCommand("iconwire.openExtensionSettings", () =>
      vscode.commands.executeCommand("workbench.action.openSettings", `@ext:${context.extension.id}`)),
    vscode.languages.registerCodeLensProvider([
      { scheme: "file", pattern: "**/iconwire.toml" },
      { scheme: "untitled", pattern: "**/iconwire.toml" },
    ], {
      provideCodeLenses(document) {
        return [new vscode.CodeLens(new vscode.Range(0, 0, 0, 0), {
          command: "iconwire.migrate",
          title: flutterRoot(document) ? "Migrate Flutter Icons to Dart Files…" : "Migrate Icons…",
          arguments: [document.uri],
        })];
      },
    }),
    vscode.commands.registerCommand("iconwire.openSymbolBrowser", async () => {
      await vscode.commands.executeCommand("workbench.view.extension.iconwire");
    }),
    vscode.commands.registerCommand("iconwire.openFlutterSettings", openFlutterSettings),
    vscode.commands.registerCommand("iconwire.refreshIndex", async () => {
      await symbolProvider?.refresh();
      vscode.window.showInformationMessage("IconWire symbol index refreshed.");
    }),
    vscode.commands.registerCommand("iconwire.insertSymbol", async () => {
      if (symbolProvider) {
        await symbolProvider.insertFromContext();
      }
    }),
    vscode.commands.registerCommand("iconwire.importAndInsert", async () => {
      if (symbolProvider) {
        await symbolProvider.insertFromContext();
      }
    }),
    vscode.commands.registerCommand("iconwire.cleanup", () => runCleanup()),
    vscode.commands.registerCommand("iconwire.switchBackend", () => runSwitchBackend()),
    vscode.commands.registerCommand("iconwire.quickFixMigrate", (composeName: string, uri?: vscode.Uri) => {
      const folder = uri && vscode.workspace.getWorkspaceFolder(uri);
      const cli = uri ? folder && new IconWireCli(folder.uri.fsPath) : getCli();
      if (!cli) {
        return;
      }
      return runQuickFixMigrate(cli, composeName);
    }),
    vscode.commands.registerCommand("iconwire.quickFixPreview", (composeName: string, uri?: vscode.Uri) => {
      const folder = uri && vscode.workspace.getWorkspaceFolder(uri);
      const cli = uri ? folder && new IconWireCli(folder.uri.fsPath) : getCli();
      if (!cli) {
        return;
      }
      return runQuickFixPreview(cli, composeName);
    }),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration("iconwire.scanOnSave")) {
        bindScanOnSave(context);
      }
    }),
  );

  bindScanOnSave(context);
  void ensureCliAndScan();
}

async function ensureCliAndScan(): Promise<void> {
  const cli = getCli();
  if (!cli) {
    return;
  }
  const version = await cli.testCli();
  if (!version.success) {
    const choice = await vscode.window.showWarningMessage(
      "IconWire CLI not found. Install with: cd cli && cargo install --path .",
      "Open README",
    );
    if (choice === "Open README") {
      const root = workspaceRoot();
      if (root) {
        const readme = vscode.Uri.file(`${root}/README.md`);
        await vscode.window.showTextDocument(readme);
      }
    }
    return;
  }
  await runScan(false);
}

async function runScan(showSummary = true, document = vscode.window.activeTextEditor?.document): Promise<void> {
  const root = document?.languageId === "dart" || document?.languageId === "kotlin"
    ? flutterRoot(document) : flutterRoot();
  if (root) {
    await flutterDiagnostics?.scan(root, showSummary);
    return;
  }
  if (document?.languageId === "dart") {
    if (showSummary) vscode.window.showWarningMessage("Open a Dart file in a Flutter package to scan its icons.");
    return;
  }
  const scanRoot = workspaceRoot(document);
  const cli = scanRoot && new IconWireCli(scanRoot);
  if (!cli || !diagnostics) {
    return;
  }

  const report = await vscode.window.withProgress(
    {
      location: vscode.ProgressLocation.Window,
      title: "IconWire: scanning for deprecated icons…",
    },
    () => diagnostics!.scanWorkspace(cli),
  );

  if (!report) {
    if (showSummary) {
      vscode.window.showErrorMessage("IconWire scan failed. Check the output channel.");
      getOutputChannel().show(true);
    }
    return;
  }

  if (showSummary) {
    if (report.warnings?.length) return;
    const depCount = report.deprecated_deps.length;
    const usageCount = report.usages.length;
    vscode.window.showInformationMessage(
      `IconWire: ${usageCount} deprecated icon usage(s), ${depCount} Gradle dep(s).`,
    );
  }
}

async function runCleanup(): Promise<void> {
  const cli = getCli();
  if (!cli) {
    return;
  }

  const answer = await vscode.window.showWarningMessage(
    "Delete unused legacy ic_* XML drawables? (Font-mode projects rarely need this.)",
    { modal: true },
    "Preview",
    "Delete",
  );
  if (!answer) {
    return;
  }

  const apply = answer === "Delete";
  let result = await vscode.window.withProgress(
    {
      location: vscode.ProgressLocation.Notification,
      title: apply ? "IconWire: cleaning up drawables…" : "IconWire: cleanup preview…",
    },
    () => cli.cleanup(apply),
  );
  if (apply && !result.success && isGitSafetyFailure(`${result.stdout}\n${result.stderr}`)) {
    const force = await vscode.window.showWarningMessage(
      "Git has uncommitted changes. Force cleanup and delete the listed files anyway?",
      { modal: true },
      "Force Delete",
    );
    if (force === "Force Delete") {
      result = await vscode.window.withProgress(
        {
          location: vscode.ProgressLocation.Notification,
          title: "IconWire: forcing drawable cleanup…",
        },
        () => cli.cleanup(true, true),
      );
    }
  }

  const channel = getOutputChannel();
  channel.clear();
  channel.appendLine(result.stdout || result.stderr);
  channel.show(true);

  if (result.success) {
    vscode.window.showInformationMessage(
      apply ? "IconWire cleanup complete." : "IconWire cleanup preview complete.",
    );
  } else {
    vscode.window.showErrorMessage("IconWire cleanup failed.");
  }
}

async function runMigrate(dryRun: boolean, settingsUri?: vscode.Uri): Promise<void> {
  const document = settingsUri
    ? await vscode.workspace.openTextDocument(settingsUri)
    : vscode.window.activeTextEditor?.document;
  const fromSettings = document && path.basename(document.uri.fsPath) === "iconwire.toml";
  if (fromSettings && document.isDirty && !(document.isUntitled && document.getText() === flutterDefaults)) {
    void vscode.window.showWarningMessage("Save iconwire.toml before previewing the migration.");
    return;
  }
  const root = fromSettings ? flutterRoot(document) : activeFlutterRoot();
  if (root) {
    const choices = [
      { label: "Flutter Material Icons", description: "Icons.*", source: "icons" as const },
      { label: "Material Symbols", description: "material_symbols_icons", source: "symbols" as const },
      { label: "Both", source: undefined },
    ];
    const picked = await vscode.window.showQuickPick(choices, {
      title: "Migrate to individual Dart files",
      placeHolder: "Choose which icons to migrate",
    });
    if (picked) await flutterDiagnostics?.migrate(root, dryRun, picked.source);
    return;
  }
  if (document?.languageId === "dart") {
    void vscode.window.showWarningMessage("Open a Dart file in a Flutter package to migrate its icons.");
    return;
  }
  const project = fromSettings
    ? path.dirname(document.uri.fsPath)
    : (document && vscode.workspace.getWorkspaceFolder(document.uri)?.uri.fsPath) ?? workspaceRoot();
  if (!project) {
    void vscode.window.showWarningMessage("Open a Flutter or Compose project to migrate icons.");
    return;
  }
  const cli = new IconWireCli(project);
  const pickedSource = await vscode.window.showQuickPick([
    { label: "Compose Material Icons", description: "androidx.compose.material.icons", source: "icons" as const },
    { label: "Material Symbols Library", description: "Direct references to compose-icons", source: "symbols" as const },
    { label: "Generated Material Symbols", description: "Kotlin vectors, Android XML, or compose-icons already wired by IconWire", source: "managed" as const },
  ], { title: "Migrate icons", placeHolder: "Choose which icons to migrate" });
  if (!pickedSource) return;
  const destinations = pickedSource.source === "symbols"
    ? composeDestinations.filter(({ backend }) => backend !== "library")
    : composeDestinations;
  const target = await vscode.window.showQuickPick(destinations, {
    title: "Migrate icons",
    placeHolder: "Choose what to generate",
  });
  if (!target) return;

  const run = (preview: boolean) => pickedSource.source === "managed"
    ? cli.switchBackend(target.backend, preview, false)
    : cli.migrate(preview, false, target.backend, pickedSource.source);
  await previewComposeMigration(run, project, dryRun);
}

async function previewComposeMigration(
  run: (preview: boolean) => Promise<CliResult>, project: string, dryRun: boolean,
): Promise<void> {
  const execute = (preview: boolean) => vscode.window.withProgress({
    location: vscode.ProgressLocation.Notification,
    title: preview ? "Planning icon migration…" : "Migrating icons…",
  }, () => run(preview));
  const channel = getOutputChannel();
  const preview = await execute(true);
  channel.clear();
  channel.appendLine((preview.stdout + "\n" + preview.stderr).trim());
  channel.show(true);
  if (!preview.success) {
    void vscode.window.showErrorMessage("IconWire couldn't preview the migration. See the IconWire output.");
    return;
  }
  if (dryRun) return;
  const choice = await vscode.window.showWarningMessage(
    "Apply the icon migration shown in the IconWire output?", "Apply",
  );
  if (choice !== "Apply") return;
  const dirty = vscode.workspace.textDocuments.some((document) => {
    if (!document.isDirty || document.uri.scheme !== "file") return false;
    const relative = path.relative(project, document.uri.fsPath);
    return !path.isAbsolute(relative) && relative !== ".." && !relative.startsWith(`..${path.sep}`);
  });
  if (dirty) {
    void vscode.window.showWarningMessage("Save open files before applying the migration.");
    return;
  }
  const result = await execute(false);
  channel.appendLine((result.stdout + "\n" + result.stderr).trim());
  if (result.success) {
    void vscode.window.showInformationMessage("Icon migration applied.");
    await runScan(false);
  } else if (isGitSafetyFailure(`${result.stdout}\n${result.stderr}`)) {
    void vscode.window.showErrorMessage("Commit or stash your Git changes before applying the migration.");
  } else {
    void vscode.window.showErrorMessage("IconWire couldn't apply the migration. See the IconWire output.");
  }
}

async function runSwitchBackend(): Promise<void> {
  const cli = getCli();
  if (!cli) {
    return;
  }
  const picked = await vscode.window.showQuickPick(
    [
      { label: "Local Kotlin vectors", description: "vector — generated .kt ImageVectors", backend: "vector" as const },
      { label: "compose-icons library", description: "library — Compose Multiplatform dependency", backend: "library" as const },
      { label: "Android drawables", description: "xml — VectorDrawable resources", backend: "xml" as const },
    ],
    { title: "Switch IconWire backend", placeHolder: "Choose the destination backend" },
  );
  if (!picked) {
    return;
  }
  const action = await vscode.window.showWarningMessage(
    `Regenerate IconWire's Compose icons as ${picked.description}?`,
    { modal: true },
    "Preview",
    "Switch",
    "Switch & Remove Old XML",
  );
  if (!action) {
    return;
  }
  const dryRun = action === "Preview";
  const cleanupSource = action === "Switch & Remove Old XML";
  let result = await vscode.window.withProgress(
    {
      location: vscode.ProgressLocation.Notification,
      title: dryRun ? "IconWire: backend switch preview…" : "IconWire: switching backend…",
    },
    () => cli.switchBackend(picked.backend, dryRun, cleanupSource),
  );
  if (!dryRun && !result.success && isGitSafetyFailure(`${result.stdout}\n${result.stderr}`)) {
    const force = await vscode.window.showWarningMessage(
      "Git has uncommitted changes. Force this backend switch anyway?",
      { modal: true },
      "Force Switch",
    );
    if (force === "Force Switch") {
      result = await cli.switchBackend(picked.backend, false, cleanupSource, true);
    }
  }
  const channel = getOutputChannel();
  channel.clear();
  channel.appendLine(result.stdout || result.stderr);
  channel.show(true);
  if (result.success) {
    vscode.window.showInformationMessage(
      dryRun ? "IconWire backend switch preview complete." : "IconWire backend switch complete.",
    );
  } else {
    vscode.window.showErrorMessage("IconWire backend switch failed.");
  }
}

export function deactivate(): void {
  if (saveScanTimer) {
    clearTimeout(saveScanTimer);
  }
  saveScanDisposable?.dispose();
  diagnostics?.dispose();
}
