import * as vscode from "vscode";
import { IconWireCli } from "./cli";
import { DEPRECATED_ICON_CODE, DIAGNOSTIC_SOURCE } from "./constants";
import {
  composeNameFromDiagnosticCode,
  composeNameFromRangeText,
} from "./quickFix";
import { isGitSafetyFailure } from "./safety";

export class IconWireCodeActionProvider implements vscode.CodeActionProvider {
  static readonly providedCodeActionKinds = [
    vscode.CodeActionKind.QuickFix,
  ];

  constructor(private readonly getCli: () => IconWireCli | undefined) {}

  provideCodeActions(
    document: vscode.TextDocument,
    range: vscode.Range | vscode.Selection,
    context: vscode.CodeActionContext,
  ): vscode.CodeAction[] {
    const actions: vscode.CodeAction[] = [];

    for (const diagnostic of context.diagnostics) {
      if (
        diagnostic.source !== DIAGNOSTIC_SOURCE ||
        typeof diagnostic.code !== "string" ||
        !diagnostic.code.startsWith(DEPRECATED_ICON_CODE)
      ) {
        continue;
      }

      const composeName =
        composeNameFromDiagnosticCode(diagnostic.code) ??
        composeNameFromRangeText(document.getText(diagnostic.range));
      if (!composeName) {
        continue;
      }

      const migrate = new vscode.CodeAction(
        `Migrate ${composeName} to Material Symbol`,
        vscode.CodeActionKind.QuickFix,
      );
      migrate.diagnostics = [diagnostic];
      migrate.isPreferred = true;
      migrate.command = {
        command: "iconwire.quickFixMigrate",
        title: "Migrate icon",
        arguments: [composeName, document.uri],
      };
      actions.push(migrate);

      const preview = new vscode.CodeAction(
        `Preview migration for ${composeName}`,
        vscode.CodeActionKind.QuickFix,
      );
      preview.diagnostics = [diagnostic];
      preview.command = {
        command: "iconwire.quickFixPreview",
        title: "Preview migration",
        arguments: [composeName, document.uri],
      };
      actions.push(preview);
    }

    return actions;
  }

}

export async function runQuickFixMigrate(
  cli: IconWireCli,
  composeName: string,
): Promise<void> {
  const confirmation = await vscode.window.showWarningMessage(
    `Migrate all ${composeName} usages and import the required assets?`,
    { modal: true },
    "Migrate",
  );
  if (confirmation !== "Migrate") {
    return;
  }

  await vscode.window.withProgress(
    {
      location: vscode.ProgressLocation.Notification,
      title: `Migrating ${composeName}…`,
    },
    async () => {
      let result = await cli.replaceIcon(composeName, true);
      if (!result.success && isGitSafetyFailure(`${result.stdout}\n${result.stderr}`)) {
        const force = await vscode.window.showWarningMessage(
          "Git has uncommitted changes. Force migration and mix IconWire edits with them?",
          { modal: true },
          "Force Apply",
        );
        if (force === "Force Apply") {
          result = await cli.replaceIcon(composeName, true, true);
        }
      }
      const channel = getOutputChannel();
      channel.appendLine(result.stdout);
      channel.appendLine(result.stderr);
      channel.show(true);

      if (result.success) {
        vscode.window.showInformationMessage(
          `IconWire migrated ${composeName} usages.`,
        );
        await vscode.commands.executeCommand("iconwire.scan");
      } else {
        vscode.window.showErrorMessage(
          `IconWire failed to migrate ${composeName}. See output for details.`,
        );
      }
    },
  );
}

export async function runQuickFixPreview(
  cli: IconWireCli,
  composeName: string,
): Promise<void> {
  const result = await cli.run([
    "replace",
    composeName,
    "--project",
    cli.workspaceRoot,
    "--dry-run",
    "--import",
  ]);
  const channel = getOutputChannel();
  channel.clear();
  channel.appendLine(result.stdout || result.stderr);
  channel.show(true);
}

let outputChannel: vscode.OutputChannel | undefined;

export function getOutputChannel(): vscode.OutputChannel {
  if (!outputChannel) {
    outputChannel = vscode.window.createOutputChannel("IconWire");
  }
  return outputChannel;
}
