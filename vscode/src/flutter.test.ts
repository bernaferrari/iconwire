import { strict as assert } from "node:assert";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

class Position {
  constructor(readonly offset: number) {}
  isEqual(other: Position): boolean { return this.offset === other.offset; }
}

async function runInsert(requiresSetup: boolean, dirty = false, gitBlock = false) {
  const start = new Position(5);
  const end = new Position(9);
  const selection = { start, end, anchor: start, active: end };
  const edits: { start: number; end: number; text: string }[] = [];
  const calls: string[][] = [];
  const source = "Icon(null)";
  const snippet = "SymbolIcon(home)";
  const importText = "import 'iconwire/home.dart';\n\n";
  const document = {
    uri: { fsPath: "/project/lib/main.dart", scheme: "file" },
    isDirty: dirty,
    version: 1,
    getText: () => source,
    offsetAt: (position: Position) => position.offset,
    positionAt: (offset: number) => new Position(offset),
  };
  const editor = {
    document,
    selection,
    edit: async (edit: (builder: object) => void) => {
      edit({
        insert: (position: Position, text: string) =>
          edits.push({ start: position.offset, end: position.offset, text }),
        replace: (range: typeof selection, text: string) =>
          edits.push({ start: range.start.offset, end: range.end.offset, text }),
      });
      return true;
    },
  };
  const warnings: string[] = [];
  const commands: string[] = [];
  const vscode = {
    Range: class { constructor(readonly start: Position, readonly end: Position) {} },
    window: {
      activeTextEditor: editor,
      withProgress: async (_options: object, task: () => Promise<void>) => task(),
      showErrorMessage: (message: string) => assert.fail(message),
      showWarningMessage: async (message: string, action: string) => {
        warnings.push(message);
        return action;
      },
    },
    workspace: { textDocuments: [document] },
    commands: { executeCommand: async (command: string) => commands.push(command) },
    ProgressLocation: { Notification: 15 },
  };
  class Cli {
    readonly workspaceRoot = "/project";

    async run(args: string[], input?: string) {
      calls.push(args);
      if (args[1] === "editor") {
        assert.equal(JSON.parse(input ?? "").offset, start.offset);
        return {
          success: true,
          stdout: JSON.stringify({ code: snippet, replace_start: 0, replace_end: source.length, icon_file: "lib/iconwire/home.dart", import_offset: 0, import_text: importText, requires_setup: requiresSetup }),
        };
      }
      if (gitBlock && args.includes("--auto-yes")) {
        return { success: false, stderr: "Git has uncommitted changes. Commit or stash them before applying." };
      }
      return { success: true, stdout: "{}" };
    }
  }

  const exports: Record<string, unknown> = {};
  runInNewContext(readFileSync(join(__dirname, "flutter.js"), "utf8"), {
    exports,
    require: (name: string) => {
      if (name === "vscode") return vscode;
      if (name === "./cli") return { IconWireCli: Cli };
      if (name === "./codeActions") return {};
      return require(name);
    },
  });
  const insert = exports.insertFlutterSymbol;
  if (typeof insert !== "function") throw new Error("Missing Flutter insertion entry point");
  const result = await insert(editor, "/project", "home", { style: "outlined", filled: false, size: 24 });
  return { result, snippet, calls, edits, importText, warnings, commands };
}

test("Flutter Insert Icon adds a new icon to the project and replaces the editor selection", async () => {
  const { result, snippet, calls, edits, importText } = await runInsert(true);
  assert.equal(result, snippet);
  assert.equal(calls.length, 3);
  assert.ok(calls[1].includes("--dry-run"));
  assert.ok(calls[2].includes("--auto-yes"));
  assert.deepEqual(edits, [
    { start: 0, end: 10, text: importText + snippet },
  ]);
});

test("Flutter Insert Icon uses an existing icon with unsaved editor changes", async () => {
  const { result, snippet, calls, edits } = await runInsert(false, true);
  assert.equal(result, snippet);
  assert.equal(calls.length, 1);
  assert.equal(edits.length, 1);
});

test("Flutter Insert Icon explains blocked setup and opens Source Control on request", async () => {
  const { result, edits, warnings, commands } = await runInsert(true, false, true);
  assert.equal(result, undefined);
  assert.deepEqual(edits, []);
  assert.match(warnings[0], /writes generated Dart files under lib\/iconwire/);
  assert.match(warnings[0], /Commit or stash your changes/);
  assert.deepEqual(commands, ["workbench.view.scm"]);
});

test("batch import previews every symbol and applies the reviewed batch once", async () => {
  const calls: string[][] = [];
  const files = ["lib/iconwire/home.dart", "lib/iconwire/search.dart"];
  class Cli {
    constructor(readonly workspaceRoot: string) {}
    async run(args: string[]) {
      calls.push(Array.from(args));
      return { success: true, stdout: JSON.stringify({ changes: files.map((path) => ({ path })) }) };
    }
  }
  const vscode = {
    workspace: { textDocuments: [] },
    window: {
      showInformationMessage: async (_message: string, options?: { detail: string }) => {
        if (options) assert.equal(options.detail, files.join("\n"));
        return "Add symbols";
      },
    },
  };
  const exports: Record<string, unknown> = {};
  runInNewContext(readFileSync(join(__dirname, "flutter.js"), "utf8"), {
    exports, require: (name: string) => {
      if (name === "vscode") return vscode;
      if (name === "./cli") return { IconWireCli: Cli };
      if (name === "./codeActions") return {};
      return require(name);
    },
  });
  const add = exports.addFlutterSymbols;
  if (typeof add !== "function") throw new Error("Missing Flutter batch action");
  await add("/project", ["home", "search"], { style: "rounded", filled: true, size: 32 });
  assert.equal(calls.length, 2);
  assert.ok(calls[0].includes("--dry-run"));
  assert.deepEqual(calls[1], calls[0].map((arg) => arg === "--dry-run" ? "--auto-yes" : arg));
  assert.deepEqual(calls[1].slice(1, 9), ["import", "home", "search", "--style", "rounded", "--size", "32", "--filled"]);
});
