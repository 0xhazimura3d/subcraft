export interface Cue {
  /** Stable internal identity decoupled from 1-based display index (prevents DOM key churn on split/merge/delete). */
  uid: string;
  /** 1-based display/export cue number. */
  id: number;
  start: number;
  end: number;
  start_formatted: string;
  end_formatted: string;
  text: string;
}

/** Plain cue payload sent to/from Rust & SQLite without Svelte proxy wrappers. */
export interface SerializedCue {
  id: number;
  start: number;
  end: number;
  start_formatted: string;
  end_formatted: string;
  text: string;
  duration?: number;
}

export interface DialectInfo {
  id: string;
  name_ar: string;
  name_en: string;
  flag: string;
  region: string;
  description?: string;
  initial_prompt: string;
  keywords: string[];
}

export interface ModelStatus {
  id: string;
  nameEn: string;
  nameAr: string;
  filename: string;
  url: string;
  quantized: boolean;
  isVad: boolean;
  estimatedMb: number;
  ramEstimate: string;
  speedLabel: string;
  qualityTier: string;
  recommended: boolean;
  downloaded: boolean;
  sizeBytes: number;
  localPath: string | null;
  loadedInRam: boolean;
}

export interface ModelCatalogResponse {
  models: ModelStatus[];
  vadModel: ModelStatus;
  hasAnyWhisperModel: boolean;
  modelsDir: string;
}

export interface ModelDownloadEvent {
  modelId: string;
  phase: 'starting' | 'downloading' | 'completed' | 'cancelled' | 'error';
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  speedBps: number;
  etaSecs: number | null;
  message: string | null;
}

export interface MediaProbeInfo {
  filePath: string;
  filename: string;
  duration: number;
  durationFormatted: string;
  sizeBytes: number;
  sampleRate: number;
  channels: number;
  codecName: string;
  hasVideo: boolean;
  width: number;
  height: number;
}

export interface WaveformPeaksData {
  peaksPerSec: number;
  duration: number;
  /** Interleaved signed Int8 pairs: [min0, max0, min1, max1, ...] in [-127, 127]. */
  data: Int8Array;
  bucketCount: number;
}

export interface ProjectExportRecord {
  id: string;
  projectId: string;
  filePath: string;
  format: string;
  cueCount: number;
  exportedAt: number;
  existsOnDisk: boolean;
}

export interface ProjectMeta {
  id: string;
  title: string;
  mediaPath: string | null;
  mediaFilename: string;
  mediaDuration: number;
  hasVideo: boolean;
  dialectId: string;
  modelId: string;
  activeVersionId: string | null;
  lastExportPath: string | null;
  exports: ProjectExportRecord[];
  cueCount: number;
  createdAt: number;
  updatedAt: number;
}

export interface VersionMeta {
  id: string;
  projectId: string;
  versionNumber: number;
  label: string;
  dialectId: string;
  modelId: string;
  isModified: boolean;
  cueCount: number;
  createdAt: number;
  updatedAt: number;
}

export interface VersionRecord extends VersionMeta {
  cues: SerializedCue[];
}

export interface ProjectBundle {
  project: ProjectMeta;
  versions: VersionMeta[];
  activeVersion: VersionRecord | null;
}

export type SpeedPreset = 'draft' | 'balanced' | 'accurate';

export interface BatchItem {
  id: string;
  filePath: string;
  filename: string;
  dialectId: string;
  modelId: string;
  preset: string;
  status: 'pending' | 'running' | 'completed' | 'failed' | 'cancelled';
  progress: number;
  errorMsg: string | null;
  projectId: string | null;
  exportPath: string | null;
  position: number;
  createdAt: number;
}

export interface BatchProgressPayload {
  running: boolean;
  activeItemId: string | null;
  items: BatchItem[];
  succeeded: number;
  failed: number;
}

