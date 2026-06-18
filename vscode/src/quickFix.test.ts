import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  composeNameFromDiagnosticCode,
  composeNameFromRangeText,
} from "./quickFix";

describe("composeNameFromDiagnosticCode", () => {
  it("extracts compose name from diagnostic code", () => {
    assert.equal(
      composeNameFromDiagnosticCode("deprecated-material-icon:Favorite"),
      "Favorite",
    );
  });

  it("returns null for unrelated codes", () => {
    assert.equal(composeNameFromDiagnosticCode("other"), null);
  });
});

describe("composeNameFromRangeText", () => {
  it("parses Icons.* references", () => {
    assert.equal(
      composeNameFromRangeText("Icons.Filled.Home"),
      "Home",
    );
  });

  it("parses imageVector aliases", () => {
    assert.equal(
      composeNameFromRangeText("imageVector = Search,"),
      "Search",
    );
  });
});