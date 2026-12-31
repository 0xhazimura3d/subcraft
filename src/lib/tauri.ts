import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import type {
  BatchItem,
  BatchProgressPayload,
  DialectInfo,
  EnhanceExportResult,
  EnhanceParams,
  LogEntry,
  MediaProbeInfo,
  ModelCatalogResponse,
  ModelDownloadEvent,
  ProjectBundle,
  ProjectExportRecord,
  ProjectMeta,
  SerializedCue,
  SpeedPreset,
  TelemetrySnapshot,
  TranscribeEvent,
  TtsAudioVersion,
  TtsCatalogResponse,
  TtsDownloadEvent,
  TtsExportResult,
  TtsProjectPayload,
  TtsSynthesizeOptions,
  TtsSynthesizeResult,
  VersionMeta,
  VersionRecord,
  WaveformPeaksData,
} from './types';

export const MEDIA_EXTENSIONS = [
  'mp4',
  'mkv',
  'mov',
  'webm',
  'avi',
  'flv',
  'mp3',
  'wav',
  'm4a',
  'aac',
  'ogg',
  'opus',
  'flac',
  'wma',
];

export function isSrtPath(path: string): boolean {
  const lower = path.toLowerCase();
  return lower.endsWith('.srt') || lower.endsWith('.vtt');
}

export function mediaFileSrc(filePath: string): string {
  return convertFileSrc(filePath);
}

// -----------------------------------------------------------------------------
// Native Dialogs & OS Integration
// -----------------------------------------------------------------------------

