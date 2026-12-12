// Typed wrappers around the Tauri commands (src-tauri/src/commands.rs).
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppSpec, BenchmarkResult, BuildReport, BuildRow, ModelStat, DesignNode, DesignStyle, Device, ModelInfo, PipelineEvent, ProjectRow,
  ProviderStatus, Recommendation, Settings, SigningPublic, SystemInfo, TemplateInfo, ToolCheck, UserConfig, Version,
  TechCatalog, TechConfig, TechIssue, TechProfile,
} from "./types";

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  systemInfo: () => invoke<SystemInfo>("system_info"),
  toolchain: () => invoke<ToolCheck[]>("toolchain_status"),
  dashboard: () => invoke<any>("dashboard"),

  aiDetect: () => invoke<ProviderStatus[]>("ai_detect"),
  aiShow: (model: string) => invoke<ModelInfo>("ai_show", { model }),
  aiTest: (provider: string, model: string) => invoke<{ ok: boolean; answer: string; ms: number; note: string }>("ai_test", { provider, model }),
  setActiveModel: (provider: string, model: string) => invoke<Settings>("set_active_model", { provider, model }),
  aiRecommend: () => invoke<Recommendation[]>("ai_recommend"),
  aiPull: (name: string) => invoke<string>("ai_pull", { name }),
  aiDelete: (name: string) => invoke<void>("ai_delete", { name, confirmed: true }),
  modelStats: () => invoke<{ real_builds: ModelStat[]; benchmarks: { model: string; provider: string; created: string; result: BenchmarkResult }[] }>("model_stats"),
  benchmarkStart: (model: string, withBuild: boolean) => invoke<string>("benchmark_start", { model, withBuild }),
  deviceScreenshot: (id: string, serial: string, launch: boolean) => invoke<{ path: string; data_url: string }>("device_screenshot", { id, serial, launch }),

  designStyles: () => invoke<DesignStyle[]>("design_styles"),
  startSpec: (prompt: string, config: UserConfig) => invoke<string>("start_spec", { prompt, config }),
  revalidateSpec: (spec: AppSpec) => invoke<{ spec: AppSpec; notes: string[] }>("revalidate_spec", { spec }),
  startGeneration: (spec: AppSpec, prompt: string, projectId: string | null, buildType: string) =>
    invoke<string>("start_generation", { spec, prompt, projectId, buildType }),
  cancelJob: (job: string) => invoke<boolean>("cancel_job", { job }),

  listProjects: () => invoke<ProjectRow[]>("list_projects"),
  getProject: (id: string) => invoke<{ project: ProjectRow; spec: AppSpec | null; exists: boolean; signing: SigningPublic; builds: BuildRow[] }>("get_project", { id }),
  deleteProject: (id: string, deleteFiles: boolean) => invoke<void>("delete_project", { id, deleteFiles }),
  projectFiles: (id: string) => invoke<{ path: string; dir: boolean; size: number }[]>("project_files", { id }),
  readFile: (id: string, path: string) => invoke<string>("read_project_file", { id, path }),
  writeFile: (id: string, path: string, content: string) => invoke<void>("write_project_file", { id, path, content }),
  startBuild: (id: string, buildType: string) => invoke<string>("start_build", { id, buildType }),
  startModify: (id: string, request: string, build: boolean) => invoke<string>("start_modify", { id, request, build }),
  history: (id: string) => invoke<Version[]>("project_history", { id }),
  historyDiff: (id: string, version: string) => invoke<string>("history_diff", { id, version }),
  historyRestore: (id: string, version: string) => invoke<string | null>("history_restore", { id, version }),
  listBuilds: (projectId?: string) => invoke<BuildRow[]>("list_builds", { projectId: projectId ?? null }),

  listTemplates: () => invoke<TemplateInfo[]>("list_templates"),
  templateSpec: (id: string, name: string, pkg: string) => invoke<AppSpec>("template_spec", { id, name, package: pkg }),
  createFromTemplate: (id: string, name: string, pkg: string, tech: TechConfig | null = null) => invoke<string>("create_from_template", { id, name, package: pkg, tech }),

  techCatalog: () => invoke<TechCatalog>("tech_catalog"),
  techCheck: (config: TechConfig, mainScreens: number, targetSdk: number) => invoke<{ issues: TechIssue[]; ok: boolean; summary: string }>("tech_check", { config, mainScreens, targetSdk }),
  techBeginner: (mainScreens: number) => invoke<{ config: TechConfig; reasons: string[] }>("tech_beginner", { mainScreens }),
  templateTech: (id: string) => invoke<TechConfig | null>("template_tech", { id }),
  techProfiles: () => invoke<TechProfile[]>("tech_profiles"),
  techProfileSave: (name: string, description: string, config: TechConfig) => invoke<string>("tech_profile_save", { name, description, config }),
  techProfileDelete: (id: string) => invoke<void>("tech_profile_delete", { id }),

  designerComponents: () => invoke<string[]>("designer_components"),
  designerGet: (id: string, screen: string) => invoke<{ tree: DesignNode; spec: AppSpec; has_design: boolean }>("designer_get", { id, screen }),
  designerApply: (id: string, screen: string, tree: DesignNode) => invoke<{ code: string; commit: string | null }>("designer_apply", { id, screen, tree }),
  designerPreview: (id: string, screen: string, tree: DesignNode) => invoke<string>("designer_preview", { id, screen, tree }),

  devices: () => invoke<Device[]>("list_devices"),
  installApk: (serial: string, path: string) => invoke<string>("install_apk", { serial, path }),
  launchTest: (serial: string, path: string, pkg: string) => invoke<any>("launch_test", { serial, path, package: pkg }),
  avds: () => invoke<string[]>("list_avds"),
  startEmulator: (avd: string) => invoke<void>("start_emulator", { avd }),

  signingGet: (id: string) => invoke<SigningPublic>("signing_get", { id }),
  signingCreate: (id: string, name: string, organization: string, password: string) =>
    invoke<SigningPublic>("signing_create", { id, name, organization, password }),
  signingSave: (id: string, config: { keystore: string; alias: string; store_password: string; key_password: string }) =>
    invoke<SigningPublic>("signing_save", { id, config }),
  signingRemove: (id: string) => invoke<void>("signing_remove", { id }),

  exportFile: (src: string, dst: string) => invoke<string>("export_file", { src, dst }),
  readText: (path: string) => invoke<string>("read_text", { path }),
  reveal: (path: string) => invoke<void>("reveal", { path }),
};

/** Subscribe to all pipeline events. */
export function onPipeline(cb: (e: PipelineEvent) => void): Promise<UnlistenFn> {
  return listen<PipelineEvent>("pipeline", (ev) => cb(ev.payload));
}

export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "message" in e) return String((e as any).message);
  return JSON.stringify(e);
}

export type { BuildReport };
