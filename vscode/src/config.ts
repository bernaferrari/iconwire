import { ProjectConfig } from "./types";

const POPULAR_ICONS = [
  "home",
  "search",
  "settings",
  "person",
  "menu",
  "close",
  "favorite",
  "star",
  "add",
  "delete",
  "edit",
  "share",
  "arrow_back",
  "arrow_forward",
  "check",
  "info",
  "warning",
  "notifications",
  "mail",
  "calendar_today",
  "photo_camera",
  "visibility",
  "lock",
  "logout",
  "download",
  "upload",
];

export function resolveSymbolName(input: string, config: ProjectConfig): string {
  if (config.icon_mappings?.[input]) {
    return config.icon_mappings[input];
  }
  if (input.includes("_") || /^[a-z0-9_]+$/.test(input)) {
    return input.toLowerCase();
  }
  return input.replace(/([a-z])([A-Z])/g, "$1_$2").toLowerCase();
}

export function composeNameFromSymbol(symbolName: string): string {
  return symbolName
    .split("_")
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join("");
}

function vectorComposeName(composeName: string, style: string, filled: boolean): string {
  const normalizedStyle = style.toLowerCase();
  if (normalizedStyle === "outlined" && filled) {
    return /^[0-9]/.test(composeName) ? `Icon${composeName}` : composeName;
  }
  const variant =
    normalizedStyle === "rounded"
      ? filled
        ? "RoundedFilled"
        : "Rounded"
      : normalizedStyle === "sharp"
        ? filled
          ? "SharpFilled"
          : "Sharp"
        : "Outlined";
  return `${variant}${composeName}`;
}

export function insertCode(
  iconName: string,
  style: string,
  filled: boolean,
  size: number,
  config: ProjectConfig,
): string {
  const symbolName = resolveSymbolName(iconName, config);
  const composeName = composeNameFromSymbol(symbolName);
  const outputMode = (config.output_mode ?? "vector").toLowerCase();

  if (outputMode === "font") {
    const name = /^[0-9]/.test(composeName) ? `Icon${composeName}` : composeName;
    return filled ? `AppIcons.${name}Icon(filled = true)` : `AppIcons.${name}Icon()`;
  }

  if (outputMode === "vector" || outputMode === "library" || (outputMode === "xml" && config.generate_app_icons !== false)) {
    return `AppIcons.${vectorComposeName(composeName, style, filled)}`;
  }

  const styleLabel = filled && style.toLowerCase() === "outlined" ? "filled" : style.toLowerCase() + (filled ? "_filled" : "");
  const resource = (config.naming_template ?? "ic_{name}_{style}_{size}")
    .split("{name}").join(symbolName).split("{style}").join(styleLabel).split("{size}").join(String(size));
  return `painterResource(R.drawable.${resource})`;
}

export function popularIcons(): string[] {
  return POPULAR_ICONS;
}

export function appIconsImportPackage(config: ProjectConfig): string | null {
  if (!config.module || !config.app_icons_path) {
    return null;
  }
  const modulePath = config.module.replace(/^:/, "");
  const kotlinPath = config.app_icons_path.replace(/\/[^/]+\.kt$/, "");
  const segments = kotlinPath.split("/").filter(Boolean);
  if (segments.length === 0) {
    return null;
  }
  // Package is typically derived from kotlin path under module; callers can refine from file.
  return segments.join(".");
}