export interface LogEntry {
  id: number;
  timestamp: string;
  source: string;
  level: 'INFO' | 'WARN' | 'ERROR' | 'SUCCESS' | string;
  message: string;
}

export interface TelemetrySnapshot {
  rss_mb: number;
  loaded_model_id: string | null;
  loaded_model_name: string | null;
  physical_cores: number;
  logical_cores: number;
  last_rtf: number | null;
}

export interface ToastItem {
  id: string;
  kind: 'info' | 'success' | 'warn' | 'error';
  title: string;
  detail?: string;
  actionLabel?: string;
  onAction?: () => void;
}

export type EnhanceStyle = 'warm' | 'balanced' | 'crisp';

export interface EnhanceParams {
  hpfHz: number;
  denoiseStrength: number;
  targetLufs: number;
  compressor: boolean;
  adaptiveEq: boolean;
  style: EnhanceStyle;
}

export interface AdaptiveEqPlan {
  style: EnhanceStyle;
  hpfHz: number;
  lowCutDb: number;
  mudCutDb: number;
  upperMidBoostDb: number;
  presenceBoostDb: number;
  airBoostDb: number;
}

export interface EnhanceExportResult {
  outputPath: string;
  sampleRate: number;
  channels: number;
  durationSecs: number;
  inputLufs: number;
  outputLufs: number;
  peakDb: number;
  elapsedMs: number;
  adaptiveEqPlan?: AdaptiveEqPlan;
}

export interface DesktopConfig {
  selectedDialect: string;
  modelId: string;
  speedPreset: SpeedPreset;
  customPrompt: string;
  customPromptsByDialect: Record<string, string>;
  extraKeywords: string;
  maxChars: number;
  maxDuration: number;
  useRtlMark: boolean;
  isEnglish: boolean;
  isDark: boolean;
  playbackSpeed: number;
  activeTab: ActiveTab;
  cpuThreads: number;
  useVad: boolean;
  enhanceBeforeTranscribe: boolean;
  enhanceParams: EnhanceParams;
  autoUnloadMinutes: number;
  autoExportBatchSrt: boolean;
  minimizeToTray: boolean;
  notifyOnComplete: boolean;
  autoCheckUpdates: boolean;
}

export type UpdatePhase =
  | 'idle'
  | 'checking'
  | 'up-to-date'
  | 'available'
  | 'downloading'
  | 'installing'
  | 'ready-to-restart'
  | 'error';

export interface AppUpdateInfo {
  currentVersion: string;
  version: string;
  date: string | null;
  body: string | null;
  releaseUrl: string;
}

export interface UpdateProgress {
  downloadedBytes: number;
  totalBytes: number | null;
  percent: number | null;
}

export interface RangeBounds {
  from: number;
  to: number;
  count: number;
}

export type RangeShiftPreview =
  | {
      ready: false;
      error: 'no-cues' | 'invalid-range' | 'invalid-delta';
      bounds?: RangeBounds;
    }
  | {
      ready: true;
      bounds: RangeBounds;
      delta: number;
      before: number;
      after: number;
      overlap: boolean;
    };

export type ActiveTab = 'visual' | 'raw';
export type AppView = 'projects' | 'workspace';
export type LeftRailTab = 'studio' | 'projects' | 'batch';
export type VideoPreviewMode = 'hidden' | 'docked' | 'pip';

export type TranscribeEvent =
  | { type: 'status'; stage: string; progress: number; message: string }
  | { type: 'info'; duration: number; progress: number; message: string }
  | { type: 'cueBatch'; cues: SerializedCue[]; progress: number; rtf: number }
  | {
      type: 'done';
      result: {
        modelId: string;
        dialectId: string;
        preset: string;
        duration: number;
        elapsedSeconds: number;
        rtf: number;
        cues: SerializedCue[];
        totalCues: number;
        cancelled: boolean;
      };
    }
  | { type: 'cancelled'; cues: SerializedCue[]; message: string }
  | { type: 'error'; message: string };
