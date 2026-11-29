// Types et appels du cœur Rust.
import { invoke } from "@tauri-apps/api/core";

export type RangeMode = "auto" | "header" | "manual";
export type Direction = "below" | "above";

export interface Threshold {
  value: number;
  direction: Direction;
  color: string;
}

export interface ViewSettings {
  palette: string;
  color_range: RangeMode;
  vmin: number | null;
  vmax: number | null;
  thresholds: Threshold[];
  nodata_color: string | null;
  nominal_thickness: number | null;
  sound_velocity: number | null;
  display_loss: boolean;
  isolines: { enabled: boolean; count: number; values: number[] | null };
  crop_to_measured: boolean;
  z_inverted: boolean;
  z_exaggeration: number;
}

export interface Issue {
  code: string;
  level: "error" | "warning" | "info";
  label: string;
  message: string;
}

export interface ScanInfo {
  profile_label: string;
  quantity: string;
  quantity_label: string;
  unit: string;
  scan: number[];
  index: number[];
  scan_step: number;
  index_step: number;
  has_saturation: boolean;
  data_min: number;
  data_max: number;
}

export interface Opened {
  file_name: string;
  path: string;
  issues: Issue[];
  metadata: [string, string][];
  scan: ScanInfo | null;
  settings: ViewSettings | null;
}

export type Extent = [number, number, number, number];

export interface Isoline {
  level: number;
  paths: [number, number][][];
}

export interface ViewData {
  low: number;
  high: number;
  unit: string;
  label: string;
  is_loss: boolean;
  palette: [number, number, number][];
  isolines: Isoline[];
  isolines_too_dense: boolean;
  extent: Extent;
}

export interface Rect {
  scan_min: number;
  scan_max: number;
  index_min: number;
  index_max: number;
}

export interface ThresholdStats {
  value: number;
  direction: Direction;
  color: string;
  below_count: number;
  above_count: number;
  below_percent: number;
  above_percent: number;
  alert_area_mm2: number;
}

export interface Statistics {
  unit: string;
  measured: number;
  missing: number;
  measured_area_mm2: number;
  minimum: number | null;
  maximum: number | null;
  mean: number | null;
  std: number | null;
  median: number | null;
  saturated_count: number | null;
  saturated_percent: number | null;
  loss_mean_percent: number | null;
  loss_max_percent: number | null;
  thresholds: ThresholdStats[];
  histogram_counts: number[];
  histogram_edges: number[];
}

export interface Annotation {
  rect: Rect;
  comment: string;
}

export interface ReportInfo {
  title: string;
  report_number: string;
  operator: string;
  client: string;
  structure: string;
  reference: string;
  logo: string | null;
  observations: string;
  annotations: Annotation[];
  orientation: "landscape" | "portrait";
  include_3d: boolean;
  div_x: number | null;
  div_y: number | null;
  div_z: number | null;
}

export type ExportKind = "image" | "csv" | "json" | "obj" | "stl" | "step";

export interface ExportOptions {
  ppm: number;
  csv_style: "fr" | "en";
  solid: boolean;
  filled: boolean;
  degree: 1 | 3;
}

export interface Startup {
  version: string;
  profiles: { id: string; label: string }[];
  palettes: string[];
  file: string | null;
  capture: string | null;
}

export const api = {
  startup: () => invoke<Startup>("startup"),
  openFile: (path: string, profileId: string | null) =>
    invoke<Opened>("open_file", { path, profileId }),
  grid: () => invoke<ArrayBuffer>("grid"),
  view: (settings: ViewSettings) => invoke<ViewData>("view", { settings }),
  pixels: (settings: ViewSettings) => invoke<ArrayBuffer>("pixels", { settings }),
  statistics: (settings: ViewSettings, region: Rect | null) =>
    invoke<Statistics>("statistics", { settings, region }),
  mesh: (settings: ViewSettings, solid: boolean) =>
    invoke<ArrayBuffer>("mesh", { settings, solid }),
  defaultSettings: () => invoke<ViewSettings>("default_settings"),
  savePreset: (path: string, settings: ViewSettings) =>
    invoke<void>("save_preset", { path, settings }),
  loadPreset: (path: string) => invoke<ViewSettings>("load_preset", { path }),
  checkPalette: (name: string) => invoke<void>("check_palette", { name }),
  export: (kind: ExportKind, path: string, settings: ViewSettings, options: ExportOptions) =>
    invoke<void>("export", { kind, path, settings, options }),
  report: (path: string, settings: ViewSettings, info: ReportInfo) =>
    invoke<void>("report", { path, settings, info }),
  savePng: (path: string, data: number[]) => invoke<void>("save_png", { path, data }),
  captureDone: (images: [string, number[]][], summary: string, success: boolean) =>
    invoke<void>("capture_done", { images, summary, success }),
};
