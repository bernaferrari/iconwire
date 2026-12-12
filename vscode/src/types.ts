export interface IconUsage {
  compose_name: string;
  symbol_name: string;
  style: string;
  filled: boolean;
  auto_mirrored: boolean;
  file: string;
  line: number;
  column: number;
  match_text: string;
  suggested_drawable: string;
}

export interface DeprecatedDep {
  coordinate: string;
  file: string;
  line: number;
  detail?: string;
}

export interface ScanReport {
  project: string;
  deprecated_deps: DeprecatedDep[];
  usages: IconUsage[];
  unique_icons: string[];
  warnings?: string[];
}

export interface SymbolEntry {
  name: string;
  codepoint: string;
  styles: string[];
}

export interface SymbolIndex {
  version: number;
  updated_at: string;
  icons: SymbolEntry[];
}

export interface ProjectConfig {
  module?: string;
  package?: string;
  icons_dir?: string;
  font_dir?: string;
  drawable_dir?: string;
  naming_template?: string;
  output_mode?: string;
  generate_icon_files?: boolean;
  prefer_compose?: boolean;
  remove_deprecated_deps?: boolean;
  default_style?: string;
  default_size?: number;
  icon_mappings?: Record<string, string>;
  ignore_icons?: string[];
}

export interface BrowserState {
  query: string;
  style: "outlined" | "rounded" | "sharp";
  filled: boolean;
  size: number;
  selectedName?: string;
}
