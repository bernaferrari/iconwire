import * as vscode from "vscode";
import { IconWireCli } from "./cli";
import {
  DEPRECATED_ICON_CODE,
  DIAGNOSTIC_SOURCE,
} from "./diagnostics";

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
        composeNameFromDiagnostic(diagnostic) ??
        this.composeNameAtRange(document, diagnostic.range);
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
        arguments: [composeName],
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
        arguments: [composeName],
      };
      actions.push(preview);
    }

    return actions;
  }

  private composeNameAtRange(
    document: vscode.TextDocument,
    range: vscode.Range,
  ): string | null {
    const text = document.getText(range);
    const iconsMatch = text.match(
      /Icons\.(?:Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Z][a-zA-Z0-9]*)/,
    );
    if (iconsMatch) {
      return iconsMatch[1];
    }

    const fqnMatch = text.match(
      /androidx\.compose\.material\.icons\.(?:filled|outlined|rounded|sharp|twotone)\.([A-Z][a-zA-Z0-9]*)/,
    );
    if (fqnMatch) {
      return fqnMatch[1];
    }

    const aliasMatch = text.match(
      /(?:Icon|imageVector)\s*(?:\(\s*|\=\s*)([A-Z][a-zA-Z0-9]*)\s*[,)]/,
    );
    if (aliasMatch) {
      return aliasMatch[1];
    }

    return null;
  }
}

function composeNameFromDiagnostic(diagnostic: vscode.Diagnostic): string | null {
  if (typeof diagnostic.code !== "string") {
    return null;
  }
  const prefix = `${DEPRECATED_ICON_CODE}:`;
  if (!diagnostic.code.startsWith(prefix)) {
    return null;
  }
  const name = diagnostic.code.slice(prefix.length);
  return name.length > 0 ? name : null;
}

export async function runQuickFixMigrate(
  cli: IconWireCli,
  composeName: string,
): Promise<void> {
  await vscode.window.withProgress(
    {
      location: vscode.ProgressLocation.Notification,
      title: `Migrating ${composeName}…`,
    },
    async () => {
      const result = await cli.replaceIcon(composeName, true);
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
    "--force",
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