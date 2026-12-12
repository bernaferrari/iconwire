import * as path from "path";
import * as vscode from "vscode";
import { IconWireCli } from "./cli";
import { diagnosticRangeFromUsage } from "./ranges";
import { ScanReport } from "./types";

import { DEPRECATED_ICON_CODE, DIAGNOSTIC_SOURCE } from "./constants";

export { DEPRECATED_ICON_CODE, DIAGNOSTIC_SOURCE };

export class IconWireDiagnostics {
  private readonly collection =
    vscode.languages.createDiagnosticCollection(DIAGNOSTIC_SOURCE);

  dispose(): void {
    this.collection.dispose();
  }

  clear(): void {
    this.collection.clear();
  }

  async scanWorkspace(
    cli: IconWireCli,
    token?: vscode.CancellationToken,
  ): Promise<ScanReport | null> {
    if (token?.isCancellationRequested) {
      return null;
    }
    const report = await cli.scanExport();
    if (!report) {
      return null;
    }
    if (report.warnings?.length) {
      void vscode.window.showWarningMessage("IconWire scan incomplete. " + report.warnings.join(" "));
    }
    this.applyReport(report);
    return report;
  }

  applyReport(report: ScanReport): void {
    this.collection.clear();
    const byFile = new Map<string, vscode.Diagnostic[]>();

    if (report.warnings?.length) {
      const file = vscode.Uri.file(path.join(report.project, "iconwire.toml"));
      this.collection.set(file, report.warnings.map(message => {
        const diagnostic = new vscode.Diagnostic(new vscode.Range(0, 0, 0, 0),
          "Incomplete scan. " + message, vscode.DiagnosticSeverity.Warning);
        diagnostic.source = DIAGNOSTIC_SOURCE;
        return diagnostic;
      }));
    }

    for (const usage of report.usages) {
      const filePath = this.resolveFilePath(report.project, usage.file);
      const coords = diagnosticRangeFromUsage(usage);
      const range = new vscode.Range(
        coords.startLine,
        coords.startCol,
        coords.endLine,
        coords.endCol,
      );

      const diagnostic = new vscode.Diagnostic(
        range,
        `Deprecated material-icons usage (${usage.match_text}). Migrate to Material Symbols.`,
        vscode.DiagnosticSeverity.Warning,
      );
      diagnostic.source = DIAGNOSTIC_SOURCE;
      diagnostic.code = `${DEPRECATED_ICON_CODE}:${usage.compose_name}`;
      diagnostic.relatedInformation = [
        new vscode.DiagnosticRelatedInformation(
          new vscode.Location(
            vscode.Uri.file(filePath),
            range,
          ),
          `Suggested: ${usage.filled ? "filled" : usage.style} → ${usage.suggested_drawable}`,
        ),
      ];

      const list = byFile.get(filePath) ?? [];
      list.push(diagnostic);
      byFile.set(filePath, list);
    }

    for (const dep of report.deprecated_deps) {
      const filePath = this.resolveFilePath(report.project, dep.file);
      const range = new vscode.Range(
        Math.max(dep.line - 1, 0),
        0,
        Math.max(dep.line - 1, 0),
        Number.MAX_SAFE_INTEGER,
      );
      const diagnostic = new vscode.Diagnostic(
        range,
        `Deprecated Gradle dependency: ${dep.coordinate}`,
        vscode.DiagnosticSeverity.Warning,
      );
      diagnostic.source = DIAGNOSTIC_SOURCE;
      diagnostic.code = "deprecated-material-icons-dep";

      const list = byFile.get(filePath) ?? [];
      list.push(diagnostic);
      byFile.set(filePath, list);
    }

    for (const [filePath, diagnostics] of byFile) {
      this.collection.set(vscode.Uri.file(filePath), diagnostics);
    }
  }

  private resolveFilePath(project: string, file: string): string {
    if (path.isAbsolute(file)) {
      return file;
    }
    return path.join(project, file);
  }
}