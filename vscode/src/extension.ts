import * as vscode from "vscode";
import { IconWireCodeActionProvider, getOutputChannel, runQuickFixMigrate, runQuickFixPreview } from "./codeActions";
import { IconWireCli } from "./cli";
import { IconWireDiagnostics } from "./diagnostics";
import { SymbolBrowserProvider } from "./symbolPanel";

let diagnostics: IconWireDiagnostics | undefined;
let symbolProvider: SymbolBrowserProvider | undefined;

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
      await vscode.commands.executeCommand("iconwire.openSymbolBrowser");
    }),
    vscode.commands.registerCommand("iconwire.importAndInsert", async () => {
      await vscode.commands.executeCommand("iconwire.openSymbolBrowser");
    }),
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
  );

  const scanOnSave = vscode.workspace.getConfiguration("iconwire").get<boolean>("scanOnSave", true);
  if (scanOnSave) {
    context.subscriptions.push(
      vscode.workspace.onDidSaveTextDocument((doc) => {
        if (doc.languageId === "kotlin") {
          void runScan(false);
        }
      }),
    );
  }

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
  diagnostics?.dispose();
}