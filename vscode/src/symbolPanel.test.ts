import { strict as assert } from "node:assert";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

// VS Code supplies this boundary inside the extension host. Exercise the actual
// compiled controller here with a small editor substitute.
function createProvider(vscode: object, cli: object, flutter: object = { flutterRoot: () => undefined }): object {
  const exports: Record<string, unknown> = {};
  runInNewContext(readFileSync(join(__dirname, "symbolPanel.js"), "utf8"), {
    exports,
    require: (name: string) => {
      if (name === "vscode") return vscode;
      if (name === "./flutter") return flutter;
      return require(name);
    },
  });
  const constructor = exports.SymbolBrowserProvider;
  if (typeof constructor !== "function") { throw new Error("Missing browser controller"); }
  const provider: unknown = Reflect.construct(constructor, [{}, () => cli]);
  if (typeof provider !== "object" || provider === null) { throw new Error("Invalid controller"); }
  return provider;
}

test("Kotlin actions resolve the workspace containing the active file", () => {
  const folders = ["first", "second"].map((name) => ({ uri: { fsPath: "/" + name } }));
  const document = { uri: { scheme: "file", fsPath: "/second/Screen.kt" } };
  const vscode = {
    workspace: { workspaceFolders: folders, getWorkspaceFolder: () => folders[1] },
    window: { activeTextEditor: { document } },
  };
  const exports: Record<string, unknown> = {};
  runInNewContext(readFileSync(join(__dirname, "extension.js"), "utf8"), {
    exports, require: (name: string) => name === "vscode" ? vscode : {},
  });
  const resolve = exports.workspaceRoot;
  if (typeof resolve !== "function") throw new Error("Missing workspace resolver");
  assert.equal(resolve(), "/second");
});

