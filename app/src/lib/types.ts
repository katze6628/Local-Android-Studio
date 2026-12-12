// Types mirroring the Rust structures (src-tauri/src/**). Keep in sync.

export interface Settings {
  language: string;
  theme: "dark" | "light" | "system";
  projects_dir: string;
  builds_dir: string;
  provider: "ollama" | "lmstudio" | "openai";
  model: string;
  ollama_url: string;
  lmstudio_url: string;
  openai_url: string;
  openai_key: string;
  temperature: number;
  context_size: number;
  request_timeout_secs: number;
  sdk_dir: string;
  java_home: string;
  default_min_sdk: number;
  default_target_sdk: number;
  emulator_avd: string;
  default_build_type: "debug" | "release" | "bundle";
  auto_fix: boolean;
  retry_limit: number;
  sandbox_builds: boolean;
  run_lint: boolean;
  run_unit_tests: boolean;
  offline_gradle: boolean;
  editor_font: string;
  editor_font_size: number;
  editor_theme: string;
  autosave: boolean;
}

export interface ModelInfo {
  name: string;
  size: number;
  family: string;
  parameters: string;
  quantization: string;
  context_length: number;
  capabilities: string[];
}

export interface ProviderStatus {
  id: string;
  name: string;
  url: string;
  reachable: boolean;
  version: string;
  models: ModelInfo[];
  error: string;
}

export interface SystemInfo {
  os: string;
  arch: string;
  cpu: string;
  cpus: number;
  cpu_usage: number;
  ram_total: number;
  ram_available: number;
  disk_total: number;
  disk_free: number;
  disk_path: string;
}

export interface ToolCheck { name: string; ok: boolean; detail: string; fix: string }

export interface DesignTokens {
  style: string;
  corner_radius: number;
  spacing: number;
  card_elevation: number;
  button_height: number;
  button_style: "filled" | "tonal" | "outlined";
  card_style: "elevated" | "outlined" | "filled" | "glass" | "soft";
  surface_alpha: number;
  border_width: number;
  gradient_background: boolean;
  font_family: "sans" | "serif" | "mono" | "rounded";
  title_weight: number;
  font_scale: number;
  navigation: "bottom" | "rail" | "none";
  icon_style: string;
  dynamic_color: boolean;
  default_primary: string;
  default_secondary: string;
}

export interface DesignStyle { id: string; name: string; description: string; tokens: DesignTokens }

export interface Field { name: string; type: string; required: boolean; label: string }
export interface Entity { name: string; fields: Field[] }
export interface Screen {
  id: string; title: string; description: string; kind: string; entity?: string | null;
  in_bottom_nav: boolean; icon: string; layout: string;
}
export interface Feature { name: string; description: string; screens: string[] }

export interface AppSpec {
  name: string; package: string; description: string; overview: string;
  min_sdk: number; target_sdk: number; orientation: string; theme_mode: string;
  primary_color: string; secondary_color: string; design: DesignTokens; icon_glyph: string;
  custom_icon_png?: string | null; features: Feature[]; screens: Screen[]; entities: Entity[];
  start_screen: string; permissions: string[]; external_integrations: string[]; architecture: string; ui_mode: string;
}

export interface UserConfig {
  name: string; package: string; description: string; min_sdk: number; target_sdk: number;
  primary_color: string; secondary_color: string; theme_mode: string; orientation: string;
  design_style: string; design?: DesignTokens | null; custom_icon_png?: string | null; ui_mode: string;
}

export interface SpecProposal { spec: AppSpec; notes: string[]; questions: string[]; analysis: unknown }

export interface PipelineEvent {
  job: string;
  kind: "stage" | "log" | "token" | "notice" | "done" | "error" | "result" | "progress";
  stage: string;
  status: string;
  message: string;
  data: any;
}

export interface Check { name: string; status: "passed" | "failed" | "skipped"; detail: string }

export interface ApkInfo {
  package: string; version_code: string; version_name: string; min_sdk: string; target_sdk: string;
  label: string; launchable_activity: string; signer: string; debug_signed: boolean; size: number;
}

export interface Validation { valid: boolean; checks: Check[]; info: ApkInfo }

export interface Delivery {
  app_name: string; package: string; apk_path: string; apk_file: string; apk_size: number; build_type: string;
  build_status: string; validation_status: string; output_dir: string; build_info: string; build_log: string;
  source_zip?: string | null; min_sdk: number; target_sdk: number; build_date: string; duration_ms: number;
  install_instructions: string[];
}

export interface ScreenReport { id: string; title: string; source: string; complete: boolean; notes: string[] }

export interface BuildError { file?: string | null; line?: number | null; column?: number | null; message: string }

export interface BuildReport {
  status: "SUCCESS" | "FAILED" | "CANCELLED";
  project_id: string; project_dir: string; build_id: string; message: string; attempts: number;
  delivery?: Delivery | null; validation?: Validation | null; screens: ScreenReport[];
  features: { name: string; description: string; screens: string[]; status: string; detail: string[] }[];
  tests: Check[]; errors: BuildError[]; log_path?: string | null; notes: string[];
}

export interface ProjectRow {
  id: string; name: string; package: string; path: string; description: string; prompt: string;
  created: string; updated: string; status: string; last_apk?: string | null; icon_color: string;
}

export interface BuildRow {
  id: string; project_id: string; project_name: string; started: string; finished?: string | null;
  duration_ms: number; build_type: string; status: string; apk_path?: string | null; apk_size: number;
  log_path?: string | null; validation: any; attempts: number; message: string;
}

export interface Recommendation {
  model: { name: string; title: string; license: string; size_gb: number; min_ram_gb: number; quality: string; note: string };
  fits_ram: boolean; fits_disk: boolean; warning: string; recommended: boolean;
}

export interface TemplateInfo { id: string; name: string; category: string; description: string; style: string; primary: string; screens: string[] }

export interface DesignNode { id: string; type: string; props: Record<string, any>; children: DesignNode[] }

export interface Device { serial: string; state: string; model: string; emulator: boolean }

export interface SigningPublic { configured: boolean; keystore: string; alias: string }

export interface Version { id: string; date: string; message: string }

export type Page =
  | { name: "dashboard" }
  | { name: "create"; templateSpec?: AppSpec }
  | { name: "apps" }
  | { name: "app"; id: string; tab?: string }
  | { name: "models" }
  | { name: "design"; projectId?: string; screen?: string }
  | { name: "history" }
  | { name: "templates" }
  | { name: "settings" }
  | { name: "result"; report: BuildReport };
