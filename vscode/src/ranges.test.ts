import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { diagnosticRangeFromUsage } from "./ranges";

describe("diagnosticRangeFromUsage", () => {
  it("converts 1-based CLI coordinates to 0-based exclusive end", () => {
    const range = diagnosticRangeFromUsage({
      line: 10,
      column: 5,
      match_text: "Icons.Filled.Home",
    });
    assert.equal(range.startLine, 9);
    assert.equal(range.startCol, 4);
    assert.equal(range.endCol, 4 + "Icons.Filled.Home".length);
  });
});