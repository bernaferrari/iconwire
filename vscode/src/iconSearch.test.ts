import assert from "node:assert/strict";
import test from "node:test";
import { fuzzyScore, rankIcons } from "./iconSearch";
import { SymbolEntry } from "./types";

test("fuzzy score handles incomplete, subsequence, and typo queries", () => {
  assert.notEqual(fuzzyScore("trash", "tras"), undefined);
  assert.notEqual(fuzzyScore("arrow_forward", "arrfor"), undefined);
  assert.notEqual(fuzzyScore("search", "serach"), undefined);
  assert.notEqual(fuzzyScore("delete", "tras"), undefined);
  assert.equal(fuzzyScore("calendar_month", "calendar today"), undefined);
  assert.equal(fuzzyScore("settings", "totally unrelated"), undefined);
});

test("ranking keeps exact matches above close alternatives", () => {
  const icons: SymbolEntry[] = ["search_off", "search", "saved_search"].map((name) => ({
    name,
    codepoint: "",
    styles: [],
  }));
  assert.deepEqual(rankIcons(icons, "search").map((icon) => icon.name), [
    "search",
    "search_off",
    "saved_search",
  ]);
});