async function insertWithImport(importSuccess: boolean): Promise<string[]> {
  const directory = mkdtempSync(join(tmpdir(), "iconwire-picker-"));
  const facade = join(directory, "AppIcons.kt");
  const inserted: string[] = [];
  const editor = {
    document: { languageId: "kotlin", getText: () => "" },
    selection: { active: 0, start: 0, isEqual: () => true },
    edit: async (callback: (builder: { replace: (position: number, text: string) => void }) => void) => {
      callback({ replace: (_position, text) => { inserted.push(text); } });
      return true;
    },
  };
  const vscode = {
    workspace: { getConfiguration: () => ({ get: (_key: string, fallback: unknown) => fallback }) },
    ProgressLocation: { Notification: 1 },
    window: {
      activeTextEditor: editor,
      showErrorMessage: () => undefined,
      withProgress: async (_options: unknown, task: () => Promise<boolean>) => task(),
    },
  };
  const cli = {
    composeProject: async () => ({ resolved_config: { output_mode: "library" }, app_icons_file: facade }),
    importIcon: async () => {
      if (importSuccess) writeFileSync(facade, "object AppIcons {\n    val OutlinedHome: ImageVector\n}");
      return { success: importSuccess, stdout: "", stderr: "failed" };
    },
    exportConfig: async () => ({ output_mode: "library" }),
  };
  const provider = createProvider(vscode, cli);
  Reflect.set(provider, "lastSelection", { name: "home", codepoint: "e88a" });
  // A backend switch happened after the browser initially loaded.
  Reflect.set(provider, "config", { output_mode: "font" });
  const insert: unknown = Reflect.get(provider, "insertAtCursor");
  if (typeof insert !== "function") { throw new Error("Missing insertion handler"); }
  try {
    await insert.call(provider);
    return inserted;
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

test("failed imports leave the editor unchanged", async () => {
  assert.deepEqual(await insertWithImport(false), []);
});

test("insertion uses current backend after a successful import", async () => {
  assert.deepEqual(await insertWithImport(true), ["AppIcons.OutlinedHome"]);
});


test("searching hides an unavailable selection and clears its preview", async () => {
  const messages: Record<string, unknown>[] = [];
  const vscode = {
    workspace: { getConfiguration: () => ({ get: (_key: string, fallback: unknown) => fallback }) },
    window: {},
  };
  const provider = createProvider(vscode, {});
  Reflect.set(provider, "index", [{ name: "home", codepoint: "e88a" }]);
  Reflect.set(provider, "view", {
    webview: { postMessage: (message: Record<string, unknown>) => messages.push(message) },
  });
  const handle = Reflect.get(provider, "handleMessage");
  if (typeof handle !== "function") { throw new Error("Missing message handler"); }
  await handle.call(provider, { type: "search", query: "home" });
  await handle.call(provider, { type: "select", name: "home" });
  assert.equal(messages.at(-1)?.type, "preview");
  await handle.call(provider, { type: "search", query: "zzqqvvxxzzqqvv" });
  assert.equal(Reflect.get(provider, "lastSelection"), undefined);
  assert.equal(messages.at(-3)?.type, "clearPreview");
  assert.equal(messages.at(-2)?.type, "icons");
  assert.equal(messages.at(-1)?.message, "0 results");
  const icons = messages.at(-2)?.icons;
  assert.ok(Array.isArray(icons));
  assert.equal(icons.length, 0);
});

test("clearing search makes the complete catalog available with popular icons first", async () => {
  const messages: Record<string, unknown>[] = [];
  const vscode = {
    workspace: { getConfiguration: () => ({ get: (_key: string, fallback: unknown) => fallback }) },
  };
  const provider = createProvider(vscode, {});
  const index = Array.from({ length: 4000 }, (_, index) => ({ name: `example_${index}`, codepoint: "e88a" }));
  index.push({ name: "home", codepoint: "e88a" });
  Reflect.set(provider, "index", index);
  Reflect.set(provider, "view", {
    webview: { postMessage: (message: Record<string, unknown>) => messages.push(message) },
  });
  const handle = Reflect.get(provider, "handleMessage");
  if (typeof handle !== "function") { throw new Error("Missing message handler"); }
  await handle.call(provider, { type: "search", query: "" });
  const icons = messages.at(-2)?.icons;
  assert.ok(Array.isArray(icons));
  assert.equal(icons.length, index.length);
  assert.equal(icons[0].name, "home");
  assert.equal(icons.at(-1)?.name, "example_3999");
});

test("loading the symbol index preserves filters the user selected while it was loading", async () => {
  const messages: Record<string, unknown>[] = [];
  const settings: Record<string, unknown> = { preferFilled: false };
  const vscode = {
    workspace: { getConfiguration: () => ({ get: (key: string, fallback: unknown) => settings[key] ?? fallback }) },
  };
  const cli = {
    indexExport: async () => ({ icons: [{ name: "home", codepoint: "e88a" }] }),
    exportConfig: async () => ({}),
  };
  const provider = createProvider(vscode, cli);
  Reflect.set(provider, "view", {
    webview: { postMessage: (message: Record<string, unknown>) => messages.push(message) },
  });
  const handle = Reflect.get(provider, "handleMessage");
  if (typeof handle !== "function") { throw new Error("Missing message handler"); }
  const loading = handle.call(provider, { type: "ready" });
  await handle.call(provider, { type: "filter", style: "outlined", filled: true, size: 24 });
  await loading;
  assert.equal(messages.find((message) => message.type === "defaults")?.filled, true);
});

test("Flutter preview shows the CLI's configured name for the latest selection", async () => {
  const messages: Record<string, unknown>[] = [];
  const pending = new Map<string, (name: string) => void>();
  const vscode = {
    workspace: { getConfiguration: () => ({ get: (_key: string, fallback: unknown) => fallback }) },
    window: { activeTextEditor: { document: { languageId: "dart" } } },
  };
  const provider = createProvider(vscode, {}, {
    flutterRoot: () => "/project",
    describeFlutterSymbol: (_root: string, name: string) => new Promise<string>((resolve) => pending.set(name, resolve)),
  });
  Reflect.set(provider, "visibleIcons", [{ name: "home", codepoint: "e88a" }, { name: "arrow_back", codepoint: "e5c4" }]);
  Reflect.set(provider, "view", {
    webview: { postMessage: (message: Record<string, unknown>) => messages.push(message) },
  });
  const handle = Reflect.get(provider, "handleMessage");
  if (typeof handle !== "function") { throw new Error("Missing message handler"); }
  await handle.call(provider, { type: "select", name: "home" });
  await handle.call(provider, { type: "select", name: "arrow_back" });
  pending.get("arrow_back")?.("ARROW_BACK");
  await Promise.resolve();
  pending.get("home")?.("HOME");
  await Promise.resolve();
  assert.equal(messages.at(-1)?.code, "ARROW_BACK");
});
