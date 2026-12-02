import { SymbolEntry } from "./types";

export interface RankedSymbol {
  icon: SymbolEntry;
  score: number;
}

export function fuzzyScore(nameInput: string, queryInput: string): number | undefined {
  const direct = lexicalScore(nameInput, queryInput);
  const aliasScores = semanticAliases(nameInput)
    .map((alias) => lexicalScore(alias, queryInput))
    .filter((score): score is number => score !== undefined)
    .map((score) => score - 400);
  return [direct, ...aliasScores]
    .filter((score): score is number => score !== undefined)
    .sort((left, right) => right - left)[0];
}

function lexicalScore(nameInput: string, queryInput: string): number | undefined {
  const name = normalize(nameInput);
  const query = normalize(queryInput);
  if (!name || !query) return undefined;
  if (name === query) return 10_000;
  if (name.startsWith(query)) return 9_000 - lengthPenalty(name, query);

  const nameTokens = name.split("_");
  const queryTokens = query.split("_");
  if (queryTokens.every((queryToken) => nameTokens.some((token) => token.startsWith(queryToken)))) {
    return 8_500 - lengthPenalty(name, query);
  }
  if (name.includes(query)) return 8_000 - lengthPenalty(name, query);
  if (query.startsWith(name)) return 7_800 - lengthPenalty(name, query);
  if (queryTokens.every((queryToken) => nameTokens.some((token) => token.includes(queryToken)))) {
    return 7_500 - lengthPenalty(name, query);
  }
  if (isSubsequence(query.replaceAll("_", ""), name.replaceAll("_", ""))) {
    return 6_500 - lengthPenalty(name, query);
  }

  const distances = queryTokens.map((queryToken) =>
    Math.min(...nameTokens.map((nameToken) => levenshtein(queryToken, nameToken))),
  );
  if (distances.every((distance) => distance <= 2)) {
    const distance = distances.reduce((total, value) => total + value, 0);
    return 5_500 - distance * 250 - lengthPenalty(name, query);
  }
  return undefined;
}

function semanticAliases(nameInput: string): string[] {
  const aliases: Record<string, string[]> = {
    delete: ["trash", "bin", "remove item"],
    search: ["magnifying glass", "magnifier", "find"],
    settings: ["gear", "cog", "preferences"],
    person: ["user", "avatar", "profile"],
    account_circle: ["user", "avatar", "profile"],
    save: ["disk", "diskette", "store"],
    favorite: ["heart", "like"],
    close: ["cancel", "dismiss", "x"],
  };
  return aliases[normalize(nameInput)] ?? [];
}

export function rankIcons(icons: SymbolEntry[], query: string): SymbolEntry[] {
  return icons
    .map((icon): RankedSymbol | undefined => {
      const score = fuzzyScore(icon.name, query);
      return score === undefined ? undefined : { icon, score };
    })
    .filter((entry): entry is RankedSymbol => entry !== undefined)
    .sort((left, right) => right.score - left.score || left.icon.name.localeCompare(right.icon.name))
    .map(({ icon }) => icon);
}

function normalize(value: string): string {
  return value
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "");
}

function lengthPenalty(left: string, right: string): number {
  return Math.min(Math.abs(left.length - right.length), 200);
}

function isSubsequence(needle: string, haystack: string): boolean {
  let index = 0;
  for (const character of haystack) {
    if (character === needle[index]) index += 1;
    if (index === needle.length) return true;
  }
  return index === needle.length;
}

function levenshtein(left: string, right: string): number {
  let previous = Array.from({ length: right.length + 1 }, (_, index) => index);
  for (let leftIndex = 0; leftIndex < left.length; leftIndex += 1) {
    const current = [leftIndex + 1];
    for (let rightIndex = 0; rightIndex < right.length; rightIndex += 1) {
      current.push(
        Math.min(
          current[rightIndex] + 1,
          previous[rightIndex + 1] + 1,
          previous[rightIndex] + (left[leftIndex] === right[rightIndex] ? 0 : 1),
        ),
      );
    }
    previous = current;
  }
  return previous[right.length];
}
