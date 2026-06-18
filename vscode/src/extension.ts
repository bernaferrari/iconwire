import * as vscode from "vscode";
import { IconWireCodeActionProvider, getOutputChannel, runQuickFixMigrate, runQuickFixPreview } from "./codeActions";
import { IconWireCli } from "./cli";
import { IconWireDiagnostics } from "./diagnostics";
import { SymbolBrowserProvider } from "./symbolPanel";

let diagnostics: IconWireDiagnostics | undefined;
let symbolProvider: SymbolBrowserProvider | undefined;
let saveScanTimer: ReturnType<typeof setTimeout> | undefined;
let saveScanDisposable: vscode.Disposable | undefined;

const SCAN_DEBOUNCE_MS = 600;

function workspaceRoot(): string | undefined {
  return vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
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
    if (doc.languageId !== "kotlin") {
      return;
    }
    if (saveScanTimer) {
      clearTimeout(saveScanTimer);
    }
    saveScanTimer = setTimeout(() => {
      saveScanTimer = undefined;
      void runScan(false);
    }, SCAN_DEBOUNCE_MS);
  });
  context.subscriptions.push(saveScanDisposable);
}

export function activate(context: vscode.ExtensionContext): void {
  diagnostics = new IconWireDiagnostics();
  symbolProvider = new SymbolBrowserProvider(
    context.extensionUri,
    getCli,
  );

  context.subscriptions.push(
    diagnostics,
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
    vscode.commands.registerCommand("iconwire.migrate", () => runMigrate(false)),
    vscode.commands.registerCommand("iconwire.openSymbolBrowser", async () => {
      await vscode.commands.executeCommand("workbench.view.extension.iconwire");
    }),
    vscode.commands.registerCommand("iconwire.refreshIndex", async () => {
      await symbolProvider?.refresh();
      vscode.window.showInformationMessage("IconWire symbol index refreshed.");
    }),
    vscode.commands.registerCommand("iconwire.insertSymbol", async () => {
      if (symbolProvider) {
        await symbolProvider.insertFromContext(false);
      }
    }),
    vscode.commands.registerCommand("iconwire.importAndInsert", async () => {
      if (symbolProvider) {
        await symbolProvider.insertFromContext(true);
      }
    }),
    vscode.commands.registerCommand("iconwire.cleanup", () => runCleanup()),
    vscode.commands.registerCommand("iconwire.quickFixMigrate", (composeName: string) => {
      const cli = getCli();
      if (!cli) {
        return;
      }
      return runQuickFixMigrate(cli, composeName);
    }),
    vscode.commands.registerCommand("iconwire.quickFixPreview", (composeName: string) => {
      const cli = getCli();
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

async function runScan(showSummary = true): Promise<void> {
  const cli = getCli();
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
  const result = await vscode.window.withProgress(
    {
      location: vscode.ProgressLocation.Notification,
      title: apply ? "IconWire: cleaning up drawables…" : "IconWire: cleanup preview…",
    },
    () => cli.cleanup(apply),
  );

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

async function runMigrate(dryRun: boolean): Promise<void> {
  const cli = getCli();
  if (!cli) {
    return;
  }

  if (!dryRun) {
    const answer = await vscode.window.showWarningMessage(
      "Migrate all deprecated icons in this project?",
      { modal: true },
      "Migrate",
    );
    if (answer !== "Migrate") {
      return;
    }
  }

  const result = await vscode.window.withProgress(
    {
      location: vscode.ProgressLocation.Notification,
      title: dryRun ? "IconWire: migration preview…" : "IconWire: migrating icons…",
    },
    () => cli.migrate(dryRun),
  );

  const channel = getOutputChannel();
  channel.clear();
  channel.appendLine(result.stdout || result.stderr);
  channel.show(true);

  if (result.success) {
    vscode.window.showInformationMessage(
      dryRun ? "IconWire migration preview complete." : "IconWire migration complete.",
    );
    if (!dryRun) {
      await runScan(false);
    }
  } else {
    vscode.window.showErrorMessage("IconWire migration failed.");
  }
}

export function deactivate(): void {
  if (saveScanTimer) {
    clearTimeout(saveScanTimer);
  }
  saveScanDisposable?.dispose();
  diagnostics?.dispose();
}