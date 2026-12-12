// Loaded by the VS Code extension host with the sample Compose workspace.
const assert = require("node:assert/strict");
const vscode = require("vscode");

exports.run = async function () {
  const extension = vscode.extensions.getExtension("iconwire.iconwire");
  assert.ok(extension);
  await extension.activate();
  const commands = await vscode.commands.getCommands(true);
  for (const command of ["iconwire.scan", "iconwire.insertSymbol", "iconwire.migrateDryRun"]) {
    assert.ok(commands.includes(command), command);
  }
  await vscode.commands.executeCommand("iconwire.scan");
  const found = vscode.languages.getDiagnostics().flatMap(([, entries]) => entries);
  assert.equal(found.filter(item => item.message.startsWith("Deprecated material-icons usage")).length, 8);
  assert.ok(found.some(item => item.message.includes("material-icons-extended")));
  const root = vscode.workspace.workspaceFolders[0].uri;
  await vscode.workspace.fs.writeFile(vscode.Uri.joinPath(root, "app", "StarImport.kt"),
    Buffer.from("import androidx.compose.material.icons.outlined.*\nfun screen() { Icon(Settings, contentDescription = null) }"));
  await vscode.commands.executeCommand("iconwire.scan");
  const warnings = vscode.languages.getDiagnostics(vscode.Uri.joinPath(root, "iconwire.toml"));
  assert.ok(warnings.some(item => item.message.includes("Incomplete scan")));
  await vscode.workspace.fs.writeFile(vscode.Uri.joinPath(root, ".tested"), Buffer.from("ok"));
};