export async function pickMediaFiles(multiple = false): Promise<string[]> {
  const selected = await openDialog({
    multiple,
    directory: false,
    filters: [
      {
        name: 'Audio & Video Media',
        extensions: MEDIA_EXTENSIONS,
      },
    ],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickSrtFile(): Promise<string | null> {
  const selected = await openDialog({
    multiple: false,
    directory: false,
    filters: [
      {
        name: 'Subtitle Files',
        extensions: ['srt', 'vtt'],
      },
    ],
  });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

export async function pickExportSavePath(
  defaultPath: string,
  format: 'srt' | 'vtt' | 'txt'
): Promise<string | null> {
  const filterMap = {
    srt: { name: 'SubRip Subtitle (.srt)', extensions: ['srt'] },
    vtt: { name: 'WebVTT Subtitle (.vtt)', extensions: ['vtt'] },
    txt: { name: 'Plain Text (.txt)', extensions: ['txt'] },
  };
  return saveDialog({
    defaultPath,
    filters: [filterMap[format]],
  });
}

export async function pickWavSavePath(defaultPath: string): Promise<string | null> {
  return saveDialog({
    defaultPath,
    filters: [{ name: 'WAV Audio (.wav)', extensions: ['wav'] }],
  });
}

export async function revealInFileManager(path: string): Promise<void> {
  try {
    await revealItemInDir(path);
  } catch (e) {
    console.error('revealItemInDir failed:', e);
  }
}

export async function subscribeDragDrop(callbacks: {
  onEnter: () => void;
  onLeave: () => void;
  onDrop: (paths: string[]) => void;
}): Promise<UnlistenFn> {
  const webview = getCurrentWebview();
  return webview.onDragDropEvent((event) => {
    const payload = event.payload;
    if (payload.type === 'enter' || payload.type === 'over') {
      callbacks.onEnter();
    } else if (payload.type === 'leave') {
      callbacks.onLeave();
    } else if (payload.type === 'drop') {
      callbacks.onLeave();
      if (payload.paths && payload.paths.length > 0) {
        callbacks.onDrop(payload.paths);
      }
    }
  });
}

// -----------------------------------------------------------------------------
// Custom Frameless Window Controls
// -----------------------------------------------------------------------------

export async function windowMinimize(): Promise<void> {
  await getCurrentWindow().minimize();
}

export async function windowToggleMaximize(): Promise<boolean> {
  const win = getCurrentWindow();
  await win.toggleMaximize();
  return win.isMaximized();
}

export async function windowIsMaximized(): Promise<boolean> {
  return getCurrentWindow().isMaximized();
}

export async function windowClose(): Promise<void> {
  await getCurrentWindow().close();
}

export async function onWindowCloseRequested(handler: () => Promise<void>): Promise<UnlistenFn> {
  return getCurrentWindow().onCloseRequested(async () => {
    await handler();
  });
}

// -----------------------------------------------------------------------------
// Rust Core Commands
// -----------------------------------------------------------------------------

export async function getDialects(): Promise<DialectInfo[]> {
  return invoke<DialectInfo[]>('get_dialects');
}

export async function listModels(): Promise<ModelCatalogResponse> {
  return invoke<ModelCatalogResponse>('list_models');
}

export async function downloadModel(
  modelId: string,
  onEvent: (ev: ModelDownloadEvent) => void
): Promise<string> {
  const channel = new Channel<ModelDownloadEvent>();
  channel.onmessage = onEvent;
  return invoke<string>('download_model', { modelId, onEvent: channel });
}

export async function cancelModelDownload(modelId: string): Promise<boolean> {
  return invoke<boolean>('cancel_model_download', { modelId });
}

export async function deleteModel(modelId: string): Promise<void> {
  return invoke<void>('delete_model', { modelId });
}

export async function probeMediaFile(filePath: string): Promise<MediaProbeInfo> {
  return invoke<MediaProbeInfo>('probe_media_file', { filePath });
}

export async function allowAssetFile(filePath: string): Promise<boolean> {
  return invoke<boolean>('allow_asset_file', { filePath });
}

export async function registerMediaFile(filePath: string): Promise<string | null> {
  return invoke<string | null>('register_media_file', { filePath });
}

export async function getWaveformPeaks(
  filePath: string,
  peaksPerSec = 100
): Promise<WaveformPeaksData> {
  const raw = await invoke<ArrayBuffer>('get_waveform_peaks', { filePath, peaksPerSec });
  const view = new DataView(raw);
  if (raw.byteLength < 16) {
    throw new Error('Invalid waveform peaks payload');
  }
  const magic = String.fromCharCode(
    view.getUint8(0),
    view.getUint8(1),
    view.getUint8(2),
    view.getUint8(3)
  );
  if (magic !== 'SCPK') {
    throw new Error(`Unexpected peaks magic: ${magic}`);
  }
  const pps = view.getUint16(6, true);
  const duration = view.getFloat64(8, true);
  const data = new Int8Array(raw, 16);
  return {
    peaksPerSec: pps,
    duration,
    data,
    bucketCount: Math.floor(data.length / 2),
  };
}

export async function exportEnhancedAudio(args: {
  filePath: string;
  outputPath: string;
  params: EnhanceParams;
}): Promise<EnhanceExportResult> {
  return invoke<EnhanceExportResult>('export_enhanced_audio', args);
}

// -----------------------------------------------------------------------------
// Offline Piper Neural TTS
// -----------------------------------------------------------------------------

export async function ttsGetCatalog(): Promise<TtsCatalogResponse> {
  return invoke<TtsCatalogResponse>('tts_get_catalog');
}

export async function ttsInstallEngine(
  engineId: string,
  onEvent: (ev: TtsDownloadEvent) => void
): Promise<string> {
  const channel = new Channel<TtsDownloadEvent>();
  channel.onmessage = onEvent;
  return invoke<string>('tts_install_engine', { engineId, onEvent: channel });
}

export async function ttsDeleteEngine(engineId: string): Promise<void> {
  return invoke<void>('tts_delete_engine', { engineId });
}

export async function ttsInstallRuntime(
  onEvent: (ev: TtsDownloadEvent) => void
): Promise<string> {
  const channel = new Channel<TtsDownloadEvent>();
  channel.onmessage = onEvent;
  return invoke<string>('tts_install_runtime', { onEvent: channel });
}

export async function ttsCancelDownload(itemId: string): Promise<boolean> {
  return invoke<boolean>('tts_cancel_download', { itemId });
}

export async function ttsDownloadVoice(
  voiceId: string,
  onEvent: (ev: TtsDownloadEvent) => void
): Promise<string> {
  const channel = new Channel<TtsDownloadEvent>();
  channel.onmessage = onEvent;
  return invoke<string>('tts_download_voice', { voiceId, onEvent: channel });
}

export async function ttsDeleteVoice(voiceId: string): Promise<void> {
  return invoke<void>('tts_delete_voice', { voiceId });
}

export async function ttsSynthesizePreview(
  options: TtsSynthesizeOptions,
  projectId: string | null = null,
  label: string | null = null
): Promise<TtsSynthesizeResult> {
  return invoke<TtsSynthesizeResult>('tts_synthesize_preview', { options, projectId, label });
}

export async function listTtsVersions(projectId: string): Promise<TtsAudioVersion[]> {
  return invoke<TtsAudioVersion[]>('list_tts_versions', { projectId });
}

export async function setActiveTtsVersion(projectId: string, versionId: string): Promise<void> {
  return invoke<void>('set_active_tts_version', { projectId, versionId });
}

export async function renameTtsVersion(
  versionId: string,
  label: string,
  notes: string | null = null
): Promise<void> {
  return invoke<void>('rename_tts_version', { versionId, label, notes });
}

export async function togglePinTtsVersion(versionId: string, pinned: boolean): Promise<void> {
  return invoke<void>('toggle_pin_tts_version', { versionId, pinned });
}

export async function deleteTtsVersion(
  projectId: string,
  versionId: string
): Promise<string | null> {
  return invoke<string | null>('delete_tts_version', { projectId, versionId });
}

export async function exportTtsVersionFile(
  versionId: string,
  outputPath: string,
  projectId: string | null = null
): Promise<ProjectExportRecord> {
  return invoke<ProjectExportRecord>('export_tts_version_file', {
    versionId,
    outputPath,
    projectId,
  });
}

export async function ttsExportAudio(
  options: TtsSynthesizeOptions,
  outputPath: string,
  projectId: string | null = null
): Promise<TtsExportResult> {
  return invoke<TtsExportResult>('tts_export_audio', { options, outputPath, projectId });
}

export async function createTtsProject(args: {
  title: string;
  payload: TtsProjectPayload;
}): Promise<ProjectMeta> {
  return invoke<ProjectMeta>('create_tts_project', { args });
}

export async function saveTtsProject(args: {
  projectId: string;
  title: string | null;
  payload: TtsProjectPayload;
  durationSecs: number | null;
}): Promise<void> {
  return invoke<void>('save_tts_project', { args });
}

export async function transcribeFileStream(
  options: {
    filePath: string;
    dialectId: string;
    modelId: string;
    customPrompt: string;
    extraKeywords: string;
    preset: SpeedPreset;
    maxChars: number;
    maxDuration: number;
    cpuThreads: number;
    useVad: boolean;
    enhance?: EnhanceParams | null;
  },
  notifyOnComplete: boolean,
  onEvent: (ev: TranscribeEvent) => void
): Promise<void> {
  const channel = new Channel<TranscribeEvent>();
  channel.onmessage = onEvent;
  await invoke('transcribe_file_stream', {
    options,
    notifyOnComplete,
    onEvent: channel,
  });
}

export async function cancelTranscription(): Promise<void> {
  return invoke<void>('cancel_transcription');
}

export async function unloadWhisperModel(): Promise<boolean> {
  return invoke<boolean>('unload_whisper_model');
}

export async function setAutoUnloadMinutes(minutes: number): Promise<void> {
  return invoke<void>('set_auto_unload_minutes', { minutes });
}

export async function setMinimizeToTray(enabled: boolean): Promise<void> {
  return invoke<void>('set_minimize_to_tray', { enabled });
}

// -----------------------------------------------------------------------------
// SQLite Projects, Versions & Settings
// -----------------------------------------------------------------------------

export async function listProjects(limit = 50): Promise<ProjectMeta[]> {
  return invoke<ProjectMeta[]>('list_projects', { limit });
}

export async function loadProject(projectId: string): Promise<ProjectBundle | null> {
  return invoke<ProjectBundle | null>('load_project', { projectId });
}

export async function createProject(args: {
  title: string;
  mediaPath: string | null;
  mediaFilename: string;
  mediaDuration: number;
  hasVideo: boolean;
  dialectId: string;
  modelId: string;
}): Promise<ProjectMeta> {
  return invoke<ProjectMeta>('create_project', { args });
}

export async function renameProject(projectId: string, title: string): Promise<void> {
  return invoke<void>('rename_project', { projectId, title });
}

export async function deleteProject(projectId: string): Promise<void> {
  return invoke<void>('delete_project', { projectId });
}

export async function deleteProjectExport(exportId: string): Promise<void> {
  return invoke<void>('delete_project_export', { exportId });
}

export async function updateProjectMedia(args: {
  projectId: string;
  mediaPath: string | null;
  mediaFilename: string;
  mediaDuration: number;
  hasVideo: boolean;
}): Promise<void> {
  return invoke<void>('update_project_media', args);
}

export async function createVersion(args: {
  projectId: string;
  label: string;
  dialectId: string;
  modelId: string;
  cues: SerializedCue[];
  isModified: boolean;
}): Promise<VersionMeta> {
  return invoke<VersionMeta>('create_version', args);
}

export async function saveVersionCues(args: {
  projectId: string;
  versionId: string;
  cues: SerializedCue[];
  isModified: boolean;
}): Promise<void> {
  return invoke<void>('save_version_cues', args);
}

export async function getVersion(versionId: string): Promise<VersionRecord | null> {
  return invoke<VersionRecord | null>('get_version', { versionId });
}

export async function deleteVersion(projectId: string, versionId: string): Promise<string | null> {
  return invoke<string | null>('delete_version', { projectId, versionId });
}

export async function getSetting(key: string): Promise<string | null> {
  return invoke<string | null>('get_setting', { key });
}

export async function setSetting(key: string, valueJson: string): Promise<void> {
  return invoke<void>('set_setting', { key, valueJson });
}

// -----------------------------------------------------------------------------
// Export / Import Subtitles
// -----------------------------------------------------------------------------

export async function exportSubtitlesToPath(args: {
  destPath: string;
  format: 'srt' | 'vtt' | 'txt';
  cues: SerializedCue[];
  useRtlMark: boolean;
  normalizeYoutube: boolean;
  overwrite: boolean;
  projectId: string | null;
}): Promise<{ savedPath: string; cueCount: number; exportRecord: ProjectExportRecord | null }> {
  return invoke('export_subtitles_to_path', { args });
}

export async function importSrtFile(
  filePath: string
): Promise<{ filename: string; filePath: string; cues: SerializedCue[] }> {
  return invoke('import_srt_file', { filePath });
}

// -----------------------------------------------------------------------------
// Batch Queue
// -----------------------------------------------------------------------------

export async function listBatchItems(): Promise<BatchItem[]> {
  return invoke<BatchItem[]>('list_batch_items');
}

export async function getBatchRunning(): Promise<boolean> {
  return invoke<boolean>('get_batch_running');
}

export async function enqueueBatchItems(
  paths: string[],
  dialectId: string,
  modelId: string,
  preset: SpeedPreset
): Promise<BatchItem[]> {
  return invoke<BatchItem[]>('enqueue_batch_items', { paths, dialectId, modelId, preset });
}

export async function startBatchQueue(options: {
  autoExportSrt: boolean;
  useRtlMark: boolean;
  maxChars: number;
  maxDuration: number;
  cpuThreads: number;
  useVad: boolean;
  enhance?: EnhanceParams | null;
  notifyOnComplete: boolean;
}): Promise<void> {
  return invoke<void>('start_batch_queue', { options });
}

export async function stopBatchQueue(): Promise<void> {
  return invoke<void>('stop_batch_queue');
}

export async function retryBatchItem(id: string): Promise<void> {
  return invoke<void>('retry_batch_item', { id });
}

export async function removeBatchItem(id: string): Promise<void> {
  return invoke<void>('remove_batch_item', { id });
}

export async function clearFinishedBatchItems(): Promise<void> {
  return invoke<void>('clear_finished_batch_items');
}

// -----------------------------------------------------------------------------
// Logs, Telemetry & Events
// -----------------------------------------------------------------------------

export async function getLogs(sinceId = 0, limit = 250): Promise<LogEntry[]> {
  return invoke<LogEntry[]>('get_logs', { sinceId, limit });
}

export async function clearLogs(): Promise<void> {
  return invoke<void>('clear_logs');
}

export async function logAppEvent(source: string, level: string, message: string): Promise<void> {
  try {
    await invoke<void>('log_app_event', { source, level, message });
  } catch {
    // ignore outside desktop
  }
}

export async function getTelemetry(): Promise<TelemetrySnapshot> {
  return invoke<TelemetrySnapshot>('get_telemetry');
}

export async function onLogEntry(cb: (entry: LogEntry) => void): Promise<UnlistenFn> {
  return listen<LogEntry>('log-entry', (e) => cb(e.payload));
}

export async function onBatchProgress(cb: (payload: BatchProgressPayload) => void): Promise<UnlistenFn> {
  return listen<BatchProgressPayload>('batch-progress', (e) => cb(e.payload));
}

export async function onProjectsChanged(cb: () => void): Promise<UnlistenFn> {
  return listen('projects-changed', () => cb());
}
