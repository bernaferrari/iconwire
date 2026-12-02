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
  it("generates an ImageVector reference by default", () => {
    assert.equal(
      insertCode("home", "outlined", false, 24, {}),
      "AppIcons.OutlinedHome",
    );
  });

  it("generates AppIcons composable in font mode", () => {
    assert.equal(
      insertCode("home", "outlined", true, 24, { output_mode: "font" }),
      "AppIcons.HomeIcon(filled = true)",
    );
  });

  it("uses the stable façade for managed XML", () => {
    assert.equal(insertCode("home", "rounded", true, 24, { output_mode: "xml" }), "AppIcons.RoundedFilledHome");
  });

  it("generates painterResource in xml mode", () => {
    assert.equal(
      insertCode("search", "outlined", false, 24, { output_mode: "xml", generate_app_icons: false }),
      "painterResource(R.drawable.ic_search_outlined_24)",
    );
  });

  it("generates the stable ImageVector reference in library mode", () => {
    assert.equal(
      insertCode("home", "rounded", true, 24, { output_mode: "library" }),
      "AppIcons.RoundedFilledHome",
    );
  });
});

describe("composeNameFromSymbol", () => {
  it("converts snake_case", () => {
    assert.equal(composeNameFromSymbol("calendar_today"), "CalendarToday");
  });
});
