import assert from "node:assert/strict";
import test from "node:test";
import { fuzzyScore, matchRanges, rankIcons } from "./iconSearch";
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

test("match ranges explain why a name matched", () => {
  assert.deepEqual(matchRanges("arrow_forward", "forw"), [[6, 10]]);
  assert.deepEqual(matchRanges("arrow_forward_ios", "ios arrow"), [[0, 5], [14, 17]]);
  assert.deepEqual(matchRanges("arrow_forward", "arrow forward"), [[0, 13]]);
  assert.deepEqual(matchRanges("arrow_forward", "arrfor"), [[0, 3], [6, 9]]);
  assert.deepEqual(matchRanges("search", "serach"), []);
  assert.deepEqual(matchRanges("favorite", "heart"), []);
  assert.deepEqual(matchRanges("home", ""), []);
});

test("loose matches are dropped when real matches exist", () => {
  const icons: SymbolEntry[] = ["thermometer", "home", "add_home"].map((name) => ({ name, codepoint: "", styles: [] }));
  assert.deepEqual(rankIcons(icons, "home").map((icon) => icon.name), ["home", "add_home"]);
});

test("a one-letter slip outranks a scattered subsequence", () => {
  const icons: SymbolEntry[] = ["nest_wake_on_approach", "search"].map((name) => ({ name, codepoint: "", styles: [] }));
  assert.equal(rankIcons(icons, "serach")[0].name, "search");
  const arrows: SymbolEntry[] = ["error", "arrow_forward"].map((name) => ({ name, codepoint: "", styles: [] }));
  assert.equal(rankIcons(arrows, "arrfor")[0].name, "arrow_forward");
});
