import { planFixOverlaps, summarizeQc, type QcSummary } from './qc';
import { computeFindReplaceStats, filterCueIndices, planReplaceAll } from './search';
import {
  computeRangeShiftPreview,
  findActiveCueIndex,
  formatSeconds,
  hydrateCue,
  makeCueUid,
  parseSrtToCues,
  parseTime,
  roundMs,
  serializeCuesForStorage,
  serializeCuesToSrt,
} from './srt';
import * as api from './tauri';
import type {
  ActiveTab,
  AppView,
  BatchItem,
  Cue,
  DesktopConfig,
  DialectInfo,
  EnhanceExportResult,
  EnhanceParams,
  LeftRailTab,
  LogEntry,
  MediaProbeInfo,
  ModelCatalogResponse,
  ModelDownloadEvent,
  ProjectExportRecord,
  ProjectMeta,
  RangeShiftPreview,
  SerializedCue,
  SpeedPreset,
  TelemetrySnapshot,
  ToastItem,
  TtsAudioVersion,
  TtsCatalogResponse,
  TtsDownloadEvent,
  TtsProjectPayload,
  TtsSettings,
  TtsSynthesizeResult,
  UpdatePhase,
  UpdateProgress,
  AppUpdateInfo,
  VersionMeta,
  VideoPreviewMode,
  WaveformPeaksData,
} from './types';
import { cloneCueShallow, UndoHistory } from './undo';
import {
  checkForAppUpdate,
  computeDownloadPercent,
  formatUpdateError,
  getAppVersion,
  GITHUB_RELEASES_BASE_URL,
  openExternalUrl,
  relaunchApp,
  releaseUrlForVersion,
  type Update,
} from './updater';
import { dialectCode } from './ui';

const FALLBACK_DIALECT: DialectInfo = {
  id: 'egyptian',
  name_ar: 'العامية المصرية',
  name_en: 'Egyptian Arabic',
  flag: 'EG',
  region: 'مصر',
  initial_prompt: '',
  keywords: [],
};

export const DEFAULT_ENHANCE_PARAMS: EnhanceParams = {
  hpfHz: 80,
  denoiseStrength: 0.55,
  targetLufs: -16,
  compressor: true,
  adaptiveEq: false,
  style: 'balanced',
};

export const DEFAULT_TTS_SETTINGS: TtsSettings = {
  engineId: 'supertonic',
  voiceId: 'st3_M1',
  language: 'ar',
  speed: 1.0,
  pitchSemitones: 0.0,
  noiseScale: 0.5,
  qualitySteps: 8,
  sentenceSilence: 0.25,
  applyEnhance: false,
  referenceAudioPath: null,
  emotion: 'neutral',
};

export const DEFAULT_DESKTOP_CONFIG: DesktopConfig = {
  selectedDialect: 'egyptian',
  modelId: 'small-q5_1',
  speedPreset: 'balanced',
  customPrompt: '',
  customPromptsByDialect: {},
  extraKeywords: '',
  maxChars: 42,
  maxDuration: 5.0,
  useRtlMark: true,
  isEnglish: false,
  isDark: true,
  playbackSpeed: 1.0,
  activeTab: 'visual',
  cpuThreads: 4,
  useVad: true,
  enhanceBeforeTranscribe: false,
  enhanceParams: { ...DEFAULT_ENHANCE_PARAMS },
  ttsSettings: { ...DEFAULT_TTS_SETTINGS },
  autoUnloadMinutes: 5,
  autoExportBatchSrt: true,
  minimizeToTray: false,
  notifyOnComplete: true,
  autoCheckUpdates: true,
};

const SETTINGS_KEY = 'desktop_config_v2';
const ACTIVE_PROJECT_KEY = 'last_active_project_id';

