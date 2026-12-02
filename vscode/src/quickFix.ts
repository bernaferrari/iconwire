import { DEPRECATED_ICON_CODE } from "./constants";

export function composeNameFromDiagnosticCode(
  code: string | number | { value: string; target: unknown } | undefined,
): string | null {
  if (typeof code !== "string") {
    return null;
  }
  const prefix = `${DEPRECATED_ICON_CODE}:`;
  if (!code.startsWith(prefix)) {
    return null;
  }
  const name = code.slice(prefix.length);
  return name.length > 0 ? name : null;
}

export function composeNameFromRangeText(text: string): string | null {
  const iconsMatch = text.match(
    /Icons\.(?:AutoMirrored\.)?(?:Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Z][a-zA-Z0-9]*)/,
  );
  if (iconsMatch) {
    return iconsMatch[1];
  }

  const fqnMatch = text.match(
    /androidx\.compose\.material\.icons\.(?:filled|outlined|rounded|sharp|twotone)\.([A-Z][a-zA-Z0-9]*)/,
  );
  if (fqnMatch) {
    return fqnMatch[1];
  }

  const aliasMatch = text.match(
    /(?:Icon|imageVector)\s*(?:\(\s*|\=\s*)([A-Z][a-zA-Z0-9]*)\s*[,)]/,
  );
  if (aliasMatch) {
    return aliasMatch[1];
  }

  return null;
}
