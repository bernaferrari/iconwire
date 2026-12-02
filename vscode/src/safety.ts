export function applySafetyFlags(writesFiles: boolean, force = false): string[] {
  if (!writesFiles) {
    return [];
  }
  return [force ? "--force" : "--auto-yes"];
}

export function isGitSafetyFailure(output: string): boolean {
  return /uncommitted changes|working tree has uncommitted|requires a clean git|mixing uncommitted work/i.test(
    output,
  );
}