function basenameOf(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

function stripExt(name: string): string {
  return name.replace(/\.[^/.]+$/, '') || name;
}

function defaultExportPathFor(
  mediaPath: string | null,
  fallbackTitle: string,
  ext: 'srt' | 'vtt' | 'txt'
): string {
  if (mediaPath) {
    const cleaned = mediaPath.replace(/\.[^/.]+$/, '');
    return `${cleaned}.${ext}`;
  }
  const stem = stripExt(fallbackTitle || 'subtitles');
  return `${stem}.${ext}`;
}

export class StudioState {
  // --- Window & Layout ---
  currentView = $state<AppView>('projects');
  isDark = $state(true);
  isEnglish = $state(false);
  isMaximized = $state(false);
  leftRailOpen = $state(true);
  ttsSidebarOpen = $state(true);
  leftRailTab = $state<LeftRailTab>('studio');
  leftRailWidth = $state(280);
  videoPreviewMode = $state<VideoPreviewMode>('docked');
  videoPaneWidth = $state(360);
  waveformHeight = $state(160);
  logsDrawerOpen = $state(false);
  logsDrawerHeight = $state(200);
  dragOver = $state(false);

  // --- Modals & Overlays ---
  showSettingsModal = $state(false);
  showModelManager = $state(false);
  showAudioEnhanceModal = $state(false);
  showCommandPalette = $state(false);
  showShortcutsModal = $state(false);
  showUpdateModal = $state(false);

  // --- App Version & Auto-Updater ---
  appVersion = $state('1.0.0');
  autoCheckUpdates = $state(DEFAULT_DESKTOP_CONFIG.autoCheckUpdates);
  updatePhase = $state<UpdatePhase>('idle');
  availableUpdate = $state<AppUpdateInfo | null>(null);
  updateProgress = $state<UpdateProgress>({
    downloadedBytes: 0,
    totalBytes: null,
    percent: null,
  });
  updateError = $state<string | null>(null);
  lastUpdateCheckAt = $state<number | null>(null);
  private pendingUpdateHandle: Update | null = null;
  private startupUpdateTimer: ReturnType<typeof setTimeout> | null = null;

  // --- Floating Toast Notifications ---
  toasts = $state<ToastItem[]>([]);
  private toastTimers = new Map<string, ReturnType<typeof setTimeout>>();

  // --- Dialect, Model & Performance Configuration ---
  dialects = $state<DialectInfo[]>([]);
  modelsCatalog = $state<ModelCatalogResponse | null>(null);
  downloadProgress = $state<Record<string, ModelDownloadEvent>>({});
  selectedDialect = $state(DEFAULT_DESKTOP_CONFIG.selectedDialect);
  modelId = $state(DEFAULT_DESKTOP_CONFIG.modelId);
  speedPreset = $state<SpeedPreset>(DEFAULT_DESKTOP_CONFIG.speedPreset);
  customPrompt = $state('');
  customPromptsByDialect: Record<string, string> = {};
  extraKeywords = $state('');
  maxChars = $state(DEFAULT_DESKTOP_CONFIG.maxChars);
  maxDuration = $state(DEFAULT_DESKTOP_CONFIG.maxDuration);
  useRtlMark = $state(DEFAULT_DESKTOP_CONFIG.useRtlMark);
  cpuThreads = $state(DEFAULT_DESKTOP_CONFIG.cpuThreads);
  useVad = $state(DEFAULT_DESKTOP_CONFIG.useVad);
  enhanceBeforeTranscribe = $state(DEFAULT_DESKTOP_CONFIG.enhanceBeforeTranscribe);
  enhanceParams = $state<EnhanceParams>({ ...DEFAULT_ENHANCE_PARAMS });
  isExportingEnhancedAudio = $state(false);
  lastEnhanceResult = $state<EnhanceExportResult | null>(null);
  enhanceExportError = $state<string | null>(null);

  // --- Offline Piper TTS Studio ---
  ttsCatalog = $state<TtsCatalogResponse | null>(null);
  ttsDownloadProgress = $state<Record<string, TtsDownloadEvent>>({});
  ttsCancelling = $state<Record<string, boolean>>({});
  ttsSettings = $state<TtsSettings>({ ...DEFAULT_TTS_SETTINGS });
  activeTtsProject = $state<ProjectMeta | null>(null);
  ttsVersions = $state<TtsAudioVersion[]>([]);
  activeTtsVersionId = $state<string | null>(null);
  ttsText = $state('');
  ttsSynthesizing = $state(false);
  ttsExporting = $state(false);
  ttsPreviewResult = $state<TtsSynthesizeResult | null>(null);
  ttsError = $state<string | null>(null);
  ttsAutoSaveFlash = $state(false);
  private ttsAutoSaveTimer: ReturnType<typeof setTimeout> | null = null;
  private ttsAutoSaveFlashTimer: ReturnType<typeof setTimeout> | null = null;

  autoUnloadMinutes = $state(DEFAULT_DESKTOP_CONFIG.autoUnloadMinutes);
  autoExportBatchSrt = $state(DEFAULT_DESKTOP_CONFIG.autoExportBatchSrt);
  minimizeToTray = $state(DEFAULT_DESKTOP_CONFIG.minimizeToTray);
  notifyOnComplete = $state(DEFAULT_DESKTOP_CONFIG.notifyOnComplete);

  // --- Projects & Versions (SQLite-backed) ---
  projects = $state<ProjectMeta[]>([]);
  activeProject = $state<ProjectMeta | null>(null);
  versions = $state<VersionMeta[]>([]);
  activeVersionId = $state<string | null>(null);
  autoSaveFlash = $state(false);
  hasUnsavedExport = $state(false);
  private autoSaveFlashTimer: ReturnType<typeof setTimeout> | null = null;
  private autoSaveDebounceTimer: ReturnType<typeof setTimeout> | null = null;
  private pendingAutoSaveModified = false;

  // --- Zero-Copy Local Media & Waveform ---
  mediaPath = $state<string | null>(null);
  mediaUrl = $state('');
  probedInfo = $state<MediaProbeInfo | null>(null);
  hasVideo = $state(false);
  waveformPeaks = $state.raw<WaveformPeaksData | null>(null);
  waveformLoading = $state(false);
  waveformZoom = $state(60); // pixels per second (10..260)
  waveformAutoScroll = $state(true);

  // --- Playback Engine (Single <video>/<audio> element) ---
  mediaElement: HTMLMediaElement | null = null;
  mediaReady = $state(false);
  mediaError = $state(false);
  isPlaying = $state(false);
  /** High-precision non-reactive playback clock (read by canvas & click handlers). */
  currentTime = 0;
  /** Coarse integer-second reactive clock for transport MM:SS readout (updates at <= 1Hz). */
  displayTime = $state(0);
  /** UID of the single cue whose interior currently contains the playhead (avoids 60Hz CueCard fan-out). */
  splitableCueUid = $state<string | null>(null);
  duration = $state(0);
  volume = $state(1.0);
  isMuted = $state(false);
  playbackSpeed = $state(1.0);
  loopSelectedCue = $state(false);
  segmentEndStopTime: number | null = null;
  pendingCueToPlay: Cue | null = null;
  private rafId: number | null = null;
  private playbackFrameListeners = new Set<(time: number, invalidateStatic?: boolean) => void>();
  private pendingScrubTime: number | null = null;
  private scrubSeekTimer: ReturnType<typeof setTimeout> | null = null;
  private lastMediaSeekAt = 0;
  private needsRestorePosition = false;
  private segmentPlayToken = 0;
  private awaitingSegmentSeek = false;
  private pendingSegmentSeekCleanup: (() => void) | null = null;

  // --- Transcription State ---
  isTranscribing = $state(false);
  isStoppingTranscription = $state(false);
  progressMsg = $state('');
  progressPct = $state(0);
  liveRtf = $state(0);

  // --- Subtitle Cues ($state.raw for 5,000+ cues zero-Proxy perf) ---
  cues = $state.raw<Cue[]>([]);
  cuesContentRev = $state(0);
  activeCueTextRev = $state(0);
  qcRev = $state(0);
  findStatsRev = $state(0);
  private uidToIndex = new Map<string, number>();
  private activeCueTextTimer: ReturnType<typeof setTimeout> | null = null;
  private qcDebounceTimer: ReturnType<typeof setTimeout> | null = null;
  private findStatsDebounceTimer: ReturnType<typeof setTimeout> | null = null;

  rawSrtText = '';
  rawSrtRev = $state(0);
  rawSrtDirty = $state(false);
  rawTextareaRef: HTMLTextAreaElement | null = null;
  activeTab = $state<ActiveTab>('visual');

  // --- Selection & Focus ---
  selectedUid = $state<string | null>(null);
  activeUid = $state<string | null>(null);
  focusedCueUid = $state<string | null>(null);
  scrollRequest = $state<{ index: number; token: number } | null>(null);
  private scrollToken = 0;

  // --- Undo / Redo ---
  private undoHistory = new UndoHistory();
  canUndo = $state(false);
  canRedo = $state(false);

  // --- Search, QC Filter, Find & Replace, Range Shift ---
  searchQuery = $state('');
  debouncedSearchQuery = $state('');
  qcFilterOnly = $state(false);
  private searchDebounceTimer: ReturnType<typeof setTimeout> | null = null;

  rangeFrom = $state('');
  rangeTo = $state('');
  rangeDelta = $state('');
  rangeShiftMsg = $state('');
  private rangeShiftTimer: ReturnType<typeof setTimeout> | null = null;

  findReplaceOpen = $state(false);
  findText = $state('');
  debouncedFindText = $state('');
  replaceText = $state('');
  findCaseSensitive = $state(false);
  findWholeWord = $state(false);
  replaceFlashMsg = $state('');
  findReplaceInputRef: HTMLInputElement | null = null;
  private findDebounceTimer: ReturnType<typeof setTimeout> | null = null;
  private replaceFlashTimer: ReturnType<typeof setTimeout> | null = null;

  // --- Batch Queue ---
  batchItems = $state<BatchItem[]>([]);
  batchRunning = $state(false);
  batchStopping = $state(false);
  cancellingModels = $state<Record<string, boolean>>({});

  // --- Logs & Telemetry ---
  logs = $state.raw<LogEntry[]>([]);
  telemetry = $state<TelemetrySnapshot>({
    rss_mb: 0,
    loaded_model_id: null,
    loaded_model_name: null,
    physical_cores: 4,
    logical_cores: 8,
    last_rtf: null,
  });
  private telemetryTimer: ReturnType<typeof setInterval> | null = null;
  private unlisteners: Array<() => void> = [];

  // ===========================================================================
  // Derived Computations
  // ===========================================================================

  currentDialectObj = $derived.by<DialectInfo>(() => {
    return this.dialects.find((d) => d.id === this.selectedDialect) || FALLBACK_DIALECT;
  });

  hasAnyWhisperModel = $derived.by<boolean>(() => {
    return this.modelsCatalog?.hasAnyWhisperModel ?? false;
  });

  selectedModelStatus = $derived.by(() => {
    return this.modelsCatalog?.models.find((m) => m.id === this.modelId) ?? null;
  });

  activeVersionObj = $derived.by<VersionMeta | null>(() => {
    if (!this.activeVersionId) return null;
    return this.versions.find((v) => v.id === this.activeVersionId) || null;
  });

  activeTtsVersionObj = $derived.by<TtsAudioVersion | null>(() => {
    if (!this.activeTtsVersionId) return null;
    return this.ttsVersions.find((v) => v.id === this.activeTtsVersionId) || null;
  });

  selectedCueIndex = $derived.by<number>(() => {
    const _cues = this.cues;
    void _cues;
    const target = this.selectedUid || this.activeUid;
    if (!target) return -1;
    return this.findCueIndexByUid(target);
  });

  activeCueObj = $derived.by<Cue | null>(() => {
    const _rev = this.cuesContentRev;
    void _rev;
    const idx = this.selectedCueIndex;
    return idx !== -1 ? this.cues[idx] : null;
  });

  playbackCueObj = $derived.by<Cue | null>(() => {
    const _rev = this.cuesContentRev;
    void _rev;
    if (!this.activeUid) return null;
    const idx = this.findCueIndexByUid(this.activeUid);
    return idx !== -1 ? this.cues[idx] : null;
  });

  activeCueDisplayText = $derived.by<string>(() => {
    const _rev = this.activeCueTextRev;
    void _rev;
    const target = this.isPlaying ? this.playbackCueObj : this.activeCueObj;
    return target?.text ?? '';
  });

  qcSummary = $derived.by<QcSummary>(() => {
    const _rev = this.qcRev;
    void _rev;
    return summarizeQc(this.cues, this.maxChars);
  });

  filteredIndices = $derived.by<number[]>(() => {
    const base = filterCueIndices(this.cues, this.debouncedSearchQuery);
    if (!this.qcFilterOnly) return base;
    const issueSet = this.qcSummary.issueIndexSet;
    return base.filter((idx) => issueSet.has(idx));
  });

  findReplaceStats = $derived.by<{ matches: number; cues: number; label: string }>(() => {
    const _rev = this.findStatsRev;
    void _rev;
    if (!this.findReplaceOpen || !this.debouncedFindText) {
      return { matches: 0, cues: 0, label: '' };
    }
    const { matches, cues } = computeFindReplaceStats(
      this.cues,
      this.debouncedFindText,
      this.findCaseSensitive,
      this.findWholeWord
    );
    const label = this.isEnglish
      ? `${matches} match${matches === 1 ? '' : 'es'} in ${cues} cue${cues === 1 ? '' : 's'}`
      : `${matches} مطابقة في ${cues} سطر`;
    return { matches, cues, label };
  });

  rangeShiftPreview = $derived.by<RangeShiftPreview>(() => {
    const _rev = this.cuesContentRev;
    void _rev;
    return computeRangeShiftPreview(this.cues, this.rangeFrom, this.rangeTo, this.rangeDelta);
  });

  canTranscribe = $derived.by<boolean>(() => {
    return Boolean(this.mediaPath) && !this.isTranscribing && !this.batchRunning;
  });

  isWorkspaceOpen = $derived.by<boolean>(() => {
    return Boolean(this.activeProject || this.mediaPath || this.cues.length > 0);
  });

  pendingBatchCount = $derived.by<number>(() => {
    return this.batchItems.filter((i) => i.status === 'pending' || i.status === 'running').length;
  });

  isUpdateBusy = $derived.by<boolean>(() => {
    return this.updatePhase === 'downloading' || this.updatePhase === 'installing';
  });

  // ===========================================================================
  // O(1) Cue Helpers
  // ===========================================================================

  private rebuildUidIndex(): void {
    this.uidToIndex.clear();
    const list = this.cues;
    for (let i = 0; i < list.length; i++) {
      this.uidToIndex.set(list[i].uid, i);
    }
  }

  findCueIndexByUid(uid: string | null | undefined): number {
    if (!uid) return -1;
    const idx = this.uidToIndex.get(uid);
    if (idx !== undefined && idx < this.cues.length && this.cues[idx].uid === uid) {
      return idx;
    }
    const found = this.cues.findIndex((c) => c.uid === uid);
    if (found !== -1) this.uidToIndex.set(uid, found);
    return found;
  }

  private setCuesArray(next: Cue[]): void {
    this.cues = next;
    this.rebuildUidIndex();
    this.cuesContentRev += 1;
    this.activeCueTextRev += 1;
    this.qcRev += 1;
    this.findStatsRev += 1;
    const idx = findActiveCueIndex(next, this.currentTime);
    this.syncSplitableCue(this.currentTime, idx);
  }

  private notifyCuesMutated(): void {
    this.cuesContentRev += 1;
    this.activeCueTextRev += 1;
    this.qcRev += 1;
    this.findStatsRev += 1;
    const idx = findActiveCueIndex(this.cues, this.currentTime);
    this.syncSplitableCue(this.currentTime, idx);
  }

  private scheduleQcRecompute(): void {
    if (this.qcDebounceTimer) clearTimeout(this.qcDebounceTimer);
    this.qcDebounceTimer = setTimeout(() => {
      this.qcDebounceTimer = null;
      this.qcRev += 1;
    }, 300);
  }

  findVisibleIndexForCue(cueIdx: number): number {
    if (cueIdx < 0 || cueIdx >= this.cues.length) return -1;
    if (!this.debouncedSearchQuery && !this.qcFilterOnly) {
      return cueIdx;
    }
    const list = this.filteredIndices;
    let lo = 0;
    let hi = list.length - 1;
    while (lo <= hi) {
      const mid = (lo + hi) >>> 1;
      const val = list[mid];
      if (val === cueIdx) return mid;
      if (val < cueIdx) lo = mid + 1;
      else hi = mid - 1;
    }
    return -1;
  }

  private setRawSrtProgrammatic(text: string): void {
    this.rawSrtText = text;
    this.rawSrtDirty = false;
    this.rawSrtRev += 1;
  }

  private syncUndoFlags(): void {
    this.canUndo = this.undoHistory.canUndo;
    this.canRedo = this.undoHistory.canRedo;
  }

  // ===========================================================================
  // Lifecycle & Initialization
  // ===========================================================================

  async init(): Promise<void> {
    try {
      this.isMaximized = await api.windowIsMaximized();
    } catch {
      // ignore outside desktop
    }
    this.appVersion = await getAppVersion();

    // 1. Load persisted DesktopConfig from SQLite
    await this.loadConfigFromDb();
    this.applyThemeClass();
    this.applyLanguageDir();

    // 2. Load dialects, models catalog, TTS catalog, projects, batch items, logs, telemetry in parallel
    const [dialects, catalog, ttsCatalog, projects, batchItems, batchRunning, logs, telemetry] =
      await Promise.all([
        api.getDialects(),
        api.listModels(),
        api.ttsGetCatalog().catch(() => null),
        api.listProjects(100),
        api.listBatchItems(),
        api.getBatchRunning(),
        api.getLogs(0, 250),
        api.getTelemetry(),
      ]);

    this.dialects = dialects;
    this.modelsCatalog = catalog;
    this.ttsCatalog = ttsCatalog;
    this.projects = projects;
    this.batchItems = batchItems;
    this.batchRunning = batchRunning;
    this.logs = logs;
    this.telemetry = telemetry;

    if (!this.customPrompt) {
      this.updatePromptForDialect(false);
    }

    // Ensure selected modelId exists in catalog (prefer downloaded model if current isn't)
    const curModel = catalog.models.find((m) => m.id === this.modelId);
    if (!curModel || (!curModel.downloaded && catalog.hasAnyWhisperModel)) {
      const firstDownloaded = catalog.models.find((m) => m.downloaded);
      if (firstDownloaded) {
        this.modelId = firstDownloaded.id;
      }
    }

    // Sync runtime Rust settings
    await Promise.all([
      api.setAutoUnloadMinutes(this.autoUnloadMinutes),
      api.setMinimizeToTray(this.minimizeToTray),
    ]);

    // 3. Subscribe to Tauri real-time events & native drag-drop
    const unLog = await api.onLogEntry((entry) => {
      const next = this.logs.length >= 1000 ? [...this.logs.slice(-999), entry] : [...this.logs, entry];
      this.logs = next;
    });
    const unBatch = await api.onBatchProgress((payload) => {
      this.batchRunning = payload.running;
      if (!payload.running) {
        this.batchStopping = false;
      }
      this.batchItems = payload.items;
    });
    const unProjects = await api.onProjectsChanged(() => {
      void this.refreshProjects();
    });
    const unDrop = await api.subscribeDragDrop({
      onEnter: () => {
        this.dragOver = true;
      },
      onLeave: () => {
        this.dragOver = false;
      },
      onDrop: (paths) => {
        void this.handleDroppedPaths(paths);
      },
    });
    const unClose = await api.onWindowCloseRequested(async () => {
      await this.flushActiveVersionToDb();
      await this.flushTtsProjectToDb();
    });

    this.unlisteners.push(unLog, unBatch, unProjects, unDrop, unClose);

    // 4. Poll lightweight process RSS telemetry every 4 seconds
    this.telemetryTimer = setInterval(() => {
      void this.refreshTelemetry();
    }, 4000);

    // 5. Start on the Recent Projects page so the user chooses to resume or create a new project
    this.currentView = 'projects';

    // 6. Quietly check for app updates shortly after startup
    if (this.autoCheckUpdates) {
      this.startupUpdateTimer = setTimeout(() => {
        this.startupUpdateTimer = null;
        void this.checkForUpdates({ silent: true });
      }, 3000);
    }
  }

  destroy(): void {
    this.stopPlaybackRaf();
    this.clearPendingSegmentSeek();
    if (this.telemetryTimer) clearInterval(this.telemetryTimer);
    if (this.scrubSeekTimer) {
      clearTimeout(this.scrubSeekTimer);
      this.scrubSeekTimer = null;
    }
    if (this.qcDebounceTimer) {
      clearTimeout(this.qcDebounceTimer);
      this.qcDebounceTimer = null;
    }
    if (this.activeCueTextTimer) {
      clearTimeout(this.activeCueTextTimer);
      this.activeCueTextTimer = null;
    }
    if (this.findStatsDebounceTimer) {
      clearTimeout(this.findStatsDebounceTimer);
      this.findStatsDebounceTimer = null;
    }
    if (this.startupUpdateTimer) {
      clearTimeout(this.startupUpdateTimer);
      this.startupUpdateTimer = null;
    }
    if (this.ttsAutoSaveTimer) {
      clearTimeout(this.ttsAutoSaveTimer);
      this.ttsAutoSaveTimer = null;
    }
    if (this.ttsAutoSaveFlashTimer) {
      clearTimeout(this.ttsAutoSaveFlashTimer);
      this.ttsAutoSaveFlashTimer = null;
    }
    if (this.pendingUpdateHandle) {
      void this.pendingUpdateHandle.close().catch(() => {});
      this.pendingUpdateHandle = null;
    }
    this.playbackFrameListeners.clear();
    for (const un of this.unlisteners) {
      try {
        un();
      } catch {
        // ignore
      }
    }
    this.unlisteners = [];
  }

  // ===========================================================================
  // Settings & Theme
  // ===========================================================================

  private async loadConfigFromDb(): Promise<void> {
    try {
      const raw = await api.getSetting(SETTINGS_KEY);
      if (!raw) return;
      const parsed = JSON.parse(raw) as Partial<DesktopConfig>;
      this.selectedDialect = parsed.selectedDialect ?? DEFAULT_DESKTOP_CONFIG.selectedDialect;
      this.modelId = parsed.modelId ?? DEFAULT_DESKTOP_CONFIG.modelId;
      this.speedPreset = parsed.speedPreset ?? DEFAULT_DESKTOP_CONFIG.speedPreset;
      this.customPrompt = parsed.customPrompt ?? '';
      this.customPromptsByDialect = parsed.customPromptsByDialect ?? {};
      this.extraKeywords = parsed.extraKeywords ?? '';
      this.maxChars = parsed.maxChars ?? DEFAULT_DESKTOP_CONFIG.maxChars;
      this.maxDuration = parsed.maxDuration ?? DEFAULT_DESKTOP_CONFIG.maxDuration;
      this.useRtlMark = parsed.useRtlMark ?? DEFAULT_DESKTOP_CONFIG.useRtlMark;
      this.isEnglish = parsed.isEnglish ?? DEFAULT_DESKTOP_CONFIG.isEnglish;
      this.isDark = parsed.isDark ?? DEFAULT_DESKTOP_CONFIG.isDark;
      this.playbackSpeed = parsed.playbackSpeed ?? DEFAULT_DESKTOP_CONFIG.playbackSpeed;
      this.activeTab = parsed.activeTab ?? DEFAULT_DESKTOP_CONFIG.activeTab;
      this.cpuThreads = parsed.cpuThreads ?? DEFAULT_DESKTOP_CONFIG.cpuThreads;
      this.useVad = parsed.useVad ?? DEFAULT_DESKTOP_CONFIG.useVad;
      this.enhanceBeforeTranscribe =
        parsed.enhanceBeforeTranscribe ?? DEFAULT_DESKTOP_CONFIG.enhanceBeforeTranscribe;
      if (parsed.enhanceParams && typeof parsed.enhanceParams === 'object') {
        this.enhanceParams = {
          hpfHz:
            typeof parsed.enhanceParams.hpfHz === 'number'
              ? parsed.enhanceParams.hpfHz
              : DEFAULT_ENHANCE_PARAMS.hpfHz,
          denoiseStrength:
            typeof parsed.enhanceParams.denoiseStrength === 'number'
              ? parsed.enhanceParams.denoiseStrength
              : DEFAULT_ENHANCE_PARAMS.denoiseStrength,
          targetLufs:
            typeof parsed.enhanceParams.targetLufs === 'number'
              ? parsed.enhanceParams.targetLufs
              : DEFAULT_ENHANCE_PARAMS.targetLufs,
          compressor:
            typeof parsed.enhanceParams.compressor === 'boolean'
              ? parsed.enhanceParams.compressor
              : DEFAULT_ENHANCE_PARAMS.compressor,
          adaptiveEq:
            typeof parsed.enhanceParams.adaptiveEq === 'boolean'
              ? parsed.enhanceParams.adaptiveEq
              : DEFAULT_ENHANCE_PARAMS.adaptiveEq,
          style:
            parsed.enhanceParams.style === 'warm' ||
            parsed.enhanceParams.style === 'balanced' ||
            parsed.enhanceParams.style === 'crisp'
              ? parsed.enhanceParams.style
              : DEFAULT_ENHANCE_PARAMS.style,
        };
      }
      if (parsed.ttsSettings && typeof parsed.ttsSettings === 'object') {
        const loadedEngine =
          typeof parsed.ttsSettings.engineId === 'string' && parsed.ttsSettings.engineId
            ? parsed.ttsSettings.engineId
            : parsed.ttsSettings.voiceId?.startsWith('st3_')
              ? 'supertonic'
              : parsed.ttsSettings.voiceId?.startsWith('berrah_')
                ? 'berrah'
                : DEFAULT_TTS_SETTINGS.engineId;
        this.ttsSettings = {
          engineId: loadedEngine,
          voiceId:
            typeof parsed.ttsSettings.voiceId === 'string' && parsed.ttsSettings.voiceId
              ? parsed.ttsSettings.voiceId
              : DEFAULT_TTS_SETTINGS.voiceId,
          language:
            typeof parsed.ttsSettings.language === 'string' && parsed.ttsSettings.language
              ? parsed.ttsSettings.language
              : DEFAULT_TTS_SETTINGS.language,
          speed:
            typeof parsed.ttsSettings.speed === 'number'
              ? parsed.ttsSettings.speed
              : DEFAULT_TTS_SETTINGS.speed,
          pitchSemitones:
            typeof parsed.ttsSettings.pitchSemitones === 'number'
              ? parsed.ttsSettings.pitchSemitones
              : DEFAULT_TTS_SETTINGS.pitchSemitones,
          noiseScale:
            typeof parsed.ttsSettings.noiseScale === 'number'
              ? parsed.ttsSettings.noiseScale
              : DEFAULT_TTS_SETTINGS.noiseScale,
          qualitySteps:
            typeof parsed.ttsSettings.qualitySteps === 'number'
              ? parsed.ttsSettings.qualitySteps
              : DEFAULT_TTS_SETTINGS.qualitySteps,
          sentenceSilence:
            typeof parsed.ttsSettings.sentenceSilence === 'number'
              ? parsed.ttsSettings.sentenceSilence
              : DEFAULT_TTS_SETTINGS.sentenceSilence,
          applyEnhance:
            typeof parsed.ttsSettings.applyEnhance === 'boolean'
              ? parsed.ttsSettings.applyEnhance
              : DEFAULT_TTS_SETTINGS.applyEnhance,
        };
      }
      this.autoUnloadMinutes = parsed.autoUnloadMinutes ?? DEFAULT_DESKTOP_CONFIG.autoUnloadMinutes;
      this.autoExportBatchSrt = parsed.autoExportBatchSrt ?? DEFAULT_DESKTOP_CONFIG.autoExportBatchSrt;
      this.minimizeToTray = parsed.minimizeToTray ?? DEFAULT_DESKTOP_CONFIG.minimizeToTray;
      this.notifyOnComplete = parsed.notifyOnComplete ?? DEFAULT_DESKTOP_CONFIG.notifyOnComplete;
      this.autoCheckUpdates = parsed.autoCheckUpdates ?? DEFAULT_DESKTOP_CONFIG.autoCheckUpdates;
    } catch (e) {
      console.error('Failed to load desktop settings:', e);
    }
  }

  persistConfig(): void {
    const cfg: DesktopConfig = {
      selectedDialect: this.selectedDialect,
      modelId: this.modelId,
      speedPreset: this.speedPreset,
      customPrompt: this.customPrompt,
      customPromptsByDialect: this.customPromptsByDialect,
      extraKeywords: this.extraKeywords,
      maxChars: this.maxChars,
      maxDuration: this.maxDuration,
      useRtlMark: this.useRtlMark,
      isEnglish: this.isEnglish,
      isDark: this.isDark,
      playbackSpeed: this.playbackSpeed,
      activeTab: this.activeTab,
      cpuThreads: this.cpuThreads,
      useVad: this.useVad,
      enhanceBeforeTranscribe: this.enhanceBeforeTranscribe,
      enhanceParams: { ...this.enhanceParams },
      ttsSettings: { ...this.ttsSettings },
      autoUnloadMinutes: this.autoUnloadMinutes,
      autoExportBatchSrt: this.autoExportBatchSrt,
      minimizeToTray: this.minimizeToTray,
      notifyOnComplete: this.notifyOnComplete,
      autoCheckUpdates: this.autoCheckUpdates,
    };
    void api.setSetting(SETTINGS_KEY, JSON.stringify(cfg));
  }

  private applyThemeClass(): void {
    if (typeof document === 'undefined') return;
    document.documentElement.classList.toggle('dark', this.isDark);
  }

  private applyLanguageDir(): void {
    if (typeof document === 'undefined') return;
    document.documentElement.lang = this.isEnglish ? 'en' : 'ar';
    document.documentElement.dir = this.isEnglish ? 'ltr' : 'rtl';
  }

  toggleTheme(): void {
    this.isDark = !this.isDark;
    this.applyThemeClass();
    this.persistConfig();
  }

  toggleLanguage(): void {
    this.isEnglish = !this.isEnglish;
    this.applyLanguageDir();
    this.persistConfig();
  }

  selectDialect(id: string): void {
    this.selectedDialect = id;
    this.updatePromptForDialect(false);
    this.persistConfig();
  }

  setCustomPrompt(val: string): void {
    this.customPrompt = val;
    if (this.selectedDialect) {
      this.customPromptsByDialect[this.selectedDialect] = val;
    }
    this.persistConfig();
  }

  updatePromptForDialect(forceDefault = false): void {
    if (!forceDefault && this.customPromptsByDialect[this.selectedDialect]) {
      this.customPrompt = this.customPromptsByDialect[this.selectedDialect];
      return;
    }
    const d = this.dialects.find((x) => x.id === this.selectedDialect);
    if (d) {
      this.customPrompt = d.initial_prompt || '';
    }
  }

  resetPromptToDialectDefault(): void {
    delete this.customPromptsByDialect[this.selectedDialect];
    this.updatePromptForDialect(true);
    this.persistConfig();
  }

  setAutoUnload(minutes: number): void {
    this.autoUnloadMinutes = minutes;
    void api.setAutoUnloadMinutes(minutes);
    this.persistConfig();
  }

  setMinimizeToTraySetting(enabled: boolean): void {
    this.minimizeToTray = enabled;
    void api.setMinimizeToTray(enabled);
    this.persistConfig();
  }

  resetConfigToDefaults(): void {
    this.selectedDialect = DEFAULT_DESKTOP_CONFIG.selectedDialect;
    this.speedPreset = DEFAULT_DESKTOP_CONFIG.speedPreset;
    this.customPromptsByDialect = {};
    this.extraKeywords = '';
    this.maxChars = DEFAULT_DESKTOP_CONFIG.maxChars;
    this.maxDuration = DEFAULT_DESKTOP_CONFIG.maxDuration;
    this.useRtlMark = DEFAULT_DESKTOP_CONFIG.useRtlMark;
    this.playbackSpeed = 1.0;
    this.cpuThreads = Math.min(4, this.telemetry.physical_cores || 4);
    this.useVad = true;
    this.enhanceBeforeTranscribe = DEFAULT_DESKTOP_CONFIG.enhanceBeforeTranscribe;
    this.enhanceParams = { ...DEFAULT_ENHANCE_PARAMS };
    this.ttsSettings = { ...DEFAULT_TTS_SETTINGS };
    this.autoUnloadMinutes = 5;
    this.autoCheckUpdates = DEFAULT_DESKTOP_CONFIG.autoCheckUpdates;
    if (this.mediaElement) this.mediaElement.playbackRate = 1.0;
    this.updatePromptForDialect(true);
    void api.setAutoUnloadMinutes(5);
    this.persistConfig();
    this.pushToast('info', this.isEnglish ? 'Settings reset to defaults' : 'تم استعادة الإعدادات الافتراضية');
  }

  setEnhanceBeforeTranscribe(enabled: boolean): void {
    this.enhanceBeforeTranscribe = enabled;
    this.persistConfig();
  }

  updateEnhanceParams(patch: Partial<EnhanceParams>): void {
    this.enhanceParams = { ...this.enhanceParams, ...patch };
    this.persistConfig();
  }

  resetEnhanceParams(): void {
    this.enhanceParams = { ...DEFAULT_ENHANCE_PARAMS };
    this.persistConfig();
  }

  async exportEnhancedAudioFile(customSourcePath?: string): Promise<EnhanceExportResult | null> {
    if (this.isExportingEnhancedAudio) return null;

    let srcPath = customSourcePath || this.mediaPath;
    if (!srcPath) {
      const picked = await api.pickMediaFiles(false);
      if (picked.length === 0) return null;
      srcPath = picked[0];
    }

    const defaultOut = `${srcPath.replace(/\.[^/.]+$/, '')}_enhanced.wav`;
    const outputPath = await api.pickWavSavePath(defaultOut);
    if (!outputPath) return null;

    this.isExportingEnhancedAudio = true;
    this.enhanceExportError = null;
    try {
      const result = await api.exportEnhancedAudio({
        filePath: srcPath,
        outputPath,
        params: { ...this.enhanceParams },
      });
      this.lastEnhanceResult = result;
      this.pushToast(
        'success',
        this.isEnglish ? 'Enhanced WAV exported' : 'تم تصدير الصوت المحسّن (WAV)',
        {
          detail: `${result.inputLufs.toFixed(1)} → ${result.outputLufs.toFixed(1)} LUFS · ${result.peakDb.toFixed(1)} dBFS (${result.elapsedMs} ms)`,
          actionLabel: this.isEnglish ? 'Reveal' : 'فتح المجلد',
          onAction: () => void api.revealInFileManager(result.outputPath),
          durationMs: 6500,
        }
      );
      return result;
    } catch (e) {
      const msg = String(e);
      this.enhanceExportError = msg;
      this.pushToast(
        'error',
        this.isEnglish ? 'Audio enhancement failed' : 'فشل تحسين وتصدير الصوت',
        { detail: msg }
      );
      return null;
    } finally {
      this.isExportingEnhancedAudio = false;
    }
  }

  // ===========================================================================
  // Offline Piper Neural TTS Studio
  // ===========================================================================

  async refreshTtsCatalog(): Promise<void> {
    try {
      this.ttsCatalog = await api.ttsGetCatalog();
      // Ensure selected voice belongs to the currently active engine
      const engVoices = this.ttsCatalog.voices.filter(
        (v) => v.engineId === this.ttsSettings.engineId
      );
      if (engVoices.length > 0 && !engVoices.some((v) => v.id === this.ttsSettings.voiceId)) {
        const preferred = engVoices.find((v) => v.downloaded) ?? engVoices[0];
        this.ttsSettings = { ...this.ttsSettings, voiceId: preferred.id };
        this.persistConfig();
      }
    } catch (e) {
      console.error('Failed to refresh TTS catalog:', e);
    }
  }

  selectTtsEngine(engineId: string): void {
    const eng = this.ttsCatalog?.engines.find((e) => e.id === engineId);
    const engVoices = this.ttsCatalog?.voices.filter((v) => v.engineId === engineId) ?? [];
    const nextVoice =
      engVoices.find((v) => v.downloaded)?.id ??
      engVoices[0]?.id ??
      (engineId === 'supertonic'
        ? 'st3_M1'
        : engineId === 'berrah'
          ? 'berrah_default'
          : engineId === 'chatterbox'
            ? 'cb_default'
            : engineId === 'kokoro'
              ? 'kokoro_af_heart'
              : engineId === 'pocket'
                ? 'pocket_default'
                : engineId === 'qwen3'
                  ? 'qwen3_ryan'
                  : engineId === 'orpheus'
                    ? 'orpheus_tara'
                    : engineId === 'neutts'
                      ? 'neutts_emily'
                      : 'ar_JO-kareem-medium');
    let nextLanguage = this.ttsSettings.language;
    if (eng && eng.languages.length > 0 && !eng.languages.includes(nextLanguage)) {
      nextLanguage = eng.languages.includes('ar')
        ? 'ar'
        : eng.languages.includes('en')
          ? 'en'
          : eng.languages[0];
    }
    const nextQualitySteps =
      engineId === 'berrah' && this.ttsSettings.qualitySteps === DEFAULT_TTS_SETTINGS.qualitySteps
        ? 10
        : this.ttsSettings.qualitySteps;
    const berrahTones = new Set(['neutral', 'quiet', 'loud', 'high-pitched', 'low-pitched']);
    const neuttsEmotions = new Set([
      'neutral',
      'happy',
      'sad',
      'angry',
      'surprised',
      'fearful',
      'disgusted',
    ]);
    const currentEmotion = this.ttsSettings.emotion ?? 'neutral';
    const nextEmotion =
      engineId === 'berrah' && !berrahTones.has(currentEmotion)
        ? 'neutral'
        : engineId === 'neutts' && !neuttsEmotions.has(currentEmotion)
          ? 'neutral'
          : currentEmotion;
    this.ttsSettings = {
      ...this.ttsSettings,
      engineId,
      voiceId: nextVoice,
      language: nextLanguage,
      qualitySteps: nextQualitySteps,
      emotion: nextEmotion,
    };
    this.ttsError = null;
    this.persistConfig();
    if (this.activeTtsProject) {
      this.scheduleTtsProjectAutoSave();
    }
  }

  async pickTtsReferenceAudio(): Promise<void> {
    const picked = await api.pickMediaFiles(false);
    if (picked.length > 0) {
      this.updateTtsSettings({ referenceAudioPath: picked[0] });
    }
  }

  async installTtsEngine(engineId: string): Promise<void> {
    const progressKey = engineId === 'piper' ? 'piper-runtime' : engineId;
    if (this.ttsDownloadProgress[progressKey]) return;
    this.ttsError = null;
    try {
      await api.ttsInstallEngine(engineId, (ev) => {
        this.ttsDownloadProgress = { ...this.ttsDownloadProgress, [ev.itemId]: ev };
      });
      await this.refreshTtsCatalog();
      const label =
        engineId === 'supertonic'
          ? 'Supertonic 3'
          : engineId === 'berrah'
            ? 'Berrah (Darija)'
            : engineId === 'chatterbox'
              ? 'Chatterbox Multilingual'
              : engineId === 'kokoro'
                ? 'Kokoro-82M'
                : engineId === 'pocket'
                  ? 'Kyutai Pocket TTS'
                  : engineId === 'qwen3'
                    ? 'Qwen3-TTS 0.6B'
                    : engineId === 'orpheus'
                      ? 'Orpheus 3B'
                      : engineId === 'neutts'
                        ? 'NeuTTS-2E'
                        : engineId;
      this.pushToast(
        'success',
        this.isEnglish ? `${label} engine installed` : `تم تثبيت محرك ${label} بنجاح`
      );
    } catch (e) {
      const msg = String(e);
      if (msg !== 'cancelled') {
        this.ttsError = msg;
        this.pushToast(
          'error',
          this.isEnglish ? 'Engine install failed' : 'فشل تثبيت المحرك الصوتي',
          { detail: msg }
        );
      }
    } finally {
      const next = { ...this.ttsDownloadProgress };
      delete next[progressKey];
      delete next[engineId];
      this.ttsDownloadProgress = next;
      const nextCancel = { ...this.ttsCancelling };
      delete nextCancel[progressKey];
      delete nextCancel[engineId];
      this.ttsCancelling = nextCancel;
    }
  }

  async deleteTtsEngine(engineId: string): Promise<void> {
    try {
      await api.ttsDeleteEngine(engineId);
      await this.refreshTtsCatalog();
      this.pushToast(
        'info',
        this.isEnglish ? 'Engine files removed from disk' : 'تم حذف ملفات المحرك من القرص'
      );
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Could not remove engine' : 'تعذر حذف المحرك', {
        detail: String(e),
      });
    }
  }

  updateTtsSettings(patch: Partial<TtsSettings>): void {
    this.ttsSettings = { ...this.ttsSettings, ...patch };
    this.persistConfig();
    if (this.activeTtsProject) {
      this.scheduleTtsProjectAutoSave();
    }
  }

  resetTtsSettings(): void {
    const keepEngine = this.ttsSettings.engineId;
    const keepVoice = this.ttsSettings.voiceId;
    const keepLang = this.ttsSettings.language;
    this.ttsSettings = {
      ...DEFAULT_TTS_SETTINGS,
      engineId: keepEngine,
      voiceId: keepVoice,
      language: keepLang,
    };
    this.persistConfig();
    if (this.activeTtsProject) {
      this.scheduleTtsProjectAutoSave();
    }
  }

  setTtsText(next: string): void {
    this.ttsText = next;
    if (this.activeTtsProject) {
      this.scheduleTtsProjectAutoSave();
    }
  }

  private buildTtsPayload(lastPreviewPath?: string | null): TtsProjectPayload {
    return {
      text: this.ttsText,
      engineId: this.ttsSettings.engineId,
      voiceId: this.ttsSettings.voiceId,
      language: this.ttsSettings.language,
      speed: this.ttsSettings.speed,
      pitchSemitones: this.ttsSettings.pitchSemitones,
      noiseScale: this.ttsSettings.noiseScale,
      qualitySteps: this.ttsSettings.qualitySteps,
      sentenceSilence: this.ttsSettings.sentenceSilence,
      applyEnhance: this.ttsSettings.applyEnhance,
      referenceAudioPath: this.ttsSettings.referenceAudioPath ?? null,
      emotion: this.ttsSettings.emotion ?? 'neutral',
      lastPreviewPath:
        lastPreviewPath !== undefined
          ? lastPreviewPath
          : (this.ttsPreviewResult?.outputPath ??
            this.activeTtsProject?.ttsPayload?.lastPreviewPath ??
            null),
    };
  }

  private deriveTtsTitle(): string {
    const clean = this.ttsText.trim().replace(/\s+/g, ' ');
    if (clean.length > 0) {
      return clean.length > 38 ? `${clean.slice(0, 38)}…` : clean;
    }
    return this.isEnglish ? 'Untitled Voiceover' : 'مشروع تعليق صوتي جديد';
  }

  private scheduleTtsProjectAutoSave(): void {
    if (!this.activeTtsProject) return;
    if (this.ttsAutoSaveTimer) clearTimeout(this.ttsAutoSaveTimer);
    this.ttsAutoSaveTimer = setTimeout(() => {
      this.ttsAutoSaveTimer = null;
      void this.flushTtsProjectToDb();
    }, 500);
  }

  async flushTtsProjectToDb(durationSecs: number | null = null): Promise<void> {
    if (this.ttsAutoSaveTimer) {
      clearTimeout(this.ttsAutoSaveTimer);
      this.ttsAutoSaveTimer = null;
    }
    const prj = this.activeTtsProject;
    if (!prj) return;
    const payload = this.buildTtsPayload();
    try {
      await api.saveTtsProject({
        projectId: prj.id,
        title: prj.title,
        payload,
        durationSecs,
      });
      const updatedProject: ProjectMeta = {
        ...prj,
        mediaFilename: payload.voiceId,
        modelId: payload.voiceId,
        mediaDuration: durationSecs ?? prj.mediaDuration,
        ttsPayload: payload,
        updatedAt: Date.now(),
      };
      this.activeTtsProject = updatedProject;
      this.projects = [
        updatedProject,
        ...this.projects.filter((p) => p.id !== updatedProject.id),
      ];
      this.ttsAutoSaveFlash = true;
      if (this.ttsAutoSaveFlashTimer) clearTimeout(this.ttsAutoSaveFlashTimer);
      this.ttsAutoSaveFlashTimer = setTimeout(() => {
        this.ttsAutoSaveFlash = false;
      }, 900);
    } catch (e) {
      console.error('Failed to auto-save TTS project:', e);
    }
  }

  private async ensureActiveTtsProject(): Promise<ProjectMeta> {
    if (this.activeTtsProject) return this.activeTtsProject;
    const payload = this.buildTtsPayload();
    const created = await api.createTtsProject({
      title: this.deriveTtsTitle(),
      payload,
    });
    this.activeTtsProject = created;
    await this.refreshProjects();
    return created;
  }

  async openTtsStudio(): Promise<void> {
    this.stopPlayback();
    await this.flushActiveVersionToDb();
    this.currentView = 'tts';
    if (!this.ttsCatalog) {
      void this.refreshTtsCatalog();
    }
  }

  async createNewTtsProject(): Promise<void> {
    this.stopPlayback();
    await this.flushActiveVersionToDb();
    await this.flushTtsProjectToDb();
    this.ttsText = '';
    this.ttsPreviewResult = null;
    this.ttsVersions = [];
    this.activeTtsVersionId = null;
    this.ttsError = null;
    const payload = this.buildTtsPayload(null);
    const title = this.isEnglish ? 'Untitled Voiceover' : 'مشروع تعليق صوتي جديد';
    const created = await api.createTtsProject({ title, payload });
    this.activeTtsProject = created;
    this.currentView = 'tts';
    if (!this.ttsCatalog) {
      void this.refreshTtsCatalog();
    }
    await this.refreshProjects();
  }

  async renameActiveTtsProject(nextTitle: string): Promise<void> {
    const prj = this.activeTtsProject;
    const trimmed = nextTitle.trim();
    if (!prj || !trimmed || trimmed === prj.title) return;
    await this.renameProjectById(prj.id, trimmed);
  }

  async installTtsRuntime(): Promise<void> {
    const itemId = 'piper-runtime';
    if (this.ttsDownloadProgress[itemId]) return;
    this.ttsError = null;
    try {
      await api.ttsInstallRuntime((ev) => {
        this.ttsDownloadProgress = { ...this.ttsDownloadProgress, [itemId]: ev };
      });
      await this.refreshTtsCatalog();
      this.pushToast(
        'success',
        this.isEnglish ? 'Piper TTS runtime installed' : 'تم تثبيت محرك Piper الصوتي بنجاح'
      );
    } catch (e) {
      const msg = String(e);
      if (msg !== 'cancelled') {
        this.ttsError = msg;
        this.pushToast(
          'error',
          this.isEnglish ? 'Piper runtime install failed' : 'فشل تثبيت محرك Piper',
          { detail: msg }
        );
      }
    } finally {
      const next = { ...this.ttsDownloadProgress };
      delete next[itemId];
      this.ttsDownloadProgress = next;
      const nextCancel = { ...this.ttsCancelling };
      delete nextCancel[itemId];
      this.ttsCancelling = nextCancel;
    }
  }

  async downloadTtsVoice(voiceId: string): Promise<void> {
    if (this.ttsDownloadProgress[voiceId]) return;
    this.ttsError = null;
    try {
      await api.ttsDownloadVoice(voiceId, (ev) => {
        this.ttsDownloadProgress = { ...this.ttsDownloadProgress, [voiceId]: ev };
      });
      await this.refreshTtsCatalog();
      this.ttsSettings = { ...this.ttsSettings, voiceId };
      this.persistConfig();
      this.pushToast(
        'success',
        this.isEnglish ? 'Voice model downloaded' : 'تم تحميل الصوت المحلي بنجاح'
      );
    } catch (e) {
      const msg = String(e);
      if (msg !== 'cancelled') {
        this.ttsError = msg;
        this.pushToast(
          'error',
          this.isEnglish ? 'Voice download failed' : 'فشل تحميل الصوت',
          { detail: msg }
        );
      }
    } finally {
      const next = { ...this.ttsDownloadProgress };
      delete next[voiceId];
      this.ttsDownloadProgress = next;
      const nextCancel = { ...this.ttsCancelling };
      delete nextCancel[voiceId];
      this.ttsCancelling = nextCancel;
    }
  }

  async cancelTtsDownload(itemId: string): Promise<void> {
    this.ttsCancelling = { ...this.ttsCancelling, [itemId]: true };
    await api.ttsCancelDownload(itemId);
  }

  async deleteTtsVoice(voiceId: string): Promise<void> {
    try {
      await api.ttsDeleteVoice(voiceId);
      await this.refreshTtsCatalog();
      this.pushToast(
        'info',
        this.isEnglish ? 'Voice removed from disk' : 'تم حذف ملفات الصوت من القرص'
      );
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Failed to delete voice' : 'تعذر حذف الصوت', {
        detail: String(e),
      });
    }
  }

  private buildTtsOptions() {
    return {
      text: this.ttsText.trim(),
      engineId: this.ttsSettings.engineId,
      voiceId: this.ttsSettings.voiceId,
      language: this.ttsSettings.language,
      speed: this.ttsSettings.speed,
      pitchSemitones: this.ttsSettings.pitchSemitones,
      noiseScale: this.ttsSettings.noiseScale,
      qualitySteps: this.ttsSettings.qualitySteps,
      sentenceSilence: this.ttsSettings.sentenceSilence,
      referenceAudioPath: this.ttsSettings.referenceAudioPath ?? null,
      emotion: this.ttsSettings.emotion ?? 'neutral',
      enhance: this.ttsSettings.applyEnhance ? { ...this.enhanceParams } : null,
    };
  }

  async generateTtsPreview(): Promise<TtsSynthesizeResult | null> {
    if (this.ttsSynthesizing || this.ttsExporting) return null;
    if (!this.ttsText.trim()) {
      this.ttsError = this.isEnglish
        ? 'Enter some text to generate speech.'
        : 'يرجى كتابة نص لتوليد الصوت.';
      return null;
    }
    this.ttsSynthesizing = true;
    this.ttsError = null;
    try {
      const prj = await this.ensureActiveTtsProject();
      const res = await api.ttsSynthesizePreview(this.buildTtsOptions(), prj.id, null);
      this.ttsPreviewResult = res;
      if (res.version) {
        this.ttsVersions = [
          res.version,
          ...this.ttsVersions.filter((v) => v.id !== res.version!.id),
        ];
        this.activeTtsVersionId = res.version.id;
      }
      await this.flushTtsProjectToDb(res.durationSecs);
      return res;
    } catch (e) {
      const msg = String(e);
      this.ttsError = msg;
      this.pushToast('error', this.isEnglish ? 'Voice synthesis failed' : 'فشل توليد الصوت', {
        detail: msg,
      });
      return null;
    } finally {
      this.ttsSynthesizing = false;
    }
  }

  async exportTtsAudio(): Promise<TtsSynthesizeResult | null> {
    if (this.ttsSynthesizing || this.ttsExporting) return null;
    if (!this.ttsText.trim()) {
      this.ttsError = this.isEnglish
        ? 'Enter some text before exporting.'
        : 'يرجى كتابة نص قبل التصدير.';
      return null;
    }
    const prj = await this.ensureActiveTtsProject();
    const safeStem = prj.title.replace(/[\\/:*?"<>|]/g, '_').trim() || 'voiceover';
    const defaultName = `${safeStem}.wav`;
    const outputPath = await api.pickWavSavePath(defaultName);
    if (!outputPath) return null;

    this.ttsExporting = true;
    this.ttsError = null;
    try {
      const res = await api.ttsExportAudio(this.buildTtsOptions(), outputPath, prj.id);
      if (res.exportRecord && this.activeTtsProject?.id === prj.id) {
        const filtered = this.activeTtsProject.exports.filter((e) => e.id !== res.exportRecord!.id);
        this.activeTtsProject = {
          ...this.activeTtsProject,
          exports: [res.exportRecord, ...filtered],
        };
      }
      await this.flushTtsProjectToDb(res.durationSecs);
      this.pushToast(
        'success',
        this.isEnglish ? 'Voiceover WAV exported' : 'تم تصدير التعليق الصوتي (WAV)',
        {
          detail: `${res.durationSecs.toFixed(1)}s · ${(res.sampleRate / 1000).toFixed(1)} kHz (${res.elapsedMs} ms)`,
          actionLabel: this.isEnglish ? 'Reveal' : 'فتح المجلد',
          onAction: () => void api.revealInFileManager(res.outputPath),
          durationMs: 6500,
        }
      );
      return res;
    } catch (e) {
      const msg = String(e);
      this.ttsError = msg;
      this.pushToast('error', this.isEnglish ? 'Voiceover export failed' : 'فشل تصدير التعليق الصوتي', {
        detail: msg,
      });
      return null;
    } finally {
      this.ttsExporting = false;
    }
  }

  private applyTtsVersionPreview(ver: TtsAudioVersion): void {
    this.activeTtsVersionId = ver.id;
    if (ver.existsOnDisk && ver.mediaUrl) {
      this.ttsPreviewResult = {
        outputPath: ver.audioPath,
        mediaUrl: ver.mediaUrl,
        sampleRate: ver.sampleRate,
        channels: ver.channels,
        durationSecs: ver.durationSecs,
        elapsedMs: ver.elapsedMs,
        enhanced: ver.enhanced,
        version: ver,
      };
    } else {
      this.ttsPreviewResult = null;
    }
  }

  async selectTtsVersion(versionId: string): Promise<void> {
    const ver = this.ttsVersions.find((v) => v.id === versionId);
    if (!ver) return;
    this.applyTtsVersionPreview(ver);
    if (this.activeTtsProject) {
      try {
        await api.setActiveTtsVersion(this.activeTtsProject.id, ver.id);
      } catch (e) {
        console.error('Failed to persist active TTS version:', e);
      }
    }
  }

  async restoreTtsVersionSnapshot(versionId: string): Promise<void> {
    const ver = this.ttsVersions.find((v) => v.id === versionId);
    if (!ver) return;
    const p = ver.payload;
    const inferredEngine =
      p.engineId ||
      (p.voiceId?.startsWith('st3_')
        ? 'supertonic'
        : p.voiceId?.startsWith('berrah_')
          ? 'berrah'
          : p.voiceId?.startsWith('cb_')
            ? 'chatterbox'
            : p.voiceId?.startsWith('kokoro_')
              ? 'kokoro'
              : p.voiceId?.startsWith('pocket_')
                ? 'pocket'
                : p.voiceId?.startsWith('qwen3_')
                  ? 'qwen3'
                  : p.voiceId?.startsWith('orpheus_')
                    ? 'orpheus'
                    : p.voiceId?.startsWith('neutts_')
                      ? 'neutts'
                      : 'piper');
    this.ttsText = p.text;
    this.ttsSettings = {
      engineId: inferredEngine,
      voiceId: p.voiceId || this.ttsSettings.voiceId,
      language: p.language || DEFAULT_TTS_SETTINGS.language,
      speed: typeof p.speed === 'number' ? p.speed : DEFAULT_TTS_SETTINGS.speed,
      pitchSemitones:
        typeof p.pitchSemitones === 'number'
          ? p.pitchSemitones
          : DEFAULT_TTS_SETTINGS.pitchSemitones,
      noiseScale: typeof p.noiseScale === 'number' ? p.noiseScale : DEFAULT_TTS_SETTINGS.noiseScale,
      qualitySteps:
        typeof p.qualitySteps === 'number' ? p.qualitySteps : DEFAULT_TTS_SETTINGS.qualitySteps,
      sentenceSilence:
        typeof p.sentenceSilence === 'number'
          ? p.sentenceSilence
          : DEFAULT_TTS_SETTINGS.sentenceSilence,
      applyEnhance:
        typeof p.applyEnhance === 'boolean' ? p.applyEnhance : DEFAULT_TTS_SETTINGS.applyEnhance,
      referenceAudioPath: p.referenceAudioPath ?? null,
      emotion: p.emotion ?? 'neutral',
    };
    this.applyTtsVersionPreview(ver);
    this.persistConfig();
    if (this.activeTtsProject) {
      await api.setActiveTtsVersion(this.activeTtsProject.id, ver.id).catch(() => {});
      await this.flushTtsProjectToDb(ver.durationSecs);
    }
    this.pushToast(
      'info',
      this.isEnglish ? `Restored v${ver.versionNumber} script & voice settings` : `تمت استعادة نص وإعدادات النسخة v${ver.versionNumber}`
    );
  }

  async renameTtsVersion(versionId: string, label: string, notes?: string): Promise<void> {
    const trimmed = label.trim();
    if (!trimmed) return;
    try {
      await api.renameTtsVersion(versionId, trimmed, notes ?? null);
      this.ttsVersions = this.ttsVersions.map((v) =>
        v.id === versionId ? { ...v, label: trimmed, notes: notes ?? v.notes } : v
      );
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Rename failed' : 'فشلت إعادة التسمية', {
        detail: String(e),
      });
    }
  }

  async togglePinTtsVersion(versionId: string): Promise<void> {
    const ver = this.ttsVersions.find((v) => v.id === versionId);
    if (!ver) return;
    const nextPinned = !ver.pinned;
    try {
      await api.togglePinTtsVersion(versionId, nextPinned);
      this.ttsVersions = this.ttsVersions.map((v) =>
        v.id === versionId ? { ...v, pinned: nextPinned } : v
      );
    } catch (e) {
      console.error('Failed to toggle pin:', e);
    }
  }

  async deleteTtsVersion(versionId: string): Promise<void> {
    const prj = this.activeTtsProject;
    if (!prj) return;
    try {
      const nextActiveId = await api.deleteTtsVersion(prj.id, versionId);
      this.ttsVersions = this.ttsVersions.filter((v) => v.id !== versionId);
      if (this.activeTtsVersionId === versionId) {
        const nextVer =
          (nextActiveId && this.ttsVersions.find((v) => v.id === nextActiveId)) ||
          this.ttsVersions[0] ||
          null;
        if (nextVer) {
          this.applyTtsVersionPreview(nextVer);
        } else {
          this.activeTtsVersionId = null;
          this.ttsPreviewResult = null;
        }
      }
      this.pushToast(
        'info',
        this.isEnglish ? 'Audio version deleted' : 'تم حذف الإصدار الصوتي'
      );
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Delete failed' : 'فشل حذف الإصدار', {
        detail: String(e),
      });
    }
  }

  async exportTtsVersion(versionId: string): Promise<void> {
    const ver = this.ttsVersions.find((v) => v.id === versionId);
    if (!ver || !this.activeTtsProject) return;
    const safeStem =
      `${this.activeTtsProject.title}_v${ver.versionNumber}`.replace(/[\\/:*?"<>|]/g, '_').trim() ||
      `voiceover_v${ver.versionNumber}`;
    const outputPath = await api.pickWavSavePath(`${safeStem}.wav`);
    if (!outputPath) return;
    try {
      const rec = await api.exportTtsVersionFile(ver.id, outputPath, this.activeTtsProject.id);
      const filtered = this.activeTtsProject.exports.filter((e) => e.id !== rec.id);
      this.activeTtsProject = {
        ...this.activeTtsProject,
        exports: [rec, ...filtered],
      };
      this.pushToast(
        'success',
        this.isEnglish
          ? `Exported take v${ver.versionNumber} WAV`
          : `تم تصدير النسخة v${ver.versionNumber} (WAV)`,
        {
          actionLabel: this.isEnglish ? 'Reveal' : 'فتح المجلد',
          onAction: () => void api.revealInFileManager(rec.filePath),
          durationMs: 6500,
        }
      );
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Export failed' : 'فشل تصدير النسخة', {
        detail: String(e),
      });
    }
  }

  // ===========================================================================
  // Toasts
  // ===========================================================================

  pushToast(
    kind: ToastItem['kind'],
    title: string,
    opts: { detail?: string; actionLabel?: string; onAction?: () => void; durationMs?: number } = {}
  ): void {
    const id = `t_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`;
    const toast: ToastItem = {
      id,
      kind,
      title,
      detail: opts.detail,
      actionLabel: opts.actionLabel,
      onAction: opts.onAction,
    };
    this.toasts = [...this.toasts.slice(-4), toast];
    const ms = opts.durationMs ?? (kind === 'error' ? 7000 : 4200);
    if (ms > 0) {
      const timer = setTimeout(() => this.dismissToast(id), ms);
      this.toastTimers.set(id, timer);
    }
  }

  dismissToast(id: string): void {
    const t = this.toastTimers.get(id);
    if (t) {
      clearTimeout(t);
      this.toastTimers.delete(id);
    }
    this.toasts = this.toasts.filter((x) => x.id !== id);
  }

  // ===========================================================================
  // Frameless Window Controls
  // ===========================================================================

  async minimizeWindow(): Promise<void> {
    await api.windowMinimize();
  }

  async toggleMaximizeWindow(): Promise<void> {
    this.isMaximized = await api.windowToggleMaximize();
  }

  async closeWindow(): Promise<void> {
    await this.flushActiveVersionToDb();
    await this.flushTtsProjectToDb();
    await api.windowClose();
  }

  // ===========================================================================
  // Models & RAM Telemetry
  // ===========================================================================

  async refreshModels(): Promise<void> {
    this.modelsCatalog = await api.listModels();
    await this.refreshTelemetry();
  }

  async refreshTelemetry(): Promise<void> {
    try {
      this.telemetry = await api.getTelemetry();
    } catch {
      // ignore
    }
  }

  async downloadModel(modelId: string): Promise<void> {
    try {
      await api.downloadModel(modelId, (ev) => {
        this.downloadProgress = { ...this.downloadProgress, [modelId]: ev };
      });
      const next = { ...this.downloadProgress };
      delete next[modelId];
      this.downloadProgress = next;
      const nextCancel = { ...this.cancellingModels };
      delete nextCancel[modelId];
      this.cancellingModels = nextCancel;
      await this.refreshModels();

      // Auto-select the newly downloaded whisper model if user had none ready
      if (modelId !== 'silero-vad') {
        const cur = this.modelsCatalog?.models.find((m) => m.id === this.modelId);
        if (!cur || !cur.downloaded) {
          this.modelId = modelId;
          this.persistConfig();
        }
      }
      this.pushToast(
        'success',
        this.isEnglish ? `Model "${modelId}" ready` : `النموذج "${modelId}" جاهز للاستخدام`
      );
    } catch (e) {
      const msg = String(e);
      const next = { ...this.downloadProgress };
      delete next[modelId];
      this.downloadProgress = next;
      const nextCancel = { ...this.cancellingModels };
      delete nextCancel[modelId];
      this.cancellingModels = nextCancel;
      if (!msg.includes('cancelled')) {
        this.pushToast(
          'error',
          this.isEnglish ? `Download failed (${modelId})` : `فشل تحميل النموذج (${modelId})`,
          { detail: msg }
        );
      }
    }
  }

  async cancelModelDownload(modelId: string): Promise<void> {
    this.cancellingModels = { ...this.cancellingModels, [modelId]: true };
    await api.cancelModelDownload(modelId);
  }

  async deleteModel(modelId: string): Promise<void> {
    try {
      await api.deleteModel(modelId);
      await this.refreshModels();
      this.pushToast(
        'info',
        this.isEnglish ? `Deleted model "${modelId}"` : `تم حذف النموذج "${modelId}" من القرص`
      );
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Failed to delete model' : 'تعذر حذف النموذج', {
        detail: String(e),
      });
    }
  }

  async unloadModelFromRam(): Promise<void> {
    const ok = await api.unloadWhisperModel();
    await this.refreshModels();
    if (ok) {
      this.pushToast(
        'success',
        this.isEnglish ? 'Whisper model unloaded from RAM' : 'تم تفريغ النموذج من الذاكرة (RAM)'
      );
    }
  }

  // ===========================================================================
  // Projects, Media Opening & Drag-and-Drop
  // ===========================================================================

  async refreshProjects(): Promise<void> {
    this.projects = await api.listProjects(100);
  }

  async showProjectsPage(): Promise<void> {
    this.stopPlayback();
    await this.flushActiveVersionToDb();
    await this.flushTtsProjectToDb();
    this.currentView = 'projects';
    void this.refreshProjects();
  }

  returnToWorkspace(): void {
    if (this.isWorkspaceOpen) {
      this.currentView = 'workspace';
    }
  }

  async renameProjectById(projectId: string, nextTitle: string): Promise<boolean> {
    const trimmed = nextTitle.trim();
    if (!trimmed) return false;
    try {
      await api.renameProject(projectId, trimmed);
      if (this.activeProject?.id === projectId) {
        this.activeProject = { ...this.activeProject, title: trimmed };
      }
      if (this.activeTtsProject?.id === projectId) {
        this.activeTtsProject = { ...this.activeTtsProject, title: trimmed };
      }
      await this.refreshProjects();
      this.pushToast('success', this.isEnglish ? 'Project renamed' : 'تمت إعادة تسمية المشروع');
      return true;
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Failed to rename project' : 'تعذرت إعادة التسمية', {
        detail: String(e),
      });
      return false;
    }
  }

  async removeProjectExportRecord(exportId: string, projectId: string): Promise<void> {
    try {
      await api.deleteProjectExport(exportId);
      if (this.activeProject?.id === projectId) {
        this.activeProject = {
          ...this.activeProject,
          exports: this.activeProject.exports.filter((e) => e.id !== exportId),
        };
      }
      if (this.activeTtsProject?.id === projectId) {
        this.activeTtsProject = {
          ...this.activeTtsProject,
          exports: this.activeTtsProject.exports.filter((e) => e.id !== exportId),
        };
      }
      await this.refreshProjects();
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Could not remove export record' : 'تعذر إزالة سجل التصدير', {
        detail: String(e),
      });
    }
  }

  async copyPathToClipboard(path: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(path);
      this.pushToast('info', this.isEnglish ? 'File path copied' : 'تم نسخ مسار الملف', {
        detail: basenameOf(path),
      });
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Clipboard copy failed' : 'تعذر النسخ إلى الحافظة', {
        detail: String(e),
      });
    }
  }

  async handleDroppedPaths(paths: string[]): Promise<void> {
    if (!paths || paths.length === 0) return;

    const srtPaths = paths.filter((p) => api.isSrtPath(p));
    const mediaPaths = paths.filter((p) => !api.isSrtPath(p));

    if (mediaPaths.length > 1) {
      await this.enqueueBatchPaths(mediaPaths);
      this.leftRailOpen = true;
      this.leftRailTab = 'batch';
      return;
    }

    if (mediaPaths.length === 1) {
      await this.openMediaPath(mediaPaths[0]);
    }

    if (srtPaths.length > 0) {
      await this.importSrtFromPath(srtPaths[0]);
    }
  }

  async pickAndOpenMedia(): Promise<void> {
    const paths = await api.pickMediaFiles(false);
    if (paths.length > 0) {
      await this.openMediaPath(paths[0]);
    }
  }

  async pickAndEnqueueBatch(): Promise<void> {
    const paths = await api.pickMediaFiles(true);
    if (paths.length > 0) {
      await this.enqueueBatchPaths(paths);
      this.leftRailOpen = true;
      this.leftRailTab = 'batch';
    }
  }

  async openMediaPath(filePath: string, attachToCurrentProject = false): Promise<void> {
    try {
      const probe = await api.probeMediaFile(filePath);
      this.stopPlayback();
      this.mediaPath = probe.filePath;
      this.probedInfo = probe;
      this.hasVideo = probe.hasVideo;
      this.mediaError = false;
      this.mediaReady = false;
      this.pendingCueToPlay = null;
      this.needsRestorePosition = false;
      this.scrollRequest = null;
      this.duration = probe.duration || 0;
      this.setPlaybackTime(0, true);
      this.splitableCueUid = null;
      const streamUrl = await api.registerMediaFile(probe.filePath);
      this.mediaUrl = streamUrl || api.mediaFileSrc(probe.filePath);

      if (probe.hasVideo && this.videoPreviewMode === 'hidden') {
        this.videoPreviewMode = 'docked';
      }

      if (attachToCurrentProject && this.activeProject) {
        await api.updateProjectMedia({
          projectId: this.activeProject.id,
          mediaPath: probe.filePath,
          mediaFilename: probe.filename,
          mediaDuration: probe.duration,
          hasVideo: probe.hasVideo,
        });
        this.activeProject = {
          ...this.activeProject,
          mediaPath: probe.filePath,
          mediaFilename: probe.filename,
          mediaDuration: probe.duration,
          hasVideo: probe.hasVideo,
        };
      } else {
        await this.flushActiveVersionToDb();
        const title = stripExt(probe.filename);
        const prj = await api.createProject({
          title,
          mediaPath: probe.filePath,
          mediaFilename: probe.filename,
          mediaDuration: probe.duration,
          hasVideo: probe.hasVideo,
          dialectId: this.selectedDialect,
          modelId: this.modelId,
        });
        this.activeProject = prj;
        this.versions = [];
        this.activeVersionId = null;
        this.setCuesArray([]);
        this.undoHistory.clear();
        this.syncUndoFlags();
        this.selectedUid = null;
        this.activeUid = null;
        this.setRawSrtProgrammatic('');
        void api.setSetting(ACTIVE_PROJECT_KEY, JSON.stringify(prj.id));
      }

      this.currentView = 'workspace';
      await this.refreshProjects();
      void this.loadWaveformForMedia(probe.filePath);
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Could not open media file' : 'تعذر فتح الملف الصوتي/الفيديو', {
        detail: String(e),
      });
    }
  }

  async loadWaveformForMedia(filePath: string): Promise<void> {
    this.waveformLoading = true;
    this.waveformPeaks = null;
    try {
      const peaks = await api.getWaveformPeaks(filePath, 100);
      // Guard against stale async completion if user switched files
      if (this.mediaPath === filePath) {
        this.waveformPeaks = peaks;
        if (!this.duration && peaks.duration > 0) {
          this.duration = peaks.duration;
        }
      }
    } catch (e) {
      console.error('Waveform extraction failed:', e);
    } finally {
      if (this.mediaPath === filePath) {
        this.waveformLoading = false;
      }
    }
  }

  async openProject(projectId: string): Promise<void> {
    await this.flushActiveVersionToDb();
    await this.flushTtsProjectToDb();
    try {
      const bundle = await api.loadProject(projectId);
      if (!bundle) return;

      if (bundle.project.projectType === 'tts') {
        this.stopPlayback();
        this.activeTtsProject = bundle.project;
        const p = bundle.project.ttsPayload;
        this.ttsText = p?.text ?? '';
        this.ttsError = null;
        const inferredEngine =
          p?.engineId ||
          (p?.voiceId?.startsWith('st3_')
            ? 'supertonic'
            : p?.voiceId?.startsWith('berrah_')
              ? 'berrah'
              : p?.voiceId?.startsWith('cb_')
                ? 'chatterbox'
                : p?.voiceId?.startsWith('kokoro_')
                  ? 'kokoro'
                  : p?.voiceId?.startsWith('pocket_')
                    ? 'pocket'
                    : p?.voiceId?.startsWith('qwen3_')
                      ? 'qwen3'
                      : p?.voiceId?.startsWith('orpheus_')
                        ? 'orpheus'
                        : p?.voiceId?.startsWith('neutts_')
                          ? 'neutts'
                          : p?.voiceId
                            ? 'piper'
                            : this.ttsSettings.engineId);
        this.ttsSettings = {
          engineId: inferredEngine,
          voiceId: p?.voiceId || this.ttsSettings.voiceId,
          language: p?.language || DEFAULT_TTS_SETTINGS.language,
          speed: typeof p?.speed === 'number' ? p.speed : DEFAULT_TTS_SETTINGS.speed,
          pitchSemitones:
            typeof p?.pitchSemitones === 'number'
              ? p.pitchSemitones
              : DEFAULT_TTS_SETTINGS.pitchSemitones,
          noiseScale:
            typeof p?.noiseScale === 'number' ? p.noiseScale : DEFAULT_TTS_SETTINGS.noiseScale,
          qualitySteps:
            typeof p?.qualitySteps === 'number'
              ? p.qualitySteps
              : DEFAULT_TTS_SETTINGS.qualitySteps,
          sentenceSilence:
            typeof p?.sentenceSilence === 'number'
              ? p.sentenceSilence
              : DEFAULT_TTS_SETTINGS.sentenceSilence,
          applyEnhance:
            typeof p?.applyEnhance === 'boolean'
              ? p.applyEnhance
              : DEFAULT_TTS_SETTINGS.applyEnhance,
          referenceAudioPath: p?.referenceAudioPath ?? null,
          emotion: p?.emotion ?? 'neutral',
        };
        this.ttsVersions = bundle.ttsVersions ?? [];
        const initialTake =
          (bundle.project.activeVersionId &&
            this.ttsVersions.find((v) => v.id === bundle.project.activeVersionId)) ||
          this.ttsVersions[0] ||
          null;
        this.ttsPreviewResult = null;
        this.activeTtsVersionId = initialTake?.id ?? null;
        if (initialTake && initialTake.existsOnDisk && initialTake.mediaUrl) {
          this.applyTtsVersionPreview(initialTake);
        } else {
          const previewPath = p?.lastPreviewPath || bundle.project.exports[0]?.filePath || null;
          if (previewPath) {
            const mediaUrl = await api.registerMediaFile(previewPath);
            if (mediaUrl) {
              const restoredSampleRate =
                this.ttsCatalog?.engines.find((e) => e.id === inferredEngine)?.sampleRate ??
                (inferredEngine === 'berrah'
                  ? 48000
                  : inferredEngine === 'supertonic'
                    ? 44100
                    : inferredEngine === 'piper'
                      ? 22050
                      : 24000);
              this.ttsPreviewResult = {
                outputPath: previewPath,
                mediaUrl,
                sampleRate: restoredSampleRate,
                channels: 1,
                durationSecs: bundle.project.mediaDuration || 0,
                elapsedMs: 0,
                enhanced: this.ttsSettings.applyEnhance,
              };
            }
          }
        }
        this.currentView = 'tts';
        if (!this.ttsCatalog) {
          void this.refreshTtsCatalog();
        }
        return;
      }

      this.stopPlayback();
      this.mediaReady = false;
      this.pendingCueToPlay = null;
      this.needsRestorePosition = false;
      this.scrollRequest = null;
      this.setPlaybackTime(0, true);
      this.splitableCueUid = null;
      this.activeProject = bundle.project;
      this.versions = bundle.versions;
      this.activeVersionId = bundle.activeVersion?.id ?? null;
      this.selectedDialect = bundle.project.dialectId || this.selectedDialect;
      this.undoHistory.clear();
      this.syncUndoFlags();

      const loadedCues = (bundle.activeVersion?.cues ?? []).map((c, idx) => hydrateCue(c, idx));
      this.setCuesArray(loadedCues);
      this.selectedUid = loadedCues[0]?.uid ?? null;
      this.activeUid = this.selectedUid;
      if (this.activeTab === 'raw') {
        this.setRawSrtProgrammatic(serializeCuesToSrt(this.cues, false));
      }

      if (bundle.project.mediaPath) {
        const streamUrl = await api.registerMediaFile(bundle.project.mediaPath);
        this.mediaPath = bundle.project.mediaPath;
        this.hasVideo = bundle.project.hasVideo;
        this.duration = bundle.project.mediaDuration || 0;
        this.probedInfo = {
          filePath: bundle.project.mediaPath,
          filename: bundle.project.mediaFilename,
          duration: bundle.project.mediaDuration,
          durationFormatted: formatSeconds(bundle.project.mediaDuration).slice(0, 8),
          sizeBytes: 0,
          sampleRate: 0,
          channels: 0,
          codecName: '',
          hasVideo: bundle.project.hasVideo,
          width: 0,
          height: 0,
        };
        if (streamUrl) {
          this.mediaUrl = streamUrl;
          this.mediaError = false;
          void this.loadWaveformForMedia(bundle.project.mediaPath);
        } else {
          this.mediaUrl = '';
          this.mediaError = true;
          this.waveformPeaks = null;
        }
      } else {
        this.mediaPath = null;
        this.mediaUrl = '';
        this.hasVideo = false;
        this.probedInfo = null;
        this.waveformPeaks = null;
        this.duration = 0;
      }

      this.currentView = 'workspace';
      this.trace('Project', 'openProject:ready', {
        projectId: bundle.project.id,
        title: bundle.project.title,
        cues: loadedCues.length,
        mediaPath: this.mediaPath,
        mediaUrl: this.mediaUrl,
        hasVideo: this.hasVideo,
      });
      void api.setSetting(ACTIVE_PROJECT_KEY, JSON.stringify(bundle.project.id));
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Failed to open project' : 'تعذر فتح المشروع', {
        detail: String(e),
      });
    }
  }

  async closeToWelcome(): Promise<void> {
    await this.flushActiveVersionToDb();
    this.stopPlayback();
    this.activeProject = null;
    this.versions = [];
    this.activeVersionId = null;
    this.mediaPath = null;
    this.mediaUrl = '';
    this.probedInfo = null;
    this.hasVideo = false;
    this.mediaError = false;
    this.pendingCueToPlay = null;
    this.needsRestorePosition = false;
    this.scrollRequest = null;
    this.waveformPeaks = null;
    this.duration = 0;
    this.setPlaybackTime(0, true);
    this.splitableCueUid = null;
    this.setCuesArray([]);
    this.undoHistory.clear();
    this.syncUndoFlags();
    this.selectedUid = null;
    this.activeUid = null;
    this.setRawSrtProgrammatic('');
    this.currentView = 'projects';
    void api.setSetting(ACTIVE_PROJECT_KEY, JSON.stringify(null));
    await this.refreshProjects();
  }

  async createBlankProject(): Promise<void> {
    await this.flushActiveVersionToDb();
    const title = this.isEnglish ? 'Untitled Project' : 'مشروع ترجمة جديد';
    const prj = await api.createProject({
      title,
      mediaPath: null,
      mediaFilename: 'subtitles.srt',
      mediaDuration: 0,
      hasVideo: false,
      dialectId: this.selectedDialect,
      modelId: this.modelId,
    });
    const initial = [hydrateCue({ start: 0, end: 2.5, text: '' }, 0)];
    const ver = await api.createVersion({
      projectId: prj.id,
      label: this.isEnglish ? 'Manual Draft' : 'مسودة يدوية',
      dialectId: this.selectedDialect,
      modelId: this.modelId,
      cues: serializeCuesForStorage(initial),
      isModified: false,
    });
    this.activeProject = { ...prj, activeVersionId: ver.id, cueCount: 1 };
    this.versions = [ver];
    this.activeVersionId = ver.id;
    this.mediaPath = null;
    this.mediaUrl = '';
    this.hasVideo = false;
    this.waveformPeaks = null;
    this.setCuesArray(initial);
    this.selectedUid = initial[0].uid;
    this.activeUid = initial[0].uid;
    this.undoHistory.clear();
    this.syncUndoFlags();
    this.currentView = 'workspace';
    void api.setSetting(ACTIVE_PROJECT_KEY, JSON.stringify(prj.id));
    await this.refreshProjects();
  }

  async deleteProjectById(projectId: string): Promise<void> {
    await api.deleteProject(projectId);
    if (this.activeProject?.id === projectId) {
      await this.closeToWelcome();
    } else if (this.activeTtsProject?.id === projectId) {
      if (this.ttsAutoSaveTimer) {
        clearTimeout(this.ttsAutoSaveTimer);
        this.ttsAutoSaveTimer = null;
      }
      this.activeTtsProject = null;
      this.ttsVersions = [];
      this.activeTtsVersionId = null;
      this.ttsText = '';
      this.ttsPreviewResult = null;
      this.ttsError = null;
      if (this.currentView === 'tts') {
        this.currentView = 'projects';
      }
      await this.refreshProjects();
    } else {
      await this.refreshProjects();
    }
    this.pushToast('info', this.isEnglish ? 'Project deleted' : 'تم حذف المشروع');
  }

  async clearCurrentMedia(): Promise<void> {
    this.stopPlayback();
    this.mediaPath = null;
    this.mediaUrl = '';
    this.probedInfo = null;
    this.hasVideo = false;
    this.waveformPeaks = null;
    this.duration = 0;
    this.setPlaybackTime(0, true);
    this.splitableCueUid = null;
    this.mediaReady = false;
    this.mediaError = false;
    if (this.activeProject) {
      await api.updateProjectMedia({
        projectId: this.activeProject.id,
        mediaPath: null,
        mediaFilename: this.activeProject.mediaFilename,
        mediaDuration: 0,
        hasVideo: false,
      });
      this.activeProject = { ...this.activeProject, mediaPath: null, hasVideo: false, mediaDuration: 0 };
    }
  }

  // ===========================================================================
  // Version Snapshots & SQLite Auto-Save
  // ===========================================================================

  scheduleAutoSave(markModified = true): void {
    this.hasUnsavedExport = true;
    if (markModified) {
      this.pendingAutoSaveModified = true;
      const active = this.versions.find((v) => v.id === this.activeVersionId);
      if (active && !active.isModified) {
        active.isModified = true;
      }
    }
    if (this.autoSaveDebounceTimer) clearTimeout(this.autoSaveDebounceTimer);
    this.autoSaveDebounceTimer = setTimeout(() => {
      this.autoSaveDebounceTimer = null;
      void this.flushActiveVersionToDb();
    }, 900);
  }

  async flushActiveVersionToDb(): Promise<void> {
    if (this.autoSaveDebounceTimer) {
      clearTimeout(this.autoSaveDebounceTimer);
      this.autoSaveDebounceTimer = null;
    }
    if (!this.activeProject || !this.activeVersionId) return;

    const markMod = this.pendingAutoSaveModified;
    this.pendingAutoSaveModified = false;
    const serialized = serializeCuesForStorage(this.cues);

    try {
      await api.saveVersionCues({
        projectId: this.activeProject.id,
        versionId: this.activeVersionId,
        cues: serialized,
        isModified: markMod || Boolean(this.activeVersionObj?.isModified),
      });
      const ver = this.versions.find((v) => v.id === this.activeVersionId);
      if (ver) {
        ver.cueCount = serialized.length;
        ver.updatedAt = Date.now();
        if (markMod) ver.isModified = true;
      }
      this.triggerAutoSaveFlash();
    } catch (e) {
      console.error('SQLite auto-save failed:', e);
    }
  }

  private triggerAutoSaveFlash(): void {
    this.autoSaveFlash = true;
    if (this.autoSaveFlashTimer) clearTimeout(this.autoSaveFlashTimer);
    this.autoSaveFlashTimer = setTimeout(() => {
      this.autoSaveFlash = false;
    }, 700);
  }

  async createManualSnapshot(): Promise<void> {
    if (this.activeTab === 'raw' && this.rawSrtDirty) {
      this.syncCuesFromRaw(false);
    }
    if (!this.activeProject || this.cues.length === 0) return;

    const ver = await api.createVersion({
      projectId: this.activeProject.id,
      label: this.isEnglish
        ? `Snapshot (${dialectCode(this.selectedDialect)})`
        : `لقطة محفوظة (${dialectCode(this.selectedDialect)})`,
      dialectId: this.selectedDialect,
      modelId: this.modelId,
      cues: serializeCuesForStorage(this.cues),
      isModified: false,
    });
    this.versions = [ver, ...this.versions];
    this.activeVersionId = ver.id;
    this.pushToast('success', this.isEnglish ? `Saved snapshot v${ver.versionNumber}` : `تم حفظ النسخة v${ver.versionNumber}`);
  }

  async switchToVersion(versionId: string): Promise<void> {
    if (this.activeTab === 'raw' && this.rawSrtDirty) {
      this.syncCuesFromRaw(false);
    }
    await this.flushActiveVersionToDb();
    const record = await api.getVersion(versionId);
    if (!record) return;

    this.activeVersionId = record.id;
    const loaded = (record.cues || []).map((c, idx) => hydrateCue(c, idx));
    this.setCuesArray(loaded);
    this.undoHistory.clear();
    this.syncUndoFlags();
    this.selectedUid = loaded[0]?.uid ?? null;
    this.activeUid = this.selectedUid;
    if (this.activeTab === 'raw') {
      this.setRawSrtProgrammatic(serializeCuesToSrt(this.cues, false));
    }
  }

  async deleteVersionById(versionId: string): Promise<void> {
    if (!this.activeProject) return;
    const nextId = await api.deleteVersion(this.activeProject.id, versionId);
    this.versions = this.versions.filter((v) => v.id !== versionId);
    if (this.activeVersionId === versionId) {
      if (nextId) {
        await this.switchToVersion(nextId);
      } else {
        this.activeVersionId = null;
        this.setCuesArray([]);
      }
    }
  }

  // ===========================================================================
  // Whisper Local Transcription (Pure Rust Stream)
  // ===========================================================================

  async startTranscription(): Promise<void> {
    if (!this.mediaPath) {
      this.pushToast('warn', this.isEnglish ? 'Select a media file first' : 'اختر ملف صوت أو فيديو أولاً', {
        actionLabel: this.isEnglish ? 'Open Media' : 'اختيار ملف',
        onAction: () => void this.pickAndOpenMedia(),
      });
      return;
    }

    if (!this.hasAnyWhisperModel || !this.selectedModelStatus?.downloaded) {
      this.pushToast(
        'warn',
        this.isEnglish ? 'Whisper model not downloaded yet' : 'لم يتم تحميل نموذج Whisper المختار بعد',
        {
          detail: this.isEnglish
            ? 'Open the Model Manager to choose and download a GGML model.'
            : 'افتح مدير النماذج لاختيار وتحميل نموذج GGML محلي.',
          actionLabel: this.isEnglish ? 'Model Manager' : 'مدير النماذج',
          onAction: () => {
            this.showModelManager = true;
          },
        }
      );
      this.showModelManager = true;
      return;
    }

    if (this.isTranscribing) return;
    this.isTranscribing = true;
    this.isStoppingTranscription = false;
    this.progressPct = 2;
    this.progressMsg = this.isEnglish ? 'Preparing audio...' : 'جاري تجهيز الصوت...';
    this.liveRtf = 0;

    // Ensure project exists
    if (!this.activeProject) {
      const filename = basenameOf(this.mediaPath);
      this.activeProject = await api.createProject({
        title: stripExt(filename),
        mediaPath: this.mediaPath,
        mediaFilename: filename,
        mediaDuration: this.duration,
        hasVideo: this.hasVideo,
        dialectId: this.selectedDialect,
        modelId: this.modelId,
      });
    }

    const streamed: Cue[] = [];
    let streamFlushTimer: ReturnType<typeof setTimeout> | null = null;
    let lastStreamFlushAt = 0;
    const flushStreamedCues = () => {
      if (streamFlushTimer) {
        clearTimeout(streamFlushTimer);
        streamFlushTimer = null;
      }
      lastStreamFlushAt = performance.now();
      this.cues = streamed.slice();
      this.cuesContentRev += 1;
      this.activeCueTextRev += 1;
      this.scheduleQcRecompute();
    };
    this.setCuesArray([]);
    this.undoHistory.clear();
    this.syncUndoFlags();

    try {
      await api.transcribeFileStream(
        {
          filePath: this.mediaPath,
          dialectId: this.selectedDialect,
          modelId: this.modelId,
          customPrompt: this.customPrompt,
          extraKeywords: this.extraKeywords,
          preset: this.speedPreset,
          maxChars: this.maxChars,
          maxDuration: this.maxDuration,
          cpuThreads: this.cpuThreads,
          useVad: this.useVad,
          enhance: this.enhanceBeforeTranscribe ? { ...this.enhanceParams } : null,
        },
        this.notifyOnComplete,
        (ev) => {
          if (ev.type === 'status') {
            this.progressPct = Math.round(ev.progress);
            this.progressMsg = ev.message;
          } else if (ev.type === 'info') {
            this.progressPct = Math.round(ev.progress);
            this.progressMsg = ev.message;
            if (!this.duration && ev.duration > 0) this.duration = ev.duration;
          } else if (ev.type === 'cueBatch') {
            this.progressPct = Math.round(ev.progress);
            this.liveRtf = ev.rtf;
            for (const raw of ev.cues) {
              const idx = streamed.length;
              const hydrated = hydrateCue(raw, idx);
              streamed.push(hydrated);
              this.uidToIndex.set(hydrated.uid, idx);
            }
            const elapsed = performance.now() - lastStreamFlushAt;
            if (elapsed >= 150) {
              flushStreamedCues();
            } else if (!streamFlushTimer) {
              streamFlushTimer = setTimeout(flushStreamedCues, 150 - elapsed);
            }
          } else if (ev.type === 'done') {
            if (streamFlushTimer) {
              clearTimeout(streamFlushTimer);
              streamFlushTimer = null;
            }
            const finalCues = ev.result.cues.map((c, idx) => hydrateCue(c, idx));
            this.setCuesArray(finalCues);
            this.progressPct = 100;
            this.liveRtf = ev.result.rtf;
            void this.persistTranscribedVersion(finalCues, ev.result.elapsedSeconds, ev.result.rtf, false);
          } else if (ev.type === 'cancelled') {
            if (streamFlushTimer) {
              clearTimeout(streamFlushTimer);
              streamFlushTimer = null;
            }
            const partial = ev.cues.map((c, idx) => hydrateCue(c, idx));
            this.setCuesArray(partial);
            void this.persistTranscribedVersion(partial, 0, this.liveRtf, true);
          } else if (ev.type === 'error') {
            this.pushToast('error', this.isEnglish ? 'Transcription error' : 'حدث خطأ أثناء التفريغ', {
              detail: ev.message,
            });
          }
        }
      );
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Transcription failed' : 'فشل التفريغ المحلي', {
        detail: String(e),
      });
    } finally {
      if (streamFlushTimer) {
        clearTimeout(streamFlushTimer);
        streamFlushTimer = null;
      }
      this.isTranscribing = false;
      this.isStoppingTranscription = false;
      this.progressMsg = '';
      await this.refreshModels();
      await this.refreshProjects();
    }
  }

  private async persistTranscribedVersion(
    cues: Cue[],
    elapsed: number,
    rtf: number,
    cancelled: boolean
  ): Promise<void> {
    if (!this.activeProject) return;
    if (cues.length === 0) return;

    const label = cancelled
      ? this.isEnglish
        ? `Partial (${this.modelId})`
        : `جزئي (${this.modelId})`
      : `${dialectCode(this.selectedDialect)} · ${this.modelId} (${this.speedPreset})`;

    const ver = await api.createVersion({
      projectId: this.activeProject.id,
      label,
      dialectId: this.selectedDialect,
      modelId: this.modelId,
      cues: serializeCuesForStorage(cues),
      isModified: false,
    });
    this.versions = [ver, ...this.versions];
    this.activeVersionId = ver.id;
    this.selectedUid = cues[0]?.uid ?? null;
    this.activeUid = this.selectedUid;
    this.hasUnsavedExport = true;
    if (this.activeTab === 'raw') {
      this.setRawSrtProgrammatic(serializeCuesToSrt(this.cues, false));
    }

    if (cancelled) {
      this.pushToast(
        'warn',
        this.isEnglish
          ? `Stopped — kept ${cues.length} cues`
          : `تم الإيقاف والاحتفاظ بـ ${cues.length} سطر`
      );
    } else {
      this.pushToast(
        'success',
        this.isEnglish
          ? `Transcribed ${cues.length} cues in ${elapsed}s (${rtf}x)`
          : `اكتمل التفريغ: ${cues.length} سطر في ${elapsed} ثانية (${rtf}x)`
      );
    }
  }

  async stopTranscription(): Promise<void> {
    if (!this.isTranscribing || this.isStoppingTranscription) return;
    this.isStoppingTranscription = true;
    this.progressMsg = this.isEnglish
      ? 'Stopping transcription & keeping cues...'
      : 'جاري الإيقاف والاحتفاظ بالأسطر...';
    await api.cancelTranscription();
  }

  // ===========================================================================
  // Import & Native Export / Quick Save (Ctrl+S)
  // ===========================================================================

  async pickAndImportSrt(): Promise<void> {
    const path = await api.pickSrtFile();
    if (path) {
      await this.importSrtFromPath(path);
    }
  }

  async importSrtFromPath(filePath: string): Promise<void> {
    try {
      const res = await api.importSrtFile(filePath);
      const parsed = res.cues.map((c, idx) => hydrateCue(c, idx));
      if (parsed.length === 0) {
        this.pushToast('warn', this.isEnglish ? 'No subtitle cues found in file' : 'لم يتم العثور على أسطر ترجمة صالحة في الملف');
        return;
      }

      if (!this.activeProject) {
        this.activeProject = await api.createProject({
          title: stripExt(res.filename),
          mediaPath: this.mediaPath,
          mediaFilename: this.mediaPath ? basenameOf(this.mediaPath) : res.filename,
          mediaDuration: this.duration,
          hasVideo: this.hasVideo,
          dialectId: this.selectedDialect,
          modelId: this.modelId,
        });
      }

      const ver = await api.createVersion({
        projectId: this.activeProject.id,
        label: this.isEnglish ? `Imported ${res.filename}` : `مستورد: ${res.filename}`,
        dialectId: this.selectedDialect,
        modelId: this.modelId,
        cues: serializeCuesForStorage(parsed),
        isModified: false,
      });

      this.versions = [ver, ...this.versions];
      this.activeVersionId = ver.id;
      this.setCuesArray(parsed);
      this.undoHistory.clear();
      this.syncUndoFlags();
      this.selectedUid = parsed[0]?.uid ?? null;
      this.activeUid = this.selectedUid;
      if (this.activeTab === 'raw') {
        this.setRawSrtProgrammatic(serializeCuesToSrt(this.cues, false));
      }
      this.currentView = 'workspace';
      await this.refreshProjects();
      this.pushToast(
        'success',
        this.isEnglish
          ? `Imported ${parsed.length} cues from ${res.filename}`
          : `تم استيراد ${parsed.length} سطر من ${res.filename}`
      );
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'SRT import failed' : 'فشل استيراد ملف SRT', {
        detail: String(e),
      });
    }
  }

  async quickSaveSrt(): Promise<void> {
    if (this.activeTab === 'raw' && this.rawSrtDirty) {
      this.syncCuesFromRaw(false);
    }
    if (this.cues.length === 0) return;

    await this.flushActiveVersionToDb();

    if (this.activeProject?.lastExportPath) {
      await this.saveExportToPath(this.activeProject.lastExportPath, 'srt', true);
    } else {
      await this.exportFileAs('srt');
    }
  }

  async exportFileAs(format: 'srt' | 'vtt' | 'txt'): Promise<void> {
    if (this.activeTab === 'raw' && this.rawSrtDirty) {
      this.syncCuesFromRaw(false);
    }
    if (this.cues.length === 0) return;

    const defaultPath = defaultExportPathFor(
      this.mediaPath,
      this.activeProject?.title || 'subtitles',
      format
    );
    const chosen = await api.pickExportSavePath(defaultPath, format);
    if (!chosen) return;
    await this.saveExportToPath(chosen, format, true);
  }

  private async saveExportToPath(
    destPath: string,
    format: 'srt' | 'vtt' | 'txt',
    overwrite: boolean
  ): Promise<void> {
    try {
      const res = await api.exportSubtitlesToPath({
        destPath,
        format,
        cues: serializeCuesForStorage(this.cues),
        useRtlMark: this.useRtlMark,
        normalizeYoutube: true,
        overwrite,
        projectId: this.activeProject?.id ?? null,
      });
      if (this.activeProject) {
        const nextExports: ProjectExportRecord[] = res.exportRecord
          ? [
              res.exportRecord,
              ...this.activeProject.exports.filter((e) => e.id !== res.exportRecord!.id),
            ]
          : this.activeProject.exports;
        this.activeProject = {
          ...this.activeProject,
          lastExportPath: format === 'srt' ? res.savedPath : this.activeProject.lastExportPath,
          exports: nextExports,
        };
        if (format === 'srt') {
          this.hasUnsavedExport = false;
        }
        void this.refreshProjects();
      }
      this.pushToast(
        'success',
        this.isEnglish
          ? `Saved ${res.cueCount} cues (${format.toUpperCase()})`
          : `تم حفظ ${res.cueCount} سطر (${format.toUpperCase()})`,
        {
          detail: basenameOf(res.savedPath),
          actionLabel: this.isEnglish ? 'Reveal' : 'فتح المجلد',
          onAction: () => void api.revealInFileManager(res.savedPath),
        }
      );
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Export failed' : 'فشل التصدير', {
        detail: String(e),
      });
    }
  }

  async copySrtToClipboard(): Promise<void> {
    if (this.activeTab === 'raw' && this.rawSrtDirty) {
      this.syncCuesFromRaw(false);
    }
    if (this.cues.length === 0) return;
    const text = serializeCuesToSrt(this.cues, this.useRtlMark);
    try {
      await navigator.clipboard.writeText(text);
      this.pushToast('success', this.isEnglish ? 'SRT copied to clipboard' : 'تم نسخ كود SRT إلى الحافظة');
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Clipboard copy failed' : 'تعذر النسخ إلى الحافظة', {
        detail: String(e),
      });
    }
  }

  // ===========================================================================
  // Batch Queue Actions
  // ===========================================================================

  async enqueueBatchPaths(paths: string[]): Promise<void> {
    try {
      await api.enqueueBatchItems(paths, this.selectedDialect, this.modelId, this.speedPreset);
      this.batchItems = await api.listBatchItems();
      this.pushToast(
        'info',
        this.isEnglish
          ? `Added ${paths.length} file(s) to Batch Queue`
          : `تمت إضافة ${paths.length} ملف إلى قائمة الدفعة`
      );
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Could not enqueue files' : 'تعذر إضافة الملفات للقائمة', {
        detail: String(e),
      });
    }
  }

  async startBatchQueue(): Promise<void> {
    if (!this.hasAnyWhisperModel) {
      this.pushToast(
        'warn',
        this.isEnglish ? 'Download a Whisper model before starting the queue' : 'قم بتحميل نموذج Whisper أولاً قبل بدء القائمة',
        {
          actionLabel: this.isEnglish ? 'Model Manager' : 'مدير النماذج',
          onAction: () => {
            this.showModelManager = true;
          },
        }
      );
      this.showModelManager = true;
      return;
    }
    try {
      await api.startBatchQueue({
        autoExportSrt: this.autoExportBatchSrt,
        useRtlMark: this.useRtlMark,
        maxChars: this.maxChars,
        maxDuration: this.maxDuration,
        cpuThreads: this.cpuThreads,
        useVad: this.useVad,
        enhance: this.enhanceBeforeTranscribe ? { ...this.enhanceParams } : null,
        notifyOnComplete: this.notifyOnComplete,
      });
      this.batchRunning = true;
    } catch (e) {
      this.pushToast('error', this.isEnglish ? 'Could not start batch queue' : 'تعذر تشغيل قائمة الدفعة', {
        detail: String(e),
      });
    }
  }

  async stopBatchQueue(): Promise<void> {
    if (!this.batchRunning || this.batchStopping) return;
    this.batchStopping = true;
    await api.stopBatchQueue();
  }

  async retryBatchItem(id: string): Promise<void> {
    await api.retryBatchItem(id);
    this.batchItems = await api.listBatchItems();
  }

  async removeBatchItem(id: string): Promise<void> {
    await api.removeBatchItem(id);
    this.batchItems = await api.listBatchItems();
  }

  async clearFinishedBatch(): Promise<void> {
    await api.clearFinishedBatchItems();
    this.batchItems = await api.listBatchItems();
  }

  // ===========================================================================
  // Playback Engine (Single <video>/<audio> synced at 60fps via rAF)
  // ===========================================================================

  private mediaSnapshot(): Record<string, unknown> {
    const el = this.mediaElement;
    return {
      view: this.currentView,
      hasEl: Boolean(el),
      mediaUrl: this.mediaUrl || null,
      elSrc: el?.currentSrc || el?.getAttribute('src') || null,
      readyState: el?.readyState ?? null,
      networkState: el?.networkState ?? null,
      paused: el?.paused ?? null,
      seeking: el?.seeking ?? null,
      elTime: el ? Number(el.currentTime.toFixed(3)) : null,
      elDur: el && Number.isFinite(el.duration) ? Number(el.duration.toFixed(3)) : null,
      elError: el?.error ? { code: el.error.code, message: el.error.message } : null,
      mediaReady: this.mediaReady,
      mediaError: this.mediaError,
      isPlaying: this.isPlaying,
      studioTime: Number(this.currentTime.toFixed(3)),
      segmentEnd: this.segmentEndStopTime,
      awaitingSeek: this.awaitingSegmentSeek,
      pendingCue: this.pendingCueToPlay ? `#${this.pendingCueToPlay.id}(${this.pendingCueToPlay.uid})` : null,
      token: this.segmentPlayToken,
    };
  }

  trace(
    scope: string,
    action: string,
    detail?: Record<string, unknown>,
    level: 'log' | 'warn' | 'error' = 'log'
  ): void {
    const ts = new Date().toISOString().slice(11, 23);
    const prefix = `[SubCraft ${ts}][${scope}] ${action}`;
    if (level === 'error') {
      console.error(prefix, detail ?? '');
    } else if (level === 'warn') {
      console.warn(prefix, detail ?? '');
    } else {
      console.log(prefix, detail ?? '');
    }
  }

  bindMediaElement(el: HTMLMediaElement | null): void {
    if (this.mediaElement !== el) {
      this.clearPendingSegmentSeek();
      this.mediaElement = el;
      this.mediaReady = Boolean(el && el.readyState >= 1);
      this.needsRestorePosition = Boolean(el && this.currentTime > 0 && !this.pendingCueToPlay);
      this.trace('Player', 'bindMediaElement', {
        mounted: Boolean(el),
        needsRestorePosition: this.needsRestorePosition,
        state: this.mediaSnapshot(),
      });
    }
    if (el) {
      el.volume = this.isMuted ? 0 : this.volume;
      el.playbackRate = this.playbackSpeed;
    }
  }

  onMediaMetadataLoaded(): void {
    const el = this.mediaElement;
    if (!el) return;
    this.mediaReady = true;
    this.mediaError = false;
    if (Number.isFinite(el.duration) && el.duration > 0) {
      this.duration = el.duration;
    }
    el.playbackRate = this.playbackSpeed;
    el.volume = this.isMuted ? 0 : this.volume;
    this.trace('Player', 'event:loadedmetadata', this.mediaSnapshot());

    if (this.pendingCueToPlay) {
      const cue = this.pendingCueToPlay;
      this.pendingCueToPlay = null;
      this.needsRestorePosition = false;
      this.trace('Player', 'resumePendingCueFromMetadata', { cueId: cue.id, uid: cue.uid });
      this.playCueSegment(cue);
      return;
    }

    if (this.needsRestorePosition) {
      this.needsRestorePosition = false;
      if (this.currentTime > 0 && Math.abs(el.currentTime - this.currentTime) > 0.25) {
        const target =
          this.duration > 0 ? Math.min(this.currentTime, this.duration) : this.currentTime;
        this.trace('Player', 'restorePositionOnMount', { target });
        el.currentTime = target;
      }
    }
  }

  onMediaCanPlay(): void {
    const el = this.mediaElement;
    if (!el) return;
    this.mediaReady = true;
    this.mediaError = false;
    this.trace('Player', 'event:canplay', this.mediaSnapshot());
    if (this.pendingCueToPlay) {
      const cue = this.pendingCueToPlay;
      this.pendingCueToPlay = null;
      this.needsRestorePosition = false;
      this.trace('Player', 'resumePendingCueFromCanPlay', { cueId: cue.id, uid: cue.uid });
      this.playCueSegment(cue);
    }
  }

  onMediaSeeking(): void {
    this.trace('Player', 'event:seeking', this.mediaSnapshot());
  }

  onMediaWaiting(): void {
    this.trace('Player', 'event:waiting', this.mediaSnapshot(), 'warn');
  }

  onMediaStalled(): void {
    this.trace('Player', 'event:stalled', this.mediaSnapshot(), 'warn');
  }

  private clearPendingSegmentSeek(): void {
    if (this.pendingSegmentSeekCleanup) {
      this.pendingSegmentSeekCleanup();
      this.pendingSegmentSeekCleanup = null;
    }
    this.awaitingSegmentSeek = false;
  }

  onMediaError(): void {
    if (!this.mediaUrl) return;
    const err = this.mediaElement?.error;
    const code = err?.code ?? 0;
    const msg = err?.message || 'Unknown media error';
    this.trace('Player', 'event:error', { code, msg, state: this.mediaSnapshot() }, 'error');
    void api.logAppEvent('Media', 'ERROR', `Playback error (code=${code}): ${msg}`);
    this.mediaError = true;
    this.mediaReady = false;
    this.isPlaying = false;
    this.clearPendingSegmentSeek();
    this.stopPlaybackRaf();
  }

  onMediaPlay(): void {
    this.isPlaying = true;
    this.trace('Player', 'event:play', this.mediaSnapshot());
    this.startPlaybackRaf();
  }

  onMediaPause(): void {
    this.isPlaying = false;
    this.trace('Player', 'event:pause', this.mediaSnapshot());
    this.stopPlaybackRaf();
  }

  onMediaEnded(): void {
    this.isPlaying = false;
    this.segmentEndStopTime = null;
    this.trace('Player', 'event:ended', this.mediaSnapshot());
    this.stopPlaybackRaf();
  }

  onPlaybackFrame(cb: (time: number, invalidateStatic?: boolean) => void): () => void {
    this.playbackFrameListeners.add(cb);
    return () => {
      this.playbackFrameListeners.delete(cb);
    };
  }

  private emitPlaybackFrame(time: number, invalidateStatic = false): void {
    for (const cb of this.playbackFrameListeners) {
      cb(time, invalidateStatic);
    }
  }

  private setPlaybackTime(timeSec: number, emit = true): void {
    this.currentTime = timeSec;
    const sec = Math.floor(Math.max(0, timeSec));
    if (sec !== this.displayTime) {
      this.displayTime = sec;
    }
    if (emit) {
      this.emitPlaybackFrame(timeSec, false);
    }
  }

  private syncSplitableCue(timeSec: number, activeIdx: number): void {
    const cue = activeIdx !== -1 ? this.cues[activeIdx] : null;
    const next = cue && timeSec > cue.start + 0.2 && timeSec < cue.end - 0.2 ? cue.uid : null;
    if (next !== this.splitableCueUid) {
      this.splitableCueUid = next;
    }
  }

  onMediaSeeked(): void {
    this.trace('Player', 'event:seeked', this.mediaSnapshot());
    this.flushPendingScrubSeek(false);
    if (this.mediaElement && !this.awaitingSegmentSeek) {
      this.setPlaybackTime(this.mediaElement.currentTime, true);
    }
  }

  private flushPendingScrubSeek(force: boolean): void {
    const el = this.mediaElement;
    if (this.pendingScrubTime === null || !el) return;

    const now = performance.now();
    if (!force && (el.seeking || now - this.lastMediaSeekAt < 50)) {
      if (!this.scrubSeekTimer) {
        const wait = Math.max(16, 50 - (now - this.lastMediaSeekAt));
        this.scrubSeekTimer = setTimeout(() => {
          this.scrubSeekTimer = null;
          this.flushPendingScrubSeek(false);
        }, wait);
      }
      return;
    }

    if (this.scrubSeekTimer) {
      clearTimeout(this.scrubSeekTimer);
      this.scrubSeekTimer = null;
    }
    const target = this.pendingScrubTime;
    this.pendingScrubTime = null;
    this.lastMediaSeekAt = now;
    el.currentTime = target;
  }

  private startPlaybackRaf(): void {
    if (this.rafId !== null) return;
    const tick = () => {
      const el = this.mediaElement;
      if (!el || el.paused) {
        this.rafId = null;
        return;
      }

      // While a seek is in flight, avoid reading stale pre-seek currentTime or falsely stopping
      if (el.seeking || this.awaitingSegmentSeek) {
        this.rafId = requestAnimationFrame(tick);
        return;
      }

      const t = el.currentTime;
      this.setPlaybackTime(t, true);

      if (this.segmentEndStopTime !== null && t >= this.segmentEndStopTime) {
        if (this.loopSelectedCue && this.activeCueObj) {
          this.trace('Player', 'segmentLoopRestart', {
            t: Number(t.toFixed(3)),
            stopAt: this.segmentEndStopTime,
            loopTo: this.activeCueObj.start,
          });
          el.currentTime = Math.max(0, this.activeCueObj.start);
          this.rafId = requestAnimationFrame(tick);
          return;
        } else {
          this.trace('Player', 'segmentEndReached', {
            t: Number(t.toFixed(3)),
            stopAt: this.segmentEndStopTime,
          });
          el.pause();
          this.segmentEndStopTime = null;
          this.rafId = null;
          return;
        }
      }

      const idx = findActiveCueIndex(this.cues, t);
      this.syncSplitableCue(t, idx);
      const nextUid = idx !== -1 ? this.cues[idx].uid : null;
      if (nextUid !== this.activeUid) {
        this.activeUid = nextUid;
        if (nextUid && !this.focusedCueUid) {
          this.selectedUid = nextUid;
          const visIdx = this.findVisibleIndexForCue(idx);
          if (visIdx !== -1) this.requestScrollToVisibleIndex(visIdx);
        }
      }

      this.rafId = requestAnimationFrame(tick);
    };
    this.rafId = requestAnimationFrame(tick);
  }

  private stopPlaybackRaf(): void {
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
  }

  stopPlayback(): void {
    this.stopPlaybackRaf();
    this.segmentPlayToken += 1;
    this.clearPendingSegmentSeek();
    this.pendingCueToPlay = null;
    this.pendingScrubTime = null;
    if (this.scrubSeekTimer) {
      clearTimeout(this.scrubSeekTimer);
      this.scrubSeekTimer = null;
    }
    if (this.mediaElement && !this.mediaElement.paused) {
      this.mediaElement.pause();
    }
    this.isPlaying = false;
    this.segmentEndStopTime = null;
  }

  togglePlay(): void {
    const el = this.mediaElement;
    this.trace('Action', 'togglePlay', this.mediaSnapshot());
    if (!el || !this.mediaUrl) return;
    this.segmentPlayToken += 1;
    this.clearPendingSegmentSeek();
    this.segmentEndStopTime = null;
    if (el.error) {
      this.trace('Player', 'togglePlay:recoverFromError', this.mediaSnapshot(), 'warn');
      try {
        el.load();
      } catch {
        // ignore
      }
    }
    if (el.paused) {
      void el.play().catch((err) => {
        this.trace('Player', 'togglePlay:rejected', { err: String(err), state: this.mediaSnapshot() }, 'error');
        void api.logAppEvent('Media', 'WARN', `togglePlay() rejected: ${String(err)}`);
      });
    } else {
      el.pause();
    }
  }

  seekTo(timeSec: number): void {
    const clamped = Math.max(0, this.duration > 0 ? Math.min(this.duration, timeSec) : timeSec);
    this.trace('Action', 'seekTo', { requested: timeSec, clamped, state: this.mediaSnapshot() });
    this.segmentPlayToken += 1;
    this.clearPendingSegmentSeek();
    this.pendingCueToPlay = null;
    this.pendingScrubTime = null;
    if (this.scrubSeekTimer) {
      clearTimeout(this.scrubSeekTimer);
      this.scrubSeekTimer = null;
    }
    this.segmentEndStopTime = null;
    if (this.mediaElement) {
      this.mediaElement.currentTime = clamped;
      this.lastMediaSeekAt = performance.now();
    }
    const idx = findActiveCueIndex(this.cues, clamped);
    this.activeUid = idx !== -1 ? this.cues[idx].uid : null;
    this.syncSplitableCue(clamped, idx);
    this.setPlaybackTime(clamped, true);
  }

  /**
   * High-frequency scrub helper for waveform dragging: moves the visual playhead at 60–120fps
   * while coalescing video decoder seeks so H.264/HEVC/VP9 playback never stalls.
   */
  scrubTo(timeSec: number): void {
    const clamped = Math.max(0, this.duration > 0 ? Math.min(this.duration, timeSec) : timeSec);
    this.segmentPlayToken += 1;
    this.clearPendingSegmentSeek();
    this.pendingCueToPlay = null;
    this.segmentEndStopTime = null;
    const idx = findActiveCueIndex(this.cues, clamped);
    this.activeUid = idx !== -1 ? this.cues[idx].uid : null;
    this.syncSplitableCue(clamped, idx);
    this.setPlaybackTime(clamped, true);

    if (this.mediaElement) {
      this.pendingScrubTime = clamped;
      this.flushPendingScrubSeek(false);
    }
  }

  finishScrub(): void {
    this.flushPendingScrubSeek(true);
  }

  seekRelative(deltaSec: number): void {
    this.seekTo(this.currentTime + deltaSec);
  }

  setVolume(val: number): void {
    this.volume = Math.max(0, Math.min(1, val));
    if (this.volume > 0 && this.isMuted) this.isMuted = false;
    if (this.mediaElement) {
      this.mediaElement.volume = this.isMuted ? 0 : this.volume;
    }
  }

  toggleMute(): void {
    this.isMuted = !this.isMuted;
    if (this.mediaElement) {
      this.mediaElement.volume = this.isMuted ? 0 : this.volume;
    }
  }

  setSpeed(rate: number): void {
    this.playbackSpeed = rate;
    if (this.mediaElement) this.mediaElement.playbackRate = rate;
    this.persistConfig();
  }

  playCueSegment(cue: Cue | null): void {
    if (!cue) return;
    this.selectedUid = cue.uid;
    this.activeUid = cue.uid;
    const el = this.mediaElement;
    this.trace('Action', 'playCueSegment', {
      cueId: cue.id,
      uid: cue.uid,
      start: cue.start,
      end: cue.end,
      state: this.mediaSnapshot(),
    });
    if (!el || !this.mediaUrl) {
      this.trace('Player', 'playCueSegment:aborted(noElOrUrl)', this.mediaSnapshot(), 'warn');
      return;
    }

    this.pendingScrubTime = null;
    if (this.scrubSeekTimer) {
      clearTimeout(this.scrubSeekTimer);
      this.scrubSeekTimer = null;
    }
    this.clearPendingSegmentSeek();
    this.segmentPlayToken += 1;
    const token = this.segmentPlayToken;

    if (el.error || el.readyState < 1) {
      this.mediaReady = false;
      this.pendingCueToPlay = cue;
      this.trace('Player', 'playCueSegment:deferredUntilReady', this.mediaSnapshot(), 'warn');
      // Only reload if errored or idle; never abort an already in-progress NETWORK_LOADING fetch
      if (el.error || el.networkState === 0 || el.networkState === 3) {
        try {
          el.load();
        } catch {
          // ignore
        }
      }
      return;
    }

    const maxDur =
      Number.isFinite(el.duration) && el.duration > 0 ? el.duration : this.duration;
    const startSec = Math.max(
      0,
      maxDur > 0 ? Math.min(cue.start, Math.max(0, maxDur - 0.05)) : cue.start
    );
    const endSec = Math.max(startSec + 0.1, cue.end);

    this.needsRestorePosition = false;
    this.segmentEndStopTime = endSec;
    this.syncSplitableCue(startSec, this.findCueIndexByUid(cue.uid));
    this.setPlaybackTime(startSec, true);

    const startPlaying = (reason: string) => {
      if (this.segmentPlayToken !== token || this.mediaElement !== el) {
        this.trace('Player', 'playCueSegment:staleTokenIgnored', { reason, token, curToken: this.segmentPlayToken });
        return;
      }
      this.awaitingSegmentSeek = false;
      this.segmentEndStopTime = endSec;
      this.setPlaybackTime(el.seeking ? startSec : el.currentTime, true);
      this.trace('Player', `playCueSegment:callingPlay(${reason})`, {
        startSec,
        endSec,
        state: this.mediaSnapshot(),
      });
      void el
        .play()
        .then(() => {
          if (this.segmentPlayToken !== token || this.mediaElement !== el) return;
          this.trace('Player', 'playCueSegment:playResolved', this.mediaSnapshot());
          if (startSec > 0.25 && el.currentTime < startSec - 0.5 && !el.seeking) {
            this.trace('Player', 'playCueSegment:reSeekAfterZeroReset', {
              startSec,
              elTime: el.currentTime,
            }, 'warn');
            el.currentTime = startSec;
            this.setPlaybackTime(startSec, true);
          }
        })
        .catch((err) => {
          this.trace('Player', 'playCueSegment:playRejected', { err: String(err), state: this.mediaSnapshot() }, 'error');
          void api.logAppEvent('Media', 'WARN', `play() rejected: ${String(err)}`);
        });
    };

    // Pause before seeking so WebKitGTK/GStreamer completes the seek cleanly instead of resetting to 0
    if (!el.paused) {
      el.pause();
    }

    if (Math.abs(el.currentTime - startSec) <= 0.03) {
      startPlaying('alreadyAtStart');
      return;
    }

    this.awaitingSegmentSeek = true;
    const onSeekedOnce = () => {
      this.clearPendingSegmentSeek();
      startPlaying('seeked');
    };
    el.addEventListener('seeked', onSeekedOnce, { once: true });
    const fallbackTimer = setTimeout(() => {
      this.clearPendingSegmentSeek();
      startPlaying('fallbackTimeout');
    }, 450);
    this.pendingSegmentSeekCleanup = () => {
      el.removeEventListener('seeked', onSeekedOnce);
      clearTimeout(fallbackTimer);
    };

    this.trace('Player', 'playCueSegment:seeking', { from: el.currentTime, to: startSec, endSec });
    el.currentTime = startSec;
  }

  getSelectedOrFirstCue(): Cue | null {
    if (this.activeCueObj) return this.activeCueObj;
    return this.cues[0] ?? null;
  }

  // ===========================================================================
  // Cue Editing, QC Auto-Fix & Waveform Direct Manipulation
  // ===========================================================================

  selectCue(uid: string): void {
    this.selectedUid = uid;
    const idx = this.findCueIndexByUid(uid);
    if (idx !== -1 && !this.isPlaying) {
      this.activeUid = uid;
    }
  }

  onCueFocus(uid: string): void {
    this.focusedCueUid = uid;
    this.selectedUid = uid;
  }

  onCueBlur(uid: string): void {
    if (this.focusedCueUid === uid) {
      this.focusedCueUid = null;
    }
    this.undoHistory.breakCoalescing();
  }

  updateCueText(uid: string, nextText: string): void {
    const idx = this.findCueIndexByUid(uid);
    if (idx === -1) return;
    const cue = this.cues[idx];
    const prevText = cue.text;
    if (prevText === nextText) return;

    cue.text = nextText;
    this.undoHistory.push({
      type: 'text_edit',
      uid,
      index: idx,
      prevText,
      nextText,
      timestamp: Date.now(),
    });
    this.syncUndoFlags();

    if (this.activeCueTextTimer) clearTimeout(this.activeCueTextTimer);
    this.activeCueTextTimer = setTimeout(() => {
      this.activeCueTextRev += 1;
    }, 60);

    this.scheduleQcRecompute();

    if (this.findReplaceOpen) {
      if (this.findStatsDebounceTimer) clearTimeout(this.findStatsDebounceTimer);
      this.findStatsDebounceTimer = setTimeout(() => {
        this.findStatsRev += 1;
      }, 120);
    }

    this.scheduleAutoSave(true);
  }

  updateCueTime(uid: string, field: 'start' | 'end', rawValue: string): void {
    const idx = this.findCueIndexByUid(uid);
    if (idx === -1) return;
    const cue = this.cues[idx];
    const parsed = roundMs(parseTime(rawValue));
    const prevStart = cue.start;
    const prevEnd = cue.end;
    let nextStart = field === 'start' ? parsed : cue.start;
    let nextEnd = field === 'end' ? parsed : cue.end;
    if (nextEnd < nextStart + 0.1) nextEnd = roundMs(nextStart + 0.1);
    this.commitCueTimeEdit(uid, prevStart, prevEnd, nextStart, nextEnd);
  }

  nudgeCue(uid: string, field: 'start' | 'end', deltaSec: number): void {
    const idx = this.findCueIndexByUid(uid);
    if (idx === -1) return;
    const cue = this.cues[idx];
    const prevStart = cue.start;
    const prevEnd = cue.end;
    let nextStart = field === 'start' ? Math.max(0, roundMs(cue.start + deltaSec)) : cue.start;
    let nextEnd = field === 'end' ? Math.max(0.1, roundMs(cue.end + deltaSec)) : cue.end;
    if (nextEnd < nextStart + 0.1) {
      if (field === 'start') nextEnd = roundMs(nextStart + 0.1);
      else nextStart = Math.max(0, roundMs(nextEnd - 0.1));
    }
    this.commitCueTimeEdit(uid, prevStart, prevEnd, nextStart, nextEnd);
  }

  /** Live-preview cue time change during waveform edge drag (no global Svelte/QC churn until release). */
  previewCueTimeDrag(uid: string, start: number, end: number): void {
    const idx = this.findCueIndexByUid(uid);
    if (idx === -1) return;
    const cue = this.cues[idx];
    cue.start = roundMs(Math.max(0, start));
    cue.end = roundMs(Math.max(cue.start + 0.1, end));
    cue.start_formatted = formatSeconds(cue.start);
    cue.end_formatted = formatSeconds(cue.end);
    this.emitPlaybackFrame(this.currentTime, true);
  }

  /** Commit final cue timing change as a single UndoHistory step. */
  commitCueTimeEdit(
    uid: string,
    prevStart: number,
    prevEnd: number,
    nextStart: number,
    nextEnd: number
  ): void {
    const idx = this.findCueIndexByUid(uid);
    if (idx === -1) return;
    const ns = roundMs(Math.max(0, nextStart));
    const ne = roundMs(Math.max(ns + 0.1, nextEnd));
    if (Math.abs(ns - prevStart) < 1e-4 && Math.abs(ne - prevEnd) < 1e-4) return;

    const cue = this.cues[idx];
    cue.start = ns;
    cue.end = ne;
    cue.start_formatted = formatSeconds(ns);
    cue.end_formatted = formatSeconds(ne);

    this.undoHistory.push({
      type: 'time_edit',
      uid,
      index: idx,
      prevStart,
      prevEnd,
      nextStart: ns,
      nextEnd: ne,
    });
    this.syncUndoFlags();
    this.notifyCuesMutated();
    this.scheduleAutoSave(true);
  }

  splitCueByUid(uid: string, splitTime?: number): void {
    const idx = this.findCueIndexByUid(uid);
    if (idx === -1) return;
    const orig = this.cues[idx];
    const words = orig.text.trim().split(/\s+/).filter(Boolean);
    const midWord = Math.max(1, Math.floor(words.length / 2));
    const firstText = words.length > 1 ? words.slice(0, midWord).join(' ') : orig.text;
    const secondText = words.length > 1 ? words.slice(midWord).join(' ') : '';

    const defaultMid = roundMs((orig.start + orig.end) / 2);
    const mid =
      splitTime !== undefined && splitTime > orig.start + 0.15 && splitTime < orig.end - 0.15
        ? roundMs(splitTime)
        : defaultMid;

    const first: Cue = {
      uid: orig.uid,
      id: idx + 1,
      start: orig.start,
      end: mid,
      start_formatted: formatSeconds(orig.start),
      end_formatted: formatSeconds(mid),
      text: firstText,
    };
    const second: Cue = {
      uid: makeCueUid(),
      id: idx + 2,
      start: roundMs(mid + 0.01),
      end: Math.max(roundMs(mid + 0.25), orig.end),
      start_formatted: formatSeconds(roundMs(mid + 0.01)),
      end_formatted: formatSeconds(Math.max(roundMs(mid + 0.25), orig.end)),
      text: secondText,
    };

    const next = [...this.cues];
    next.splice(idx, 1, first, second);
    for (let i = idx; i < next.length; i++) next[i].id = i + 1;

    this.undoHistory.push({
      type: 'splice',
      index: idx,
      removed: [cloneCueShallow(orig)],
      inserted: [cloneCueShallow(first), cloneCueShallow(second)],
    });
    this.syncUndoFlags();
    this.setCuesArray(next);
    this.selectedUid = second.uid;
    this.scheduleAutoSave(true);
  }

  mergeWithNextByUid(uid: string): void {
    const idx = this.findCueIndexByUid(uid);
    if (idx === -1 || idx >= this.cues.length - 1) return;
    const a = this.cues[idx];
    const b = this.cues[idx + 1];
    const merged: Cue = {
      uid: a.uid,
      id: idx + 1,
      start: a.start,
      end: Math.max(a.end, b.end),
      start_formatted: formatSeconds(a.start),
      end_formatted: formatSeconds(Math.max(a.end, b.end)),
      text: [a.text.trim(), b.text.trim()].filter(Boolean).join(' '),
    };

    const next = [...this.cues];
    next.splice(idx, 2, merged);
    for (let i = idx; i < next.length; i++) next[i].id = i + 1;

    this.undoHistory.push({
      type: 'splice',
      index: idx,
      removed: [cloneCueShallow(a), cloneCueShallow(b)],
      inserted: [cloneCueShallow(merged)],
    });
    this.syncUndoFlags();
    this.setCuesArray(next);
    this.selectedUid = merged.uid;
    this.trace('Cue', 'mergeWithNext', {
      index: idx,
      uid: merged.uid,
      removedUid: b.uid,
      newCueCount: next.length,
    });
    this.scheduleAutoSave(true);
  }

  addCueAfterByUid(uid: string): void {
    const idx = this.findCueIndexByUid(uid);
    if (idx === -1) return;
    const cur = this.cues[idx];
    const nextCue = this.cues[idx + 1];
    const start = roundMs(cur.end + 0.05);
    const desiredEnd = roundMs(start + 2.0);
    const end = nextCue && nextCue.start > start + 0.25 ? Math.min(desiredEnd, roundMs(nextCue.start - 0.02)) : desiredEnd;
    const inserted: Cue = {
      uid: makeCueUid(),
      id: idx + 2,
      start,
      end,
      start_formatted: formatSeconds(start),
      end_formatted: formatSeconds(end),
      text: '',
    };

    const next = [...this.cues];
    next.splice(idx + 1, 0, inserted);
    for (let i = idx + 1; i < next.length; i++) next[i].id = i + 1;

    this.undoHistory.push({
      type: 'splice',
      index: idx + 1,
      removed: [],
      inserted: [cloneCueShallow(inserted)],
    });
    this.syncUndoFlags();
    this.setCuesArray(next);
    this.selectedUid = inserted.uid;
    this.scheduleAutoSave(true);
  }

  insertCueAtTime(startSec: number, endSec: number): void {
    const start = roundMs(Math.max(0, startSec));
    const end = roundMs(Math.max(start + 0.5, endSec));
    let insertIdx = this.cues.findIndex((c) => c.start > start);
    if (insertIdx === -1) insertIdx = this.cues.length;

    const inserted: Cue = {
      uid: makeCueUid(),
      id: insertIdx + 1,
      start,
      end,
      start_formatted: formatSeconds(start),
      end_formatted: formatSeconds(end),
      text: '',
    };

    const next = [...this.cues];
    next.splice(insertIdx, 0, inserted);
    for (let i = insertIdx; i < next.length; i++) next[i].id = i + 1;

    this.undoHistory.push({
      type: 'splice',
      index: insertIdx,
      removed: [],
      inserted: [cloneCueShallow(inserted)],
    });
    this.syncUndoFlags();
    this.setCuesArray(next);
    this.selectedUid = inserted.uid;
    const visIdx = this.findVisibleIndexForCue(insertIdx);
    if (visIdx !== -1) this.requestScrollToVisibleIndex(visIdx);
    this.scheduleAutoSave(true);
  }

  addNewCueAtEnd(): void {
    const last = this.cues[this.cues.length - 1];
    const start = last ? roundMs(last.end + 0.1) : 0;
    const end = roundMs(start + 2.5);
    this.insertCueAtTime(start, end);
  }

  deleteCueByUid(uid: string): void {
    const idx = this.findCueIndexByUid(uid);
    if (idx === -1) return;
    const removed = this.cues[idx];
    const next = [...this.cues];
    next.splice(idx, 1);
    for (let i = idx; i < next.length; i++) next[i].id = i + 1;

    this.undoHistory.push({
      type: 'splice',
      index: idx,
      removed: [cloneCueShallow(removed)],
      inserted: [],
    });
    this.syncUndoFlags();
    this.setCuesArray(next);
    this.selectedUid = next[Math.min(idx, next.length - 1)]?.uid ?? null;
    this.scheduleAutoSave(true);
  }

  autoFixOverlaps(): void {
    const changes = planFixOverlaps(this.cues);
    if (changes.length === 0) {
      this.pushToast('info', this.isEnglish ? 'No overlapping cues found' : 'لا توجد تداخلات في التوقيت');
      return;
    }
    for (const ch of changes) {
      const cue = this.cues[ch.index];
      cue.start = ch.nextStart;
      cue.end = ch.nextEnd;
      cue.start_formatted = formatSeconds(ch.nextStart);
      cue.end_formatted = formatSeconds(ch.nextEnd);
    }
    this.undoHistory.push({ type: 'batch_time', changes });
    this.syncUndoFlags();
    this.notifyCuesMutated();
    this.scheduleAutoSave(true);
    this.pushToast(
      'success',
      this.isEnglish
        ? `Fixed ${changes.length} overlapping cue(s)`
        : `تم إصلاح ${changes.length} تداخل زمني تلقائياً`
    );
  }

  // ===========================================================================
  // Shift All & Shift Range
  // ===========================================================================

  shiftAllCues(deltaSec: number): void {
    if (this.cues.length === 0) return;
    const changes = [];
    for (let i = 0; i < this.cues.length; i++) {
      const c = this.cues[i];
      const ns = Math.max(0, roundMs(c.start + deltaSec));
      const ne = Math.max(roundMs(ns + 0.2), roundMs(c.end + deltaSec));
      changes.push({
        uid: c.uid,
        index: i,
        prevStart: c.start,
        prevEnd: c.end,
        nextStart: ns,
        nextEnd: ne,
      });
      c.start = ns;
      c.end = ne;
      c.start_formatted = formatSeconds(ns);
      c.end_formatted = formatSeconds(ne);
    }
    this.undoHistory.push({ type: 'batch_time', changes });
    this.syncUndoFlags();
    this.notifyCuesMutated();
    this.scheduleAutoSave(true);
  }

  fillRangeFromSelection(edge: 'from' | 'to'): void {
    const cue = this.activeCueObj;
    if (!cue) return;
    if (edge === 'from') this.rangeFrom = String(cue.id);
    else this.rangeTo = String(cue.id);
  }

  applyRangeShift(): void {
    const preview = this.rangeShiftPreview;
    if (!preview.ready) return;
    const { bounds, delta } = preview;
    const changes = [];
    for (let i = bounds.from - 1; i <= bounds.to - 1; i++) {
      const c = this.cues[i];
      const ns = Math.max(0, roundMs(c.start + delta));
      const ne = Math.max(roundMs(ns + 0.2), roundMs(c.end + delta));
      changes.push({
        uid: c.uid,
        index: i,
        prevStart: c.start,
        prevEnd: c.end,
        nextStart: ns,
        nextEnd: ne,
      });
      c.start = ns;
      c.end = ne;
      c.start_formatted = formatSeconds(ns);
      c.end_formatted = formatSeconds(ne);
    }
    this.undoHistory.push({ type: 'batch_time', changes });
    this.syncUndoFlags();
    this.notifyCuesMutated();
    this.scheduleAutoSave(true);

    this.rangeShiftMsg = this.isEnglish
      ? `Shifted #${bounds.from}–#${bounds.to} by ${delta > 0 ? '+' : ''}${delta}s`
      : `تمت إزاحة #${bounds.from}–#${bounds.to} بمقدار ${delta > 0 ? '+' : ''}${delta}ث`;
    if (this.rangeShiftTimer) clearTimeout(this.rangeShiftTimer);
    this.rangeShiftTimer = setTimeout(() => {
      this.rangeShiftMsg = '';
    }, 3000);
  }

  // ===========================================================================
  // Search, Find & Replace, Raw SRT Tab
  // ===========================================================================

  setSearchQuery(val: string): void {
    this.searchQuery = val;
    if (this.searchDebounceTimer) clearTimeout(this.searchDebounceTimer);
    if (!val) {
      this.debouncedSearchQuery = '';
      return;
    }
    this.searchDebounceTimer = setTimeout(() => {
      this.debouncedSearchQuery = val;
    }, 90);
  }

  setFindText(val: string): void {
    this.findText = val;
    if (this.findDebounceTimer) clearTimeout(this.findDebounceTimer);
    if (!val) {
      this.debouncedFindText = '';
      return;
    }
    this.findDebounceTimer = setTimeout(() => {
      this.debouncedFindText = val;
    }, 90);
  }

  toggleFindReplace(): void {
    this.findReplaceOpen = !this.findReplaceOpen;
    if (this.findReplaceOpen) {
      setTimeout(() => this.findReplaceInputRef?.focus(), 20);
    }
  }

  closeFindReplace(): void {
    this.findReplaceOpen = false;
  }

  showFindMatches(): void {
    if (!this.findText) return;
    this.setSearchQuery(this.findText);
    this.debouncedSearchQuery = this.findText;
  }

  replaceAllMatches(): void {
    if (!this.findText) return;
    const plan = planReplaceAll(
      this.cues,
      this.findText,
      this.replaceText,
      this.findCaseSensitive,
      this.findWholeWord
    );
    if (plan.changes.length === 0) return;

    for (const ch of plan.changes) {
      this.cues[ch.index].text = ch.nextText;
    }
    this.undoHistory.push({ type: 'batch_text', changes: plan.changes });
    this.syncUndoFlags();
    this.notifyCuesMutated();
    this.scheduleAutoSave(true);

    this.replaceFlashMsg = this.isEnglish
      ? `Replaced ${plan.totalMatches} match(es) across ${plan.touchedCues} cue(s)`
      : `تم استبدال ${plan.totalMatches} مطابقة في ${plan.touchedCues} سطر`;
    if (this.replaceFlashTimer) clearTimeout(this.replaceFlashTimer);
    this.replaceFlashTimer = setTimeout(() => {
      this.replaceFlashMsg = '';
    }, 3500);
  }

  setTab(tab: ActiveTab): void {
    if (this.activeTab === tab) return;
    if (this.activeTab === 'raw' && this.rawSrtDirty) {
      this.syncCuesFromRaw(false);
    }
    this.activeTab = tab;
    if (tab === 'raw') {
      this.setRawSrtProgrammatic(serializeCuesToSrt(this.cues, false));
    }
    this.persistConfig();
  }

  onRawSrtInput(): void {
    if (this.rawTextareaRef) {
      this.rawSrtText = this.rawTextareaRef.value;
    }
    this.rawSrtDirty = true;
  }

  syncCuesFromRaw(notifyToast = true): void {
    const raw = this.rawTextareaRef ? this.rawTextareaRef.value : this.rawSrtText;
    const parsed = parseSrtToCues(raw);
    const prev = this.cues.map(cloneCueShallow);
    this.undoHistory.push({
      type: 'replace_all',
      prevCues: prev,
      nextCues: parsed.map(cloneCueShallow),
    });
    this.syncUndoFlags();
    this.setCuesArray(parsed);
    this.rawSrtDirty = false;
    this.scheduleAutoSave(true);
    if (notifyToast) {
      this.pushToast(
        'success',
        this.isEnglish ? `Synced ${parsed.length} cues` : `تمت مزامنة ${parsed.length} سطر`
      );
    }
  }

  // ===========================================================================
  // Undo / Redo & Navigation
  // ===========================================================================

  undo(): void {
    const res = this.undoHistory.undo(this.cues);
    if (!res.applied) return;
    if (res.replacedAll) {
      this.setCuesArray(res.replacedAll);
    } else if (res.structureChanged) {
      this.setCuesArray([...this.cues]);
    } else {
      this.notifyCuesMutated();
    }
    if (res.focusUid) this.selectedUid = res.focusUid;
    this.syncUndoFlags();
    this.scheduleAutoSave(true);
  }

  redo(): void {
    const res = this.undoHistory.redo(this.cues);
    if (!res.applied) return;
    if (res.replacedAll) {
      this.setCuesArray(res.replacedAll);
    } else if (res.structureChanged) {
      this.setCuesArray([...this.cues]);
    } else {
      this.notifyCuesMutated();
    }
    if (res.focusUid) this.selectedUid = res.focusUid;
    this.syncUndoFlags();
    this.scheduleAutoSave(true);
  }

  requestScrollToVisibleIndex(index: number): void {
    this.scrollToken += 1;
    this.trace('List', 'requestScrollToVisibleIndex', { index, token: this.scrollToken });
    this.scrollRequest = { index, token: this.scrollToken };
  }

  navigateCue(delta: -1 | 1): void {
    const list = this.filteredIndices;
    if (list.length === 0) return;
    const curCueIdx = this.selectedCueIndex;
    const curVis = this.findVisibleIndexForCue(curCueIdx);
    const nextVis =
      curVis === -1 ? 0 : Math.max(0, Math.min(list.length - 1, curVis + delta));
    const nextCue = this.cues[list[nextVis]];
    if (!nextCue) return;
    this.selectedUid = nextCue.uid;
    this.activeUid = nextCue.uid;
    this.requestScrollToVisibleIndex(nextVis);
  }

  handleCueTextareaKeydown(e: KeyboardEvent, cue: Cue): void {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      this.playCueSegment(cue);
    } else if (e.altKey && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      e.preventDefault();
      this.navigateCue(e.key === 'ArrowDown' ? 1 : -1);
    }
  }

  handleGlobalShortcuts(e: KeyboardEvent): void {
    const ctrl = e.ctrlKey || e.metaKey;
    const target = e.target as HTMLElement | null;
    const inEditable =
      target &&
      (target.tagName === 'INPUT' ||
        target.tagName === 'TEXTAREA' ||
        target.tagName === 'SELECT' ||
        target.isContentEditable);

    if (ctrl && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      this.showCommandPalette = !this.showCommandPalette;
      return;
    }

    if (e.key === 'Escape') {
      if (this.showCommandPalette) {
        this.showCommandPalette = false;
        return;
      }
      if (this.showShortcutsModal) {
        this.showShortcutsModal = false;
        return;
      }
      if (this.showModelManager) {
        this.showModelManager = false;
        return;
      }
      if (this.showSettingsModal) {
        this.showSettingsModal = false;
        return;
      }
      if (this.showAudioEnhanceModal && !this.isExportingEnhancedAudio) {
        this.showAudioEnhanceModal = false;
        return;
      }
      if (this.showUpdateModal && !this.isUpdateBusy) {
        this.showUpdateModal = false;
        return;
      }
      if (this.findReplaceOpen) {
        this.closeFindReplace();
        return;
      }
    }

    if (ctrl && e.key.toLowerCase() === 's') {
      e.preventDefault();
      if (this.currentView === 'tts') {
        void this.flushTtsProjectToDb();
      } else if (this.currentView === 'workspace') {
        void this.quickSaveSrt();
      }
      return;
    }

    if (ctrl && e.key.toLowerCase() === 'o') {
      e.preventDefault();
      void this.pickAndOpenMedia();
      return;
    }

    if (this.currentView === 'workspace') {
      if (ctrl && e.key.toLowerCase() === 'f' && this.cues.length > 0) {
        e.preventDefault();
        this.findReplaceOpen = true;
        setTimeout(() => this.findReplaceInputRef?.focus(), 20);
        return;
      }

      if (ctrl && e.key.toLowerCase() === 'z' && !inEditable) {
        e.preventDefault();
        if (e.shiftKey) this.redo();
        else this.undo();
        return;
      }

      if (ctrl && e.key.toLowerCase() === 'y' && !inEditable) {
        e.preventDefault();
        this.redo();
        return;
      }
    }

    if (inEditable) return;

    if (e.key === '?' && !ctrl) {
      e.preventDefault();
      this.showShortcutsModal = !this.showShortcutsModal;
    } else if (this.currentView === 'workspace') {
      if (e.code === 'Space' && this.mediaUrl) {
        e.preventDefault();
        this.togglePlay();
      } else if (e.key === 'Enter' && this.activeCueObj) {
        e.preventDefault();
        this.playCueSegment(this.activeCueObj);
      } else if (e.altKey && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
        e.preventDefault();
        this.navigateCue(e.key === 'ArrowDown' ? 1 : -1);
      } else if (e.key === 'ArrowLeft' && this.mediaUrl) {
        e.preventDefault();
        this.seekRelative(-2);
      } else if (e.key === 'ArrowRight' && this.mediaUrl) {
        e.preventDefault();
        this.seekRelative(2);
      }
    }
  }

  async clearBackendLogs(): Promise<void> {
    await api.clearLogs();
    this.logs = [];
  }

  // ===========================================================================
  // Auto-Updater (Tauri v2 Signed Releases)
  // ===========================================================================

  private async releasePendingUpdateHandle(): Promise<void> {
    if (this.pendingUpdateHandle) {
      const handle = this.pendingUpdateHandle;
      this.pendingUpdateHandle = null;
      try {
        await handle.close();
      } catch {
        // ignore already closed
      }
    }
  }

  closeUpdateModal(): void {
    if (this.isUpdateBusy) return;
    this.showUpdateModal = false;
  }

  async openUpdateReleasePage(): Promise<void> {
    const url = this.availableUpdate?.releaseUrl ?? GITHUB_RELEASES_BASE_URL;
    try {
      await openExternalUrl(url);
    } catch (e) {
      this.pushToast(
        'error',
        this.isEnglish ? 'Could not open release page' : 'تعذر فتح صفحة الإصدارات',
        { detail: String(e) }
      );
    }
  }

  async checkForUpdates(opts: { silent?: boolean } = {}): Promise<void> {
    const silent = Boolean(opts.silent);
    if (
      this.updatePhase === 'checking' ||
      this.updatePhase === 'downloading' ||
      this.updatePhase === 'installing'
    ) {
      return;
    }

    this.updatePhase = 'checking';
    this.updateError = null;
    this.updateProgress = { downloadedBytes: 0, totalBytes: null, percent: null };

    try {
      const update = await checkForAppUpdate();
      this.lastUpdateCheckAt = Date.now();

      if (update) {
        await this.releasePendingUpdateHandle();
        this.pendingUpdateHandle = update;
        this.availableUpdate = {
          currentVersion: update.currentVersion || this.appVersion,
          version: update.version,
          date: update.date ?? null,
          body: update.body?.trim() ? update.body.trim() : null,
          releaseUrl: releaseUrlForVersion(update.version),
        };
        this.updatePhase = 'available';

        void api.logAppEvent(
          'Updater',
          'INFO',
          `Update available: v${update.version} (current v${update.currentVersion})`
        );

        if (silent) {
          this.pushToast(
            'info',
            this.isEnglish
              ? `SubCraft v${update.version} is available`
              : `يتوفر إصدار جديد: ساب كرافت v${update.version}`,
            {
              detail: this.isEnglish
                ? `You are running v${update.currentVersion}. Click below to review notes and update.`
                : `نسختك الحالية v${update.currentVersion}. اضغط أدناه لعرض التحديث وتثبيته.`,
              actionLabel: this.isEnglish ? 'View Update' : 'عرض التحديث',
              onAction: () => {
                this.showUpdateModal = true;
              },
              durationMs: 12000,
            }
          );
        } else {
          this.showUpdateModal = true;
        }
      } else {
        await this.releasePendingUpdateHandle();
        this.availableUpdate = null;
        this.updatePhase = 'up-to-date';
        void api.logAppEvent('Updater', 'INFO', `SubCraft is up to date (v${this.appVersion})`);

        if (!silent) {
          this.pushToast(
            'success',
            this.isEnglish
              ? `SubCraft v${this.appVersion} is up to date`
              : `أنت تستخدم أحدث إصدار من ساب كرافت (v${this.appVersion})`
          );
        }
      }
    } catch (e) {
      const friendly = formatUpdateError(e, this.isEnglish);
      void api.logAppEvent('Updater', silent ? 'WARN' : 'ERROR', `Update check failed: ${String(e)}`);

      if (silent) {
        // Keep local-first startup quiet if user is offline or no manifest exists yet
        this.updatePhase = this.availableUpdate ? 'available' : 'idle';
      } else {
        this.updatePhase = 'error';
        this.updateError = friendly;
        this.pushToast(
          'error',
          this.isEnglish ? 'Update check failed' : 'فشل التحقق من التحديثات',
          { detail: friendly }
        );
      }
    }
  }

  async installAvailableUpdate(): Promise<void> {
    if (this.isUpdateBusy) return;

    if (this.isTranscribing || this.batchRunning) {
      this.pushToast(
        'warn',
        this.isEnglish
          ? 'Finish active transcription before updating'
          : 'أنهِ التفريغ الجاري قبل التحديث',
        {
          detail: this.isEnglish
            ? 'Updating restarts SubCraft. Please wait for transcription or the batch queue to finish.'
            : 'سيتم إعادة تشغيل التطبيق بعد التحديث. يرجى انتظار انتهاء التفريغ أو قائمة الدفعة.',
        }
      );
      return;
    }

    if (!this.pendingUpdateHandle || !this.availableUpdate) {
      await this.checkForUpdates({ silent: false });
      return;
    }

    const handle = this.pendingUpdateHandle;
    const targetVersion = this.availableUpdate.version;

    // Save any pending edits to SQLite before downloading & restarting
    await this.flushActiveVersionToDb();
    await this.flushTtsProjectToDb();

    this.updatePhase = 'downloading';
    this.updateError = null;
    this.updateProgress = { downloadedBytes: 0, totalBytes: null, percent: 0 };
    void api.logAppEvent('Updater', 'INFO', `Downloading SubCraft v${targetVersion}...`);

    try {
      let downloaded = 0;
      let total: number | null = null;

      await handle.download((ev) => {
        if (ev.event === 'Started') {
          total = ev.data.contentLength ?? null;
          this.updateProgress = {
            downloadedBytes: 0,
            totalBytes: total,
            percent: computeDownloadPercent(0, total),
          };
        } else if (ev.event === 'Progress') {
          downloaded += ev.data.chunkLength;
          this.updateProgress = {
            downloadedBytes: downloaded,
            totalBytes: total,
            percent: computeDownloadPercent(downloaded, total),
          };
        } else if (ev.event === 'Finished') {
          this.updateProgress = {
            downloadedBytes: total ?? downloaded,
            totalBytes: total,
            percent: 100,
          };
        }
      });

      this.updatePhase = 'installing';
      void api.logAppEvent('Updater', 'INFO', `Installing SubCraft v${targetVersion}...`);

      await handle.install();

      this.updatePhase = 'ready-to-restart';
      this.pendingUpdateHandle = null;
      void api.logAppEvent(
        'Updater',
        'SUCCESS',
        `Installed SubCraft v${targetVersion}; restarting application...`
      );

      await this.restartAfterUpdate();
    } catch (e) {
      const friendly = formatUpdateError(e, this.isEnglish);
      this.updatePhase = 'error';
      this.updateError = friendly;
      void api.logAppEvent('Updater', 'ERROR', `Update install failed: ${String(e)}`);
      this.pushToast(
        'error',
        this.isEnglish ? 'Update installation failed' : 'فشل تثبيت التحديث',
        { detail: friendly }
      );
    }
  }

  async restartAfterUpdate(): Promise<void> {
    await this.flushActiveVersionToDb();
    await this.flushTtsProjectToDb();
    try {
      await relaunchApp();
    } catch (e) {
      this.updatePhase = 'ready-to-restart';
      this.updateError = this.isEnglish
        ? 'Update installed! Please close and reopen SubCraft to finish applying it.'
        : 'تم تثبيت التحديث بنجاح! يرجى إغلاق التطبيق وإعادة فتحه لتطبيق النسخة الجديدة.';
      void api.logAppEvent('Updater', 'WARN', `Automatic relaunch failed: ${String(e)}`);
    }
  }
}

export const studio = new StudioState();
