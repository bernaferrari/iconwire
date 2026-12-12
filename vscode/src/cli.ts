import * as cp from "child_process";
import * as fs from "fs";
import * as os from "os";
import * as path from "path";
import * as vscode from "vscode";
import { ProjectConfig, ScanReport, SymbolIndex } from "./types";
import { applySafetyFlags } from "./safety";

export interface CliResult {
  exitCode: number;
  stdout: string;
  stderr: string;
  success: boolean;
}

let tempCounter = 0;

/**
 * A fresh export path per call. Timestamps alone collide when two scans start in
 * the same millisecond, and the first to finish would delete the other's file.
 */
export function uniqueTempPath(kind: string): string {
  tempCounter += 1;
  return path.join(
    os.tmpdir(),
    `iconwire-${kind}-${process.pid}-${Date.now()}-${tempCounter}.json`,
  );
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

    const platform = process.platform === "darwin" ? "macos" : process.platform === "win32" ? "windows" : process.platform;
    const arch = process.arch === "arm64" ? "aarch64" : process.arch === "x64" ? "x86_64" : process.arch;
    const binary = `iconwire-${platform}-${arch}${process.platform === "win32" ? ".exe" : ""}`;
    const bundled = path.join(__dirname, "..", "bin", binary);
    if (fs.existsSync(bundled)) {
      if (process.platform !== "win32" && !(fs.statSync(bundled).mode & 0o100)) fs.chmodSync(bundled, 0o755);
      return bundled;
    }
    const candidates = [
      "/opt/homebrew/bin/iconwire",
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

  async run(args: string[], input?: string): Promise<CliResult> {
    const cli = this.resolvePath();
    return new Promise((resolve) => {
      const child = cp.execFile(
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
      if (input !== undefined) {
        child.stdin?.on("error", () => undefined);
        child.stdin?.end(input);
      }
    });
  }

  private projectArgs(): string[] {
    return ["--project", this.workspaceRoot];
  }

  async testCli(): Promise<CliResult> {
    return this.run(["--version"]);
  }

  async scanExport(): Promise<ScanReport | null> {
    const exportPath = uniqueTempPath("scan");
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
    const exportPath = uniqueTempPath("config");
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
    const exportPath = uniqueTempPath("index");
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
    const candidates = [
      path.join(os.homedir(), ".cache", "iconwire", "symbols-index.json"),
      path.join(os.homedir(), "Library", "Caches", "iconwire", "symbols-index.json"),
    ];
    for (const cachePath of candidates) {
      if (!fs.existsSync(cachePath)) {
        continue;
      }
      try {
        return JSON.parse(fs.readFileSync(cachePath, "utf8")) as SymbolIndex;
      } catch {
        // Try the next platform cache location.
      }
    }
    return null;
  }

  fontCacheDir(): string {
    if (process.env.ICONWIRE_CACHE_DIR) {
      return path.resolve(this.workspaceRoot, process.env.ICONWIRE_CACHE_DIR, "fonts");
    }
    const home = os.homedir();
    const cache = process.platform === "darwin" ? path.join(home, "Library", "Caches")
      : process.platform === "win32" ? process.env.LOCALAPPDATA ?? path.join(home, "AppData", "Local")
      : process.env.XDG_CACHE_HOME ?? path.join(home, ".cache");
    return path.join(cache, "iconwire", "fonts");
  }

  async replaceIcon(
    composeName: string,
    importAssets = true,
    force = false,
  ): Promise<CliResult> {
    const args = [
      "replace",
      composeName,
      ...this.projectArgs(),
      ...applySafetyFlags(true, force),
    ];
    if (importAssets) {
      args.push("--import");
    }
    return this.run(args);
  }

  async resolveSymbol(name: string, style: string, filled: boolean, size: number) {
    const args = ["resolve", name, ...this.projectArgs(), "--json", "--style", style, "--size", String(size)];
    if (filled) args.push("--filled");
    const result = await this.run(args);
    if (!result.success) throw new Error(result.stderr || "Could not resolve the icon. Check the IconWire CLI version.");
    const symbol = JSON.parse(result.stdout);
    if (typeof symbol.code !== "string" || typeof symbol.file !== "string" || typeof symbol.exists !== "boolean") {
      throw new Error("Invalid IconWire symbol response.");
    }
    return {
      code: symbol.code as string, exists: symbol.exists as boolean,
      importLine: symbol.import as string | undefined,
      destination: path.relative(this.workspaceRoot, symbol.file), backend: symbol.output_mode as string,
    };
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
    const preview = await this.run([...args, "--dry-run"]);
    return preview.success ? this.run([...args, "--auto-yes"]) : preview;
  }

  async migrate(
    dryRun: boolean, force = false, target?: "vector" | "library" | "xml", from?: "icons" | "symbols",
  ): Promise<CliResult> {
    const args = [
      "migrate",
      ...this.projectArgs(),
      ...applySafetyFlags(!dryRun, force),
    ];
    if (target) args.push("--to", target);
    if (from) args.push("--from", from);
    if (dryRun) {
      args.push("--dry-run");
    }
    return this.run(args);
  }

  async cleanup(apply: boolean, force = false): Promise<CliResult> {
    const args = ["cleanup", ...this.projectArgs()];
    if (apply) {
      args.push("--apply", ...applySafetyFlags(true, force));
    }
    return this.run(args);
  }

  async switchBackend(
    backend: "vector" | "xml" | "library",
    dryRun: boolean,
    cleanupSource = false,
    force = false,
  ): Promise<CliResult> {
    const args = ["switch", backend, ...this.projectArgs()];
    if (dryRun) {
      args.push("--dry-run");
    } else {
      args.push(...applySafetyFlags(true, force));
    }
    if (cleanupSource) {
      args.push("--cleanup-source");
    }
    return this.run(args);
  }
}
