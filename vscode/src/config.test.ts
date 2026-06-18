import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  composeNameFromSymbol,
  insertCode,
  resolveSymbolName,
} from "./config";

describe("resolveSymbolName", () => {
  it("maps PascalCase to snake_case", () => {
    assert.equal(resolveSymbolName("Favorite", {}), "favorite");
  });

  it("honors icon_mappings", () => {
    assert.equal(
      resolveSymbolName("Home", { icon_mappings: { Home: "house" } }),
      "house",
    );
  });
});

describe("insertCode", () => {
  it("generates AppIcons composable in font mode", () => {
    assert.equal(
      insertCode("home", "outlined", true, 24, { output_mode: "font" }),
      "AppIcons.HomeIcon(filled = true)",
    );
  });

  it("generates painterResource in xml mode", () => {
    assert.equal(
      insertCode("search", "outlined", false, 24, { output_mode: "xml" }),
      "painterResource(R.drawable.ic_search_outlined_24)",
    );
  });
});

describe("composeNameFromSymbol", () => {
  it("converts snake_case", () => {
    assert.equal(composeNameFromSymbol("calendar_today"), "CalendarToday");
  });
});