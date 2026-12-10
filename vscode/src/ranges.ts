export interface UsageLocation {
  line: number;
  column: number;
  match_text: string;
}

/** Build a VS Code–style range from CLI scan coordinates (1-based line, 1-based UTF-16 column). */
export function diagnosticRangeFromUsage(usage: UsageLocation): {
  startLine: number;
  startCol: number;
  endLine: number;
  endCol: number;
} {
  const startLine = Math.max(usage.line - 1, 0);
  const startCol = Math.max(usage.column - 1, 0);
  const endCol = startCol + usage.match_text.length;
  return { startLine, startCol, endLine: startLine, endCol };
}