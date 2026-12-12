import { existsSync, readFileSync } from "fs";
import * as path from "path";
import * as vscode from "vscode";
import { IconWireCli } from "./cli";
import { getOutputChannel } from "./codeActions";
import { isGitSafetyFailure } from "./safety";
import { BrowserState } from "./types";

const source = "IconWire Flutter";
const diagnosticPrefix = "prefer_material_symbols:";
const migrationDiagnostic = /^prefer_material_symbols:(icons|symbols):([a-z][a-z0-9_]*)$/;

export type FlutterIconSource = "icons" | "symbols";

function flutterPubspec(root: string): boolean | undefined {
  try {
    const contents = readFileSync(path.join(root, "pubspec.yaml"), "utf8");
    return /^\s+sdk:\s*flutter\s*(?:#.*)?$/m.test(contents);
  } catch {
    return undefined;
  }
}

export function flutterRoot(document?: vscode.TextDocument): string | undefined {
  if (document) {
    if (path.basename(document.uri.fsPath) === "iconwire.toml" &&
        (document.uri.scheme === "file" || document.uri.scheme === "untitled")) {
      const root = path.dirname(document.uri.fsPath);
      return flutterPubspec(root) === true ? root : undefined;
    }
    if (document.languageId !== "dart" || document.uri.scheme !== "file") return;
    const folder = vscode.workspace.getWorkspaceFolder(document.uri)?.uri.fsPath;
    if (!folder) return;
    for (let root = path.dirname(document.uri.fsPath); ; root = path.dirname(root)) {
      const isFlutter = flutterPubspec(root);
      if (isFlutter !== undefined) return isFlutter ? root : undefined;
      if (root === folder || root === path.dirname(root)) return;
      // Some workspace folders use a different letter case on Windows.
      if (process.platform === "win32" && root.toLowerCase() === folder.toLowerCase()) return;
    }
  }
  return vscode.workspace.workspaceFolders
    ?.map((folder) => folder.uri.fsPath)
    .find((root) => flutterPubspec(root) === true);
}

type FlutterVariant = Pick<BrowserState, "style" | "filled" | "size">;

function flutterSymbolInput(name: string, variant: FlutterVariant) {
  const size = Math.min(48, Math.max(20, Math.round(variant.size)));
  return { name, size, style: variant.style, filled: variant.filled };
}

export async function describeFlutterSymbol(root: string, name: string, variant: FlutterVariant) {
  const result = await flutterCommand<unknown>(new IconWireCli(root), ["editor"], {
    ...flutterSymbolInput(name, variant), describe: true,
  });
  if (typeof result !== "object" || result === null || !("code" in result) || typeof result.code !== "string") {
    throw new Error("The IconWire CLI did not return a Flutter icon name.");
  }
  const destination = "icon_file" in result && typeof result.icon_file === "string" ? result.icon_file : undefined;
  return { code: result.code, destination, backend: "Dart", needsImport: destination ? !existsSync(path.join(root, destination)) : undefined };
}

interface FlutterUsage {
  file: string;
  name: string;
  source?: FlutterIconSource;
  line: number;
  column: number;
  end_line: number;
  end_column: number;
  skipped?: string;
  replacement?: string;
}

interface FlutterReport {
  usages: FlutterUsage[];
  changes?: { path: string }[];
}

interface Insertion {
  code: string;
  icon_file: string;
  requires_setup: boolean;
  replace_start?: number;
  replace_end?: number;
  import_offset?: number;
  import_text?: string;
  import_file?: string;
  import_source?: string;
}

async function flutterCommand<T>(cli: IconWireCli, args: string[], input?: object): Promise<T> {
  const result = await cli.run(
    ["flutter", ...args, "--project", cli.workspaceRoot, "--json"],
    input === undefined ? undefined : JSON.stringify(input),
  );
  if (!result.success) {
    throw new Error((result.stderr || result.stdout).trim() || "Could not run the IconWire Flutter CLI.");
  }
  return JSON.parse(result.stdout);
}

function reportError(error: unknown): void {
  void vscode.window.showErrorMessage(error instanceof Error ? error.message : String(error));
}

function dirtyFiles(root: string): boolean {
  return vscode.workspace.textDocuments.some((doc) => {
    if (!doc.isDirty || doc.uri.scheme !== "file") return false;
    const relative = path.relative(root, doc.uri.fsPath);
    return !path.isAbsolute(relative) && relative !== ".." && !relative.startsWith(`..${path.sep}`);
  });
}

export async function insertFlutterSymbol(
  editor: vscode.TextEditor,
  root: string,
  name: string,
  variant: FlutterVariant,
): Promise<string | undefined> {
  const cli = new IconWireCli(root);
  const document = editor.document;
  const version = document.version;
  const selection = editor.selection;
  const source = document.getText();
  const offset = document.offsetAt(selection.start);
  const symbol = flutterSymbolInput(name, variant);
  const checkSelection = () => {
    if (vscode.window.activeTextEditor !== editor || editor.document.version !== version ||
        !editor.selection.anchor.isEqual(selection.anchor) || !editor.selection.active.isEqual(selection.active)) {
      throw new Error("The selection or editor changed. Choose where to insert the icon and try again.");
    }
  };
  try {
    const plan = await vscode.window.withProgress(
      { location: vscode.ProgressLocation.Notification, title: "Checking Dart imports…" },
      () => flutterCommand<Insertion>(cli, ["editor"], { ...symbol, source, offset, end_offset: document.offsetAt(selection.end), file: document.uri.fsPath }),
    );
    checkSelection();
    if (!plan.icon_file) throw new Error("Update the IconWire CLI to insert standalone Flutter icons.");
    const owner = plan.import_file
      ? await vscode.workspace.openTextDocument(vscode.Uri.file(path.join(root, plan.import_file)))
      : undefined;
    if (owner && owner.getText() !== plan.import_source) {
      throw new Error("The Dart part’s owning library has unsaved edits. Save it before inserting.");
    }
    if (plan.requires_setup) {
      if (dirtyFiles(root)) {
        await explainSetupGitRequirement(true);
        return;
      }
      const args = ["import", name, "--style", variant.style, "--size", String(symbol.size)];
      if (variant.filled) args.push("--filled");
      await vscode.window.withProgress(
        { location: vscode.ProgressLocation.Notification, title: `Adding ${name.replaceAll("_", " ")} to your Flutter project…` },
        async () => {
          await flutterCommand<FlutterReport>(cli, [...args, "--dry-run"]);
          checkSelection();
          if (dirtyFiles(root)) throw new Error("The project changed during preview. Save your edits and try inserting again.");
          await flutterCommand<FlutterReport>(cli, [...args, "--auto-yes"]);
        },
      );
    }
    checkSelection();
    const replacement = plan.replace_start !== undefined && plan.replace_end !== undefined
      ? new vscode.Range(document.positionAt(plan.replace_start), document.positionAt(plan.replace_end))
      : selection;
    if (owner && plan.import_offset !== undefined && plan.import_text !== undefined) {
      if (owner.getText() !== plan.import_source) throw new Error("The Dart part’s owning library changed. Try again.");
      const edit = new vscode.WorkspaceEdit();
      edit.insert(owner.uri, owner.positionAt(plan.import_offset), plan.import_text);
      edit.replace(document.uri, replacement, plan.code);
      if (!await vscode.workspace.applyEdit(edit)) throw new Error("Could not insert the icon and its import.");
      return plan.code;
    }
    const success = await editor.edit((builder) => {
      if (plan.import_offset === document.offsetAt(replacement.start)) {
        builder.replace(replacement, (plan.import_text ?? "") + plan.code);
      } else {
        if (plan.import_offset !== undefined && plan.import_text !== undefined) {
          builder.insert(document.positionAt(plan.import_offset), plan.import_text);
        }
        builder.replace(replacement, plan.code);
      }
    });
    if (!success) throw new Error("Could not insert the Flutter icon into the active editor.");
    return plan.code;
  } catch (error) {
    if (error instanceof Error && isGitSafetyFailure(error.message)) {
      await explainSetupGitRequirement(false);
    } else {
      reportError(error);
    }
    return undefined;
  }
}

export async function addFlutterSymbols(root: string, names: string[], variant: FlutterVariant): Promise<void> {
  if (!names.length) return;
  const cli = new IconWireCli(root);
  const { size, style, filled } = flutterSymbolInput(names[0], variant);
  const args = ["import", ...names, "--style", style, "--size", String(size)];
  if (filled) args.push("--filled");
  try {
    const preview = await flutterCommand<FlutterReport>(cli, [...args, "--dry-run"]);
    const files = preview.changes ?? [];
    if (!files.length) {
      await vscode.window.showInformationMessage("All selected icons are already in this project.");
      return;
    }
    if (await vscode.window.showInformationMessage(
      `Add ${names.length} selected symbols?`,
      { modal: true, detail: files.map((file) => file.path).join("\n") }, "Add symbols",
    ) !== "Add symbols") return;
    if (dirtyFiles(root)) return explainSetupGitRequirement(true);
    await flutterCommand(cli, [...args, "--auto-yes"]);
    await vscode.window.showInformationMessage(`Added symbols to ${files.length} project files.`);
  } catch (error) {
    if (error instanceof Error && isGitSafetyFailure(error.message)) await explainSetupGitRequirement(false);
    else reportError(error);
  }
}

async function explainSetupGitRequirement(hasUnsavedEdits: boolean): Promise<void> {
  const nextStep = hasUnsavedEdits ? "Save your edits, then commit or stash your changes" : "Commit or stash your changes";
  const action = await vscode.window.showWarningMessage(
    `Adding this icon writes generated Dart files under lib/iconwire. ${nextStep} in Source Control and try again.`,
    "Open Source Control",
  );
  if (action === "Open Source Control") await vscode.commands.executeCommand("workbench.view.scm");
}

interface PendingFlutterScan {
  revision: number;
  showSummary: boolean;
  finished: Promise<void>;
}

export class FlutterDiagnostics implements vscode.CodeActionProvider, vscode.Disposable {
  private readonly diagnostics = vscode.languages.createDiagnosticCollection("iconwire-flutter");
  private readonly scanned = new Map<string, vscode.Uri[]>();
  private readonly requests = new Map<string, PendingFlutterScan>();

  dispose(): void {
    this.diagnostics.dispose();
  }

  scan(root: string, showSummary: boolean): Promise<void> {
    const running = this.requests.get(root);
    if (running) {
      running.revision += 1;
      running.showSummary ||= showSummary;
      return running.finished;
    }

    const request: PendingFlutterScan = { revision: 0, showSummary, finished: Promise.resolve() };
    this.requests.set(root, request);
    request.finished = this.runRequestedScans(root, request).finally(() => this.requests.delete(root));
    return request.finished;
  }

  private async runRequestedScans(root: string, request: PendingFlutterScan): Promise<void> {
    let revision: number;
    do {
      revision = request.revision;
      await this.scanRevision(root, request, revision);
    } while (revision !== request.revision);
  }

  private async scanRevision(root: string, request: PendingFlutterScan, revision: number): Promise<void> {
    try {
      const result = await flutterCommand<FlutterReport>(new IconWireCli(root), ["scan"]);
      if (request.revision !== revision) return;
      for (const file of this.scanned.get(root) ?? []) this.diagnostics.delete(file);
      const files = new Map<string, vscode.Diagnostic[]>();
      for (const usage of result.usages) {
        const file = path.join(root, usage.file);
        const open = vscode.workspace.textDocuments.find((doc) => doc.uri.fsPath === file);
        if (open?.isDirty) continue;
        const range = new vscode.Range(usage.line - 1, usage.column - 1, usage.end_line - 1, usage.end_column - 1);
        const kind = usage.source ?? "icons";
        const owner = kind === "icons" ? "Icons" : "Symbols";
        const diagnostic = new vscode.Diagnostic(range, usage.skipped ?? `Use a local Dart file for ${owner}.${usage.name}.`,
          vscode.DiagnosticSeverity.Information);
        diagnostic.source = source;
        if (!usage.skipped) diagnostic.code = `${diagnosticPrefix}${kind}:${usage.name}`;
        const list = files.get(file) ?? [];
        list.push(diagnostic);
        files.set(file, list);
      }
      const uris = [...files].map(([file, entries]) => {
        const uri = vscode.Uri.file(file);
        this.diagnostics.set(uri, entries);
        return uri;
      });
      this.scanned.set(root, uris);
      if (request.showSummary) void vscode.window.showInformationMessage(`IconWire found ${result.usages.length} Flutter icon reference(s).`);
    } catch (error) {
      if (request.showSummary && request.revision === revision) reportError(error);
    }
  }

  provideCodeActions(document: vscode.TextDocument, _range: vscode.Range, context: vscode.CodeActionContext): vscode.CodeAction[] {
    const root = flutterRoot(document);
    if (!root) return [];
    return context.diagnostics.flatMap((diagnostic) => {
      if (diagnostic.source !== source || typeof diagnostic.code !== "string") return [];
      const match = migrationDiagnostic.exec(diagnostic.code);
      if (!match) return [];
      const [, kind, name] = match;
      const owner = kind === "icons" ? "Icons" : "Symbols";
      const action = new vscode.CodeAction(`Migrate Flutter ${owner}.${name} usages…`, vscode.CodeActionKind.QuickFix);
      action.diagnostics = [diagnostic];
      action.command = { command: "iconwire.flutterMigrateIcon", title: action.title, arguments: [document.uri, kind, name] };
      return [action];
    });
  }

  async migrate(root: string, dryRun: boolean, source?: FlutterIconSource, name?: string): Promise<void> {
    const cli = new IconWireCli(root);
    const args = ["migrate"];
    if (source) args.push("--from", source);
    if (name) args.push("--only", name);
    const channel = getOutputChannel();
    try {
      const preview = await vscode.window.withProgress(
        { location: vscode.ProgressLocation.Notification, title: "Planning Flutter icon migration…" },
        () => flutterCommand<FlutterReport>(cli, [...args, "--dry-run"]),
      );
      channel.clear();
      for (const change of preview.changes ?? []) channel.appendLine(`Would update ${change.path}`);
      for (const usage of preview.usages) {
        const detail = usage.skipped ?? usage.replacement;
        const owner = usage.source === "symbols" ? "Symbols" : "Icons";
        if (detail) channel.appendLine(`${usage.file}:${usage.line} ${owner}.${usage.name} · ${detail}`);
      }
      if (dryRun || !preview.changes?.length) {
        if (!preview.changes?.length) channel.appendLine("No Flutter icon changes to apply.");
        channel.show(true);
        return;
      }
      channel.show(true);
      const approved = await vscode.window.showWarningMessage(
        `Apply the Flutter migration shown in the IconWire output?`, "Apply",
      );
      if (approved !== "Apply") return;
      if (dirtyFiles(root)) throw new Error("Save your edits and commit or stash changes before applying the migration.");
      await vscode.window.withProgress(
        { location: vscode.ProgressLocation.Notification, title: "Migrating Flutter icons…" },
        () => flutterCommand<FlutterReport>(cli, [...args, "--auto-yes"]),
      );
      void vscode.window.showInformationMessage("Flutter icon migration applied.");
      void this.scan(root, false);
    } catch (error) {
      reportError(error);
    }
  }
}
