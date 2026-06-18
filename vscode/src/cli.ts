import * as cp from "child_process";
import * as fs from "fs";
import * as os from "os";
import * as path from "path";
import * as vscode from "vscode";
import { ProjectConfig, ScanReport, SymbolIndex } from "./types";

export interface CliResult {
  exitCode: number;
  stdout: string;
  stderr: string;
  success: boolean;
}

export class IconWireCli {
  constructor(public readonly workspaceRoot: string) {}

  resolvePath(): string {
    const configured = vscode.workspace
      .getConfiguration("iconwire")
      .get<string>("cliPath", "")
      .trim();
    if (configured && fs.existsSync(configured)) {
      return configured;
    }

    const candidates = [
      "/usr/local/bin/iconwire",
      path.join(os.homedir(), ".cargo", "bin", "iconwire"),
      path.join(this.workspaceRoot, "cli", "target", "release", "iconwire"),
      path.join(this.workspaceRoot, "cli", "target", "debug", "iconwire"),
      path.join(this.workspaceRoot, "..", "cli", "target", "release", "iconwire"),
      path.join(this.workspaceRoot, "..", "cli", "target", "debug", "iconwire"),
    ];

    for (const candidate of candidates) {
      if (fs.existsSync(candidate)) {
        return candidate;
      }
    }
    return "iconwire";
  }

  async run(args: string[]): Promise<CliResult> {
    const cli = this.resolvePath();
    return new Promise((resolve) => {
      cp.execFile(
        cli,
        args,
        {
          cwd: this.workspaceRoot,
          maxBuffer: 10 * 1024 * 1024,
          env: { ...process.env, NO_COLOR: "1" },
        },
        (error, stdout, stderr) => {
          const exitCode = error?.code ?? 0;
          resolve({
            exitCode: typeof exitCode === "number" ? exitCode : 1,
            stdout: stdout?.toString() ?? "",
            stderr: stderr?.toString() ?? "",
            success: !error,
          });
        },
      );
    });
  }

  private projectArgs(): string[] {
    return ["--project", this.workspaceRoot];
  }

  async testCli(): Promise<CliResult> {
    return this.run(["--version"]);
  }

  async scanExport(): Promise<ScanReport | null> {
    const exportPath = path.join(
      os.tmpdir(),
      `iconwire-scan-${Date.now()}.json`,
    );
    const result = await this.run([
      "scan",
      ...this.projectArgs(),
      "--export",
      exportPath,
    ]);
    if (!result.success || !fs.existsSync(exportPath)) {
      if (fs.existsSync(exportPath)) {
        fs.unlinkSync(exportPath);
      }
      return null;
    }
    try {
      const json = JSON.parse(fs.readFileSync(exportPath, "utf8")) as ScanReport;
      return json;
    } catch {
      return null;
    } finally {
      if (fs.existsSync(exportPath)) {
        fs.unlinkSync(exportPath);
      }
    }
  }

  async exportConfig(): Promise<ProjectConfig | null> {
    const exportPath = path.join(
      os.tmpdir(),
      `iconwire-config-${Date.now()}.json`,
    );
    const result = await this.run([
      "config",
      ...this.projectArgs(),
      "--export",
      exportPath,
    ]);
    if (!result.success || !fs.existsSync(exportPath)) {
      if (fs.existsSync(exportPath)) {
        fs.unlinkSync(exportPath);
      }
      return null;
    }
    try {
      return JSON.parse(
        fs.readFileSync(exportPath, "utf8"),
      ) as ProjectConfig;
    } catch {
      return null;
    } finally {
      if (fs.existsSync(exportPath)) {
        fs.unlinkSync(exportPath);
      }
    }
  }

  async indexExport(refresh = false): Promise<SymbolIndex | null> {
    const exportPath = path.join(
      os.tmpdir(),
      `iconwire-index-${Date.now()}.json`,
    );
    const args = ["index", "--output", exportPath];
    if (refresh) {
      args.push("--refresh");
    }
    const result = await this.run(args);
    if (!result.success || !fs.existsSync(exportPath)) {
      return this.readCachedIndex();
    }
    try {
      return JSON.parse(
        fs.readFileSync(exportPath, "utf8"),
      ) as SymbolIndex;
    } catch {
      return this.readCachedIndex();
    } finally {
      if (fs.existsSync(exportPath)) {
        fs.unlinkSync(exportPath);
      }
    }
  }

  readCachedIndex(): SymbolIndex | null {
    const cachePath = path.join(
      os.homedir(),
      ".cache",
      "iconwire",
      "symbols-index.json",
    );
    if (!fs.existsSync(cachePath)) {
      return null;
    }
    try {
      return JSON.parse(fs.readFileSync(cachePath, "utf8")) as SymbolIndex;
    } catch {
      return null;
    }
  }

  fontCacheDir(): string {
    const home = os.homedir();
    const candidates = [
      path.join(home, ".cache", "iconwire", "fonts"),
      path.join(home, "Library", "Caches", "iconwire", "fonts"),
    ];
    for (const dir of candidates) {
      if (fs.existsSync(dir)) {
        return dir;
      }
    }
    return candidates[0];
  }

  async replaceIcon(composeName: string, importAssets = true): Promise<CliResult> {
    const args = ["replace", composeName, ...this.projectArgs(), "--force"];
    if (importAssets) {
      args.push("--import");
    }
    return this.run(args);
  }

  async importIcon(
    symbolName: string,
    style: string,
    filled: boolean,
    size: number,
  ): Promise<CliResult> {
    const args = [
      "import",
      symbolName,
      ...this.projectArgs(),
      "--style",
      style,
      "--size",
      String(size),
    ];
    if (filled) {
      args.push("--filled");
    }
    return this.run(args);
  }

  async migrate(dryRun: boolean): Promise<CliResult> {
    const args = ["migrate", ...this.projectArgs(), "--force"];
    if (dryRun) {
      args.push("--dry-run");
    }
    return this.run(args);
  }

  async cleanup(apply: boolean): Promise<CliResult> {
    const args = ["cleanup", ...this.projectArgs()];
    if (apply) {
      args.push("--apply");
    }
    return this.run(args);
  }
}