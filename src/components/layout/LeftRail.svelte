<script lang="ts">
  import {
    AlertTriangle,
    ArrowRight,
    AudioWaveform,
    Check,
    CheckCircle2,
    ChevronDown,
    Clock,
    Cpu,
    Download,
    ExternalLink,
    FileAudio,
    FilePlus2,
    Film,
    FolderOpen,
    Layers,
    Loader2,
    Play,
    Plus,
    RefreshCw,
    Sliders,
    Square,
    Trash2,
    Upload,
    Volume2,
    X,
    XCircle,
    Zap,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { formatBytes, formatPlayerTime } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';
  import { revealInFileManager } from '../../lib/tauri';
  import type { SpeedPreset } from '../../lib/types';
  import { dialectCode } from '../../lib/ui';

  let dialectOpen = $state(false);
  let modelOpen = $state(false);
  let projectFilter = $state('');

  const filteredProjects = $derived.by(() => {
    const q = projectFilter.trim().toLowerCase();
    if (!q) return studio.projects;
    return studio.projects.filter(
      (p) => p.title.toLowerCase().includes(q) || p.mediaFilename.toLowerCase().includes(q)
    );
  });

  const presets: Array<{ id: SpeedPreset; en: string; ar: string }> = [
    { id: 'draft', en: 'Fast', ar: 'سريع' },
    { id: 'balanced', en: 'Balanced', ar: 'متوازن' },
    { id: 'accurate', en: 'Accurate', ar: 'دقيق' },
  ];

  const downloadedModelCount = $derived(
    (studio.modelsCatalog?.models ?? []).filter((m) => m.downloaded).length
  );
</script>

{#if studio.leftRailOpen}
  <aside
    style="width: {studio.leftRailWidth}px"
    class="shrink-0 border-e border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-chrome flex flex-col overflow-hidden"
  >
    <!-- 3-Tab Rail Header -->
    <div class="shrink-0 p-2 border-b border-studio-light-border dark:border-studio-border grid grid-cols-3 gap-1 bg-studio-light-bg dark:bg-studio-bg">
      <button
        type="button"
        onclick={() => (studio.leftRailTab = 'studio')}
        class="h-8 px-2 rounded-lg text-[13px] font-medium flex items-center justify-center gap-1.5 transition-colors duration-150 {studio.leftRailTab === 'studio'
          ? 'studio-active-surface text-ink-light dark:text-ink'
          : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
      >
        <Sliders
          class="w-4 h-4 shrink-0 {studio.leftRailTab === 'studio' ? 'text-brand-600 dark:text-brand-400' : 'text-ink-light-muted dark:text-ink-muted'}"
          strokeWidth={1.5}
        />
        <span class="truncate">{studio.isEnglish ? 'Studio' : 'الاستوديو'}</span>
      </button>

      <button
        type="button"
        onclick={() => (studio.leftRailTab = 'projects')}
        class="h-8 px-2 rounded-lg text-[13px] font-medium flex items-center justify-center gap-1.5 transition-colors duration-150 {studio.leftRailTab === 'projects'
          ? 'studio-active-surface text-ink-light dark:text-ink'
          : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
      >
        <Clock
          class="w-4 h-4 shrink-0 {studio.leftRailTab === 'projects' ? 'text-brand-600 dark:text-brand-400' : 'text-ink-light-muted dark:text-ink-muted'}"
          strokeWidth={1.5}
        />
        <span class="truncate">{studio.isEnglish ? 'Projects' : 'المشاريع'}</span>
      </button>

      <button
        type="button"
        onclick={() => (studio.leftRailTab = 'batch')}
        class="h-8 px-2 rounded-lg text-[13px] font-medium flex items-center justify-center gap-1.5 transition-colors duration-150 {studio.leftRailTab === 'batch'
          ? 'studio-active-surface text-ink-light dark:text-ink'
          : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
      >
        <Layers
          class="w-4 h-4 shrink-0 {studio.leftRailTab === 'batch' ? 'text-brand-600 dark:text-brand-400' : 'text-ink-light-muted dark:text-ink-muted'}"
          strokeWidth={1.5}
        />
        <span class="truncate">{studio.isEnglish ? 'Batch' : 'الدفعة'}</span>
        {#if studio.pendingBatchCount > 0}
          <bdi dir="ltr" class="font-mono text-xs tabular-nums text-brand-700 dark:text-brand-400">
            {studio.pendingBatchCount}
          </bdi>
        {/if}
      </button>
    </div>

    <!-- TAB 1: STUDIO CONFIG -->
    {#if studio.leftRailTab === 'studio'}
      <div class="flex-1 overflow-y-auto p-4 pb-10 space-y-5">
        <!-- Media Source Card -->
        <div class="space-y-2">
          <div class="flex items-center justify-between">
            <span class="text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary">
              {studio.isEnglish ? 'Media source' : 'ملف الوسائط'}
            </span>
            {#if studio.mediaPath && !studio.isTranscribing}
              <button
                type="button"
                onclick={() => void studio.clearCurrentMedia()}
                class="text-xs font-medium text-err dark:text-err-dark hover:underline flex items-center gap-1"
              >
                <Trash2 class="w-4 h-4" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Clear' : 'إزالة'}</span>
              </button>
            {/if}
          </div>

          {#if !studio.mediaPath}
            <button
              type="button"
              onclick={() => void studio.pickAndOpenMedia()}
              class="w-full border border-dashed border-studio-light-border-strong dark:border-studio-border-strong hover:border-brand-500/70 hover:bg-brand-500/[0.04] rounded-xl p-4 flex flex-col items-center justify-center gap-2 bg-studio-light-bg dark:bg-studio-panel transition-colors duration-150"
            >
              <span class="w-9 h-9 rounded-lg bg-brand-500/12 border border-brand-500/25 text-brand-600 dark:text-brand-400 flex items-center justify-center">
                <FolderOpen class="w-4 h-4" strokeWidth={1.5} />
              </span>
              <span class="text-[13px] font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Open video or audio' : 'اختيار ملف فيديو أو صوت'}
              </span>
            </button>
          {:else}
            <div class="rounded-xl border border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel p-3 space-y-3">
              <div class="flex items-start gap-2.5 min-w-0">
                <div class="w-8 h-8 rounded-lg shrink-0 flex items-center justify-center border {studio.hasVideo
                  ? 'bg-brand-500/12 border-brand-500/25 text-brand-600 dark:text-brand-400'
                  : 'bg-support/12 dark:bg-support-dark/12 border-support/25 dark:border-support-dark/25 text-support dark:text-support-dark'}">
                  {#if studio.hasVideo}
                    <Film class="w-4 h-4" strokeWidth={1.5} />
                  {:else}
                    <FileAudio class="w-4 h-4" strokeWidth={1.5} />
                  {/if}
                </div>
                <div class="min-w-0 flex-1">
                  <div class="text-[13px] font-medium text-ink-light dark:text-ink truncate">
                    <bdi>{studio.probedInfo?.filename || studio.activeProject?.mediaFilename}</bdi>
                  </div>
                  <div class="text-xs text-ink-light-muted dark:text-ink-muted flex items-center gap-2 flex-wrap mt-0.5 font-mono tabular-nums" dir="ltr">
                    {#if studio.duration > 0}
                      <span class="text-brand-700 dark:text-brand-400 font-medium">{formatPlayerTime(studio.duration)}</span>
                    {/if}
                    {#if studio.probedInfo?.sizeBytes}
                      <span>· {formatBytes(studio.probedInfo.sizeBytes)}</span>
                    {/if}
                    {#if studio.probedInfo?.codecName}
                      <span>· {studio.probedInfo.codecName.toUpperCase()}</span>
                    {/if}
                  </div>
                </div>
              </div>

              {#if studio.mediaError}
                <div class="text-xs text-warn dark:text-warn-dark font-medium flex items-center gap-2">
                  <AlertTriangle class="w-4 h-4 shrink-0" strokeWidth={1.5} />
                  <span>{studio.isEnglish ? 'File moved or missing on disk' : 'الملف غير موجود في مساره الأصلي'}</span>
                </div>
              {/if}

              <div class="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  onclick={() => void studio.pickAndOpenMedia()}
                  class="btn-secondary h-8 px-2 rounded-lg text-xs font-medium"
                >
                  {studio.isEnglish ? 'Change' : 'تغيير'}
                </button>
                <button
                  type="button"
                  onclick={() => studio.mediaPath && void revealInFileManager(studio.mediaPath)}
                  class="btn-secondary h-8 px-2 rounded-lg text-xs font-medium flex items-center justify-center gap-1.5"
                >
                  <ExternalLink class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
                  <span>{studio.isEnglish ? 'Reveal' : 'المجلد'}</span>
                </button>
              </div>
            </div>
          {/if}
        </div>

        <!-- Spoken Dialect Elevated Dropdown -->
        <div class="space-y-2" use:clickOutside={() => (dialectOpen = false)}>
          <div class="flex items-center justify-between">
            <span class="text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary">
              {studio.isEnglish ? 'Arabic dialect' : 'اللهجة العربية'}
            </span>
            <button
              type="button"
              onclick={() => (studio.showSettingsModal = true)}
              class="text-xs font-medium text-brand-700 dark:text-brand-400 hover:underline transition-colors duration-150"
            >
              {studio.isEnglish ? 'Edit prompt' : 'تعديل التهيئة'}
            </button>
          </div>

          <div class="relative">
            <button
              type="button"
              onclick={() => {
                modelOpen = false;
                dialectOpen = !dialectOpen;
              }}
              aria-expanded={dialectOpen}
              class="w-full px-3 py-2.5 rounded-xl border flex items-center justify-between gap-2.5 text-start transition-colors duration-150 {dialectOpen
                ? 'border-brand-500/70 bg-studio-light-panel dark:bg-studio-elevated'
                : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel hover:border-brand-500/45'}"
            >
              <div class="flex items-center gap-2.5 min-w-0">
                <bdi dir="ltr" class="studio-badge-brand shrink-0 min-w-[38px] text-center font-medium">
                  {dialectCode(studio.currentDialectObj.id)}
                </bdi>
                <div class="min-w-0">
                  <div class="font-medium text-[13px] text-ink-light dark:text-ink truncate">
                    {studio.isEnglish ? studio.currentDialectObj.name_en : studio.currentDialectObj.name_ar}
                  </div>
                  <div class="text-xs text-ink-light-muted dark:text-ink-muted truncate">
                    {studio.currentDialectObj.region}
                  </div>
                </div>
              </div>
              <ChevronDown
                class="w-4 h-4 shrink-0 transition-transform duration-150 {dialectOpen
                  ? 'rotate-180 text-brand-600 dark:text-brand-400'
                  : 'text-ink-light-muted dark:text-ink-muted'}"
                strokeWidth={1.5}
              />
            </button>

            {#if dialectOpen}
              <div class="studio-popover absolute inset-x-0 mt-2 rounded-xl overflow-hidden z-40">
                <div class="px-3 py-2 border-b border-studio-light-border dark:border-studio-border bg-studio-light-bg/70 dark:bg-studio-chrome/60 flex items-center justify-between text-xs text-ink-light-muted dark:text-ink-muted">
                  <span>{studio.isEnglish ? 'Select dialect' : 'اختر اللهجة'}</span>
                  <bdi dir="ltr" class="font-mono tabular-nums">{studio.dialects.length}</bdi>
                </div>
                <div class="max-h-64 overflow-y-auto p-1.5 space-y-0.5">
                  {#each studio.dialects as d (d.id)}
                    {@const isSel = studio.selectedDialect === d.id}
                    <button
                      type="button"
                      onclick={() => {
                        studio.selectDialect(d.id);
                        dialectOpen = false;
                      }}
                      class="w-full px-2.5 py-2 rounded-lg text-start flex items-center justify-between gap-2 text-[13px] transition-colors duration-150 {isSel
                        ? 'bg-brand-500/14 text-ink-light dark:text-ink font-medium'
                        : 'text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink'}"
                    >
                      <div class="flex items-center gap-2.5 min-w-0">
                        <bdi
                          dir="ltr"
                          class="font-mono text-xs w-9 py-0.5 rounded text-center shrink-0 {isSel
                            ? 'bg-brand-500/20 text-brand-700 dark:text-brand-400 font-medium'
                            : 'bg-studio-light-panel dark:bg-studio-bg text-ink-light-muted dark:text-ink-muted'}"
                        >
                          {dialectCode(d.id)}
                        </bdi>
                        <div class="min-w-0">
                          <div class="truncate">{studio.isEnglish ? d.name_en : d.name_ar}</div>
                          <div class="text-xs text-ink-light-muted dark:text-ink-muted truncate">{d.region}</div>
                        </div>
                      </div>
                      {#if isSel}
                        <Check class="w-4 h-4 text-brand-600 dark:text-brand-400 shrink-0" strokeWidth={1.75} />
                      {/if}
                    </button>
                  {/each}
                </div>
              </div>
            {/if}
          </div>

          {#if studio.currentDialectObj.keywords.length > 0}
            <div class="flex flex-wrap gap-1">
              {#each studio.currentDialectObj.keywords.slice(0, 6) as kw (kw)}
                <span class="text-xs px-2 py-0.5 rounded-md bg-studio-light-panel dark:bg-studio-panel border border-studio-light-border dark:border-studio-border text-ink-light-secondary dark:text-ink-secondary">
                  {kw}
                </span>
              {/each}
            </div>
          {/if}
        </div>

        <!-- GGML Whisper Model Elevated Dropdown -->
        <div class="space-y-2" use:clickOutside={() => (modelOpen = false)}>
          <div class="flex items-center justify-between">
            <span class="text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary">
              {studio.isEnglish ? 'Whisper model' : 'نموذج Whisper'}
            </span>
            <button
              type="button"
              onclick={() => (studio.showModelManager = true)}
              class="text-xs font-medium text-brand-700 dark:text-brand-400 hover:underline flex items-center gap-1 transition-colors duration-150"
            >
              <Download class="w-3.5 h-3.5" strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'Manage' : 'إدارة'}</span>
            </button>
          </div>

          <div class="relative">
            <button
              type="button"
              onclick={() => {
                dialectOpen = false;
                modelOpen = !modelOpen;
              }}
              aria-expanded={modelOpen}
              class="w-full px-3 py-2.5 rounded-xl border flex items-center justify-between gap-2.5 text-start transition-colors duration-150 {modelOpen
                ? 'border-brand-500/70 bg-studio-light-panel dark:bg-studio-elevated'
                : studio.selectedModelStatus?.downloaded
                  ? 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel hover:border-brand-500/45'
                  : 'border-warn/45 dark:border-warn-dark/45 bg-warn/8 dark:bg-warn-dark/8'}"
            >
              <div class="flex items-center gap-2.5 min-w-0">
                <span class="w-8 h-8 rounded-lg shrink-0 flex items-center justify-center border {studio.selectedModelStatus?.downloaded
                  ? 'bg-brand-500/12 border-brand-500/25 text-brand-600 dark:text-brand-400'
                  : 'bg-warn/12 dark:bg-warn-dark/12 border-warn/30 dark:border-warn-dark/30 text-warn dark:text-warn-dark'}">
                  <Cpu class="w-4 h-4" strokeWidth={1.5} />
                </span>
                <div class="min-w-0">
                  <div class="text-[13px] font-medium text-ink-light dark:text-ink truncate">
                    {studio.selectedModelStatus
                      ? studio.isEnglish
                        ? studio.selectedModelStatus.nameEn
                        : studio.selectedModelStatus.nameAr
                      : studio.modelId}
                  </div>
                  <div class="text-xs flex items-center gap-1.5 mt-0.5">
                    {#if studio.selectedModelStatus?.downloaded}
                      <span class="inline-flex items-center gap-1.5 text-brand-700 dark:text-brand-400 font-medium">
                        <span class="w-1.5 h-1.5 rounded-full bg-brand-500"></span>
                        {studio.isEnglish ? 'Ready' : 'جاهز'}
                      </span>
                      <bdi dir="ltr" class="font-mono tabular-nums text-ink-light-muted dark:text-ink-muted">
                        · {studio.selectedModelStatus.ramEstimate}
                      </bdi>
                    {:else}
                      <span class="text-warn dark:text-warn-dark font-medium">
                        {studio.isEnglish ? 'Download required' : 'يحتاج تحميل'}
                      </span>
                    {/if}
                  </div>
                </div>
              </div>
              <ChevronDown
                class="w-4 h-4 shrink-0 transition-transform duration-150 {modelOpen
                  ? 'rotate-180 text-brand-600 dark:text-brand-400'
                  : 'text-ink-light-muted dark:text-ink-muted'}"
                strokeWidth={1.5}
              />
            </button>

            {#if modelOpen && studio.modelsCatalog}
              <div class="studio-popover absolute inset-x-0 mt-2 rounded-xl overflow-hidden z-40">
                <div class="px-3 py-2 border-b border-studio-light-border dark:border-studio-border bg-studio-light-bg/70 dark:bg-studio-chrome/60 flex items-center justify-between text-xs">
                  <span class="text-ink-light-muted dark:text-ink-muted">
                    {studio.isEnglish ? 'GGML models' : 'نماذج GGML'}
                    (<bdi dir="ltr" class="font-mono tabular-nums">{downloadedModelCount}/{studio.modelsCatalog.models.length}</bdi>)
                  </span>
                  <button
                    type="button"
                    onclick={() => {
                      modelOpen = false;
                      studio.showModelManager = true;
                    }}
                    class="text-brand-700 dark:text-brand-400 font-medium hover:underline"
                  >
                    {studio.isEnglish ? 'Download' : 'تحميل'}
                  </button>
                </div>
                <div class="max-h-64 overflow-y-auto p-1.5 space-y-0.5">
                  {#each studio.modelsCatalog.models as m (m.id)}
                    {@const isSel = studio.modelId === m.id}
                    <button
                      type="button"
                      onclick={() => {
                        studio.modelId = m.id;
                        studio.persistConfig();
                        modelOpen = false;
                      }}
                      class="w-full px-2.5 py-2 rounded-lg text-start flex items-center justify-between gap-2 text-[13px] transition-colors duration-150 {isSel
                        ? 'bg-brand-500/14 text-ink-light dark:text-ink font-medium'
                        : 'text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink'}"
                    >
                      <div class="min-w-0 flex-1">
                        <div class="truncate flex items-center gap-1.5">
                          <span class="truncate">{studio.isEnglish ? m.nameEn : m.nameAr}</span>
                          {#if isSel}
                            <Check class="w-4 h-4 text-brand-600 dark:text-brand-400 shrink-0" strokeWidth={1.75} />
                          {/if}
                        </div>
                        <div dir="ltr" class="text-xs font-mono tabular-nums text-ink-light-muted dark:text-ink-muted mt-0.5">
                          {m.estimatedMb} MB · RAM {m.ramEstimate}
                        </div>
                      </div>
                      {#if m.downloaded}
                        <span class="studio-badge-brand shrink-0">
                          {studio.isEnglish ? 'Ready' : 'جاهز'}
                        </span>
                      {:else}
                        <span class="text-xs font-mono px-2 py-0.5 rounded bg-studio-light-panel dark:bg-studio-bg text-ink-light-muted dark:text-ink-muted shrink-0">
                          {studio.isEnglish ? 'Get' : 'تحميل'}
                        </span>
                      {/if}
                    </button>
                  {/each}
                </div>
              </div>
            {/if}
          </div>
        </div>

        <!-- CPU Speed / Accuracy Preset -->
        <div class="space-y-2">
          <span class="text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary">
            {studio.isEnglish ? 'Speed preset' : 'السرعة والدقة'}
          </span>
          <div class="grid grid-cols-3 gap-1 p-1 rounded-xl bg-studio-light-panel dark:bg-studio-bg border border-studio-light-border dark:border-studio-border">
            {#each presets as p (p.id)}
              <button
                type="button"
                onclick={() => {
                  studio.speedPreset = p.id;
                  studio.persistConfig();
                }}
                class="h-8 rounded-lg text-[13px] font-medium transition-colors duration-150 {studio.speedPreset === p.id
                  ? 'studio-active-surface text-brand-700 dark:text-brand-400'
                  : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
              >
                {studio.isEnglish ? p.en : p.ar}
              </button>
            {/each}
          </div>
        </div>

        <!-- Audio Enhancement (DSP) Card -->
        <div class="space-y-2">
          <div class="flex items-center justify-between">
            <span class="text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary">
              {studio.isEnglish ? 'Audio enhancement' : 'تحسين الصوت'}
            </span>
            <button
              type="button"
              onclick={() => (studio.showAudioEnhanceModal = true)}
              class="text-xs font-medium text-support dark:text-support-dark hover:underline transition-colors duration-150"
            >
              {studio.isEnglish ? 'Tune / Export' : 'ضبط / تصدير'}
            </button>
          </div>

          <div
            class="rounded-xl border p-3 flex items-center justify-between gap-2 transition-colors duration-150 {studio.enhanceBeforeTranscribe
              ? 'border-support/40 dark:border-support-dark/40 bg-support/10 dark:bg-support-dark/10'
              : 'border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel'}"
          >
            <button
              type="button"
              onclick={() => (studio.showAudioEnhanceModal = true)}
              class="flex items-center gap-2.5 min-w-0 flex-1 text-start"
            >
              <span class="w-8 h-8 rounded-lg shrink-0 flex items-center justify-center border {studio.enhanceBeforeTranscribe
                ? 'bg-support/15 dark:bg-support-dark/15 border-support/30 dark:border-support-dark/30 text-support dark:text-support-dark'
                : 'bg-studio-light-panel dark:bg-studio-elevated border-studio-light-border dark:border-studio-border text-ink-light-muted dark:text-ink-muted'}">
                <AudioWaveform class="w-4 h-4" strokeWidth={1.5} />
              </span>
              <div class="min-w-0">
                <div class="text-[13px] font-medium text-ink-light dark:text-ink truncate">
                  {studio.enhanceBeforeTranscribe
                    ? studio.isEnglish
                      ? 'Pre-transcribe DSP on'
                      : 'التحسين قبل التفريغ مفعّل'
                    : studio.isEnglish
                      ? 'DSP off'
                      : 'التحسين متوقف'}
                </div>
                <div dir="ltr" class="text-xs font-mono tabular-nums text-ink-light-muted dark:text-ink-muted truncate">
                  {Math.round(studio.enhanceParams.hpfHz)} Hz · {Math.round(studio.enhanceParams.denoiseStrength * 100)}% · {studio.enhanceParams.targetLufs.toFixed(0)} LUFS{studio.enhanceParams.adaptiveEq ? ' · EQ' : ''}
                </div>
              </div>
            </button>

            <input
              type="checkbox"
              checked={studio.enhanceBeforeTranscribe}
              onchange={(e) => studio.setEnhanceBeforeTranscribe(e.currentTarget.checked)}
              title={studio.isEnglish ? 'Enable enhancement before transcription' : 'تفعيل تحسين الصوت قبل التفريغ'}
              aria-label="Enable audio enhancement before transcription"
              class="rounded cursor-pointer shrink-0"
            />
          </div>
        </div>

        <!-- Extra Keywords -->
        <div class="space-y-2">
          <label for="rail-keywords" class="block text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary">
            {studio.isEnglish ? 'Custom vocabulary' : 'مصطلحات خاصة'}
          </label>
          <input
            id="rail-keywords"
            type="text"
            value={studio.extraKeywords}
            oninput={(e) => {
              studio.extraKeywords = e.currentTarget.value;
              studio.persistConfig();
            }}
            placeholder={studio.isEnglish ? 'Names, brands, places' : 'أسماء، مدن، مصطلحات'}
            class="w-full h-9 rounded-lg bg-studio-light-bg dark:bg-studio-panel border border-studio-light-border dark:border-studio-border px-3 text-[13px] text-ink-light dark:text-ink placeholder:text-ink-light-muted dark:placeholder:text-ink-muted focus:outline-none focus:border-brand-500 select-text"
          />
        </div>
      </div>

      <!-- Sticky Bottom Action Footer -->
      <div class="shrink-0 p-3 border-t border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg space-y-2">
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => void studio.startTranscription()}
            disabled={!studio.canTranscribe}
            class="btn-primary flex-1 h-9 px-3 rounded-lg font-medium text-[13px] disabled:opacity-40 disabled:cursor-not-allowed flex items-center justify-center gap-2 min-w-0"
          >
            {#if !studio.isTranscribing}
              <Zap class="w-4 h-4 shrink-0" strokeWidth={1.5} />
              <span class="truncate">
                {studio.cues.length > 0
                  ? studio.isEnglish
                    ? 'Re-transcribe'
                    : 'إعادة التفريغ'
                  : studio.isEnglish
                    ? 'Start transcription'
                    : 'بدء التفريغ المحلي'}
              </span>
            {:else}
              <Loader2 class="w-4 h-4 animate-spin shrink-0" strokeWidth={1.5} />
              <bdi dir="ltr" class="font-mono text-xs tabular-nums">{studio.progressPct}%</bdi>
              {#if studio.liveRtf > 0}
                <bdi dir="ltr" class="font-mono text-xs tabular-nums opacity-75">{studio.liveRtf}x</bdi>
              {/if}
            {/if}
          </button>

          {#if studio.isTranscribing}
            <button
              type="button"
              onclick={() => void studio.stopTranscription()}
              disabled={studio.isStoppingTranscription}
              class="h-9 px-3 rounded-lg font-medium text-[13px] border flex items-center gap-2 shrink-0 transition-colors duration-150 {studio.isStoppingTranscription
                ? 'bg-warn/12 border-warn/40 text-warn dark:text-warn-dark cursor-wait'
                : 'bg-err/10 dark:bg-err-dark/15 hover:bg-err dark:hover:bg-err-dark text-err dark:text-err-dark hover:text-white border-err/30 dark:border-err-dark/30'}"
              title={studio.isEnglish ? 'Stop and keep cues' : 'إيقاف والاحتفاظ بالأسطر'}
            >
              {#if studio.isStoppingTranscription}
                <Loader2 class="w-4 h-4 animate-spin shrink-0" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Stopping' : 'إيقاف'}</span>
              {:else}
                <Square class="w-4 h-4 shrink-0" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Stop' : 'إيقاف'}</span>
              {/if}
            </button>
          {/if}
        </div>

        {#if studio.isTranscribing}
          <div class="space-y-1">
            <div class="studio-progress w-full h-1.5 bg-studio-light-panel dark:bg-studio-elevated">
              <div
                class="studio-progress-fill {studio.isStoppingTranscription ? 'bg-warn dark:bg-warn-dark' : 'bg-brand-500'}"
                style="transform: scaleX({Math.max(0.04, Math.min(1, studio.progressPct / 100))})"
              ></div>
            </div>
            {#if studio.progressMsg}
              <div class="text-xs truncate {studio.isStoppingTranscription ? 'text-warn dark:text-warn-dark font-medium' : 'text-ink-light-muted dark:text-ink-muted'}">
                {studio.progressMsg}
              </div>
            {/if}
          </div>
        {/if}

        <div class="grid grid-cols-2 gap-2">
          <button
            type="button"
            onclick={() => void studio.pickAndImportSrt()}
            class="btn-secondary h-8 px-2 rounded-lg text-xs font-medium flex items-center justify-center gap-1.5"
          >
            <Upload class="w-4 h-4 text-brand-600 dark:text-brand-400 shrink-0" strokeWidth={1.5} />
            <span class="truncate">{studio.isEnglish ? 'Import SRT' : 'استيراد SRT'}</span>
          </button>
          <button
            type="button"
            onclick={() => void studio.openTtsStudio()}
            class="btn-support h-8 px-2 rounded-lg text-xs font-medium flex items-center justify-center gap-1.5"
          >
            <Volume2 class="w-4 h-4 shrink-0" strokeWidth={1.5} />
            <span class="truncate">{studio.isEnglish ? 'Voiceover' : 'استوديو الصوت'}</span>
          </button>
        </div>

        <button
          type="button"
          onclick={() => void studio.createBlankProject()}
          class="w-full h-8 px-2 rounded-lg text-xs font-medium text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated border border-studio-light-border dark:border-studio-border flex items-center justify-center gap-2 transition-colors duration-150"
        >
          <FilePlus2 class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'New blank project' : 'مشروع فارغ جديد'}</span>
        </button>
      </div>

    <!-- TAB 2: RECENT PROJECTS -->
    {:else if studio.leftRailTab === 'projects'}
      <div class="flex-1 flex flex-col overflow-hidden p-3 space-y-3">
        <input
          type="text"
          bind:value={projectFilter}
          placeholder={studio.isEnglish ? 'Search' : 'بحث'}
          class="w-full h-8 rounded-lg bg-studio-light-bg dark:bg-studio-panel border border-studio-light-border dark:border-studio-border px-3 text-[13px] text-ink-light dark:text-ink placeholder:text-ink-light-muted dark:placeholder:text-ink-muted focus:outline-none focus:border-brand-500 select-text"
        />

        <div class="flex-1 overflow-y-auto space-y-1">
          {#if filteredProjects.length === 0}
            <div class="py-8 text-center text-[13px] text-ink-light-muted dark:text-ink-muted">
              {studio.isEnglish ? 'No matching projects' : 'لا توجد مشاريع مطابقة'}
            </div>
          {:else}
            {#each filteredProjects as prj (prj.id)}
              {@const prjIsTts = prj.projectType === 'tts'}
              {@const isPrjActive = prjIsTts ? studio.activeTtsProject?.id === prj.id : studio.activeProject?.id === prj.id}
              <div
                role="button"
                tabindex="0"
                onclick={() => void studio.openProject(prj.id)}
                onkeydown={(e) => {
                  if (e.key === 'Enter') void studio.openProject(prj.id);
                }}
                class="group p-2.5 rounded-lg border transition-colors duration-150 cursor-pointer flex items-center justify-between gap-2 {isPrjActive
                  ? 'border-brand-500/50 bg-brand-500/10'
                  : 'border-transparent hover:border-studio-light-border dark:hover:border-studio-border hover:bg-studio-light-panel dark:hover:bg-studio-panel'}"
              >
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-2 min-w-0">
                    {#if prjIsTts}
                      <bdi dir="ltr" class="studio-badge-support shrink-0">TTS</bdi>
                    {/if}
                    <div class="text-[13px] font-medium text-ink-light dark:text-ink truncate">
                      <bdi>{prj.title}</bdi>
                    </div>
                  </div>
                  <div class="text-xs text-ink-light-muted dark:text-ink-muted flex items-center gap-2 mt-0.5 font-mono tabular-nums" dir="ltr">
                    {#if prjIsTts}
                      <span>{prj.ttsPayload?.text?.trim().length ?? 0} ch</span>
                    {:else}
                      <span>{prj.cueCount} cues</span>
                    {/if}
                    {#if prj.mediaDuration > 0}
                      <span>· {formatPlayerTime(prj.mediaDuration)}</span>
                    {/if}
                    {#if prj.exports.length > 0}
                      <span class="text-brand-700 dark:text-brand-400">· {prj.exports.length} exp</span>
                    {/if}
                  </div>
                </div>
                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    void studio.deleteProjectById(prj.id);
                  }}
                  class="opacity-0 group-hover:opacity-100 p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark transition-opacity duration-150"
                  aria-label="Delete project"
                >
                  <Trash2 class="w-4 h-4" strokeWidth={1.5} />
                </button>
              </div>
            {/each}
          {/if}
        </div>
      </div>

    <!-- TAB 3: BATCH QUEUE -->
    {:else}
      <div class="flex-1 flex flex-col overflow-hidden">
        <div class="p-3 border-b border-studio-light-border dark:border-studio-border space-y-3">
          <div class="flex items-center justify-between gap-2">
            <button
              type="button"
              onclick={() => void studio.pickAndEnqueueBatch()}
              class="btn-secondary flex-1 h-8 px-3 rounded-lg text-xs font-medium flex items-center justify-center gap-1.5"
            >
              <Plus class="w-4 h-4 text-brand-600 dark:text-brand-400" strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'Add files' : 'إضافة ملفات'}</span>
            </button>
            {#if studio.batchItems.some((i) => i.status !== 'pending' && i.status !== 'running')}
              <button
                type="button"
                onclick={() => void studio.clearFinishedBatch()}
                class="h-8 px-2.5 rounded-lg text-xs font-medium text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
              >
                {studio.isEnglish ? 'Clear done' : 'تنظيف'}
              </button>
            {/if}
          </div>

          <label class="flex items-center justify-between gap-2 text-xs text-ink-light-secondary dark:text-ink-secondary cursor-pointer">
            <span>{studio.isEnglish ? 'Auto-export SRT beside media' : 'تصدير SRT تلقائياً بجانب الملف'}</span>
            <input
              type="checkbox"
              checked={studio.autoExportBatchSrt}
              onchange={(e) => {
                studio.autoExportBatchSrt = e.currentTarget.checked;
                studio.persistConfig();
              }}
              class="rounded"
            />
          </label>

          <div class="flex items-center justify-between gap-2 text-xs text-ink-light-secondary dark:text-ink-secondary">
            <label class="flex items-center gap-2 cursor-pointer min-w-0">
              <input
                type="checkbox"
                checked={studio.enhanceBeforeTranscribe}
                onchange={(e) => studio.setEnhanceBeforeTranscribe(e.currentTarget.checked)}
                class="rounded"
              />
              <span class="truncate">
                {studio.isEnglish ? 'Enhance audio first' : 'تحسين الصوت قبل التفريغ'}
              </span>
            </label>
            <button
              type="button"
              onclick={() => (studio.showAudioEnhanceModal = true)}
              class="text-xs font-medium text-support dark:text-support-dark hover:underline shrink-0"
            >
              {studio.isEnglish ? 'Tune' : 'ضبط'}
            </button>
          </div>
        </div>

        <div class="flex-1 overflow-y-auto p-3 space-y-2">
          {#if studio.batchItems.length === 0}
            <div class="py-12 text-center text-[13px] text-ink-light-muted dark:text-ink-muted space-y-2">
              <Layers class="w-4 h-4 mx-auto opacity-60" strokeWidth={1.5} />
              <div>{studio.isEnglish ? 'Batch queue is empty' : 'قائمة الدفعة فارغة'}</div>
              <div class="text-xs">
                {studio.isEnglish ? 'Drop multiple media files anywhere' : 'اسحب عدة ملفات في أي مكان'}
              </div>
            </div>
          {:else}
            {#each studio.batchItems as item (item.id)}
              <div class="rounded-xl border border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-panel p-3 space-y-2 text-xs">
                <div class="flex items-start justify-between gap-2">
                  <div class="min-w-0 flex-1">
                    <div class="font-medium text-[13px] text-ink-light dark:text-ink truncate">
                      <bdi>{item.filename}</bdi>
                    </div>
                    <div class="text-xs font-mono tabular-nums text-ink-light-muted dark:text-ink-muted flex items-center gap-2 mt-0.5" dir="ltr">
                      <span>{item.modelId}</span>
                      <span>· {dialectCode(item.dialectId)}</span>
                      <span>· {item.preset}</span>
                    </div>
                  </div>
                  <div class="flex items-center gap-1 shrink-0">
                    {#if item.status === 'completed'}
                      <CheckCircle2 class="w-4 h-4 text-brand-600 dark:text-brand-400" strokeWidth={1.5} />
                    {:else if item.status === 'failed'}
                      <button
                        type="button"
                        onclick={() => void studio.retryBatchItem(item.id)}
                        class="p-1 rounded text-warn dark:text-warn-dark hover:bg-warn/10"
                        title={studio.isEnglish ? 'Retry' : 'إعادة المحاولة'}
                      >
                        <RefreshCw class="w-4 h-4" strokeWidth={1.5} />
                      </button>
                      <XCircle class="w-4 h-4 text-err dark:text-err-dark" strokeWidth={1.5} />
                    {:else if item.status === 'running'}
                      <Loader2 class="w-4 h-4 text-brand-600 dark:text-brand-400 animate-spin" strokeWidth={1.5} />
                    {/if}
                    {#if item.status !== 'running'}
                      <button
                        type="button"
                        onclick={() => void studio.removeBatchItem(item.id)}
                        class="p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark"
                        aria-label="Remove item"
                      >
                        <X class="w-4 h-4" strokeWidth={1.5} />
                      </button>
                    {/if}
                  </div>
                </div>

                {#if item.status === 'running'}
                  <div class="studio-progress w-full h-1.5 bg-studio-light-panel dark:bg-studio-bg">
                    <div
                      class="studio-progress-fill bg-brand-500"
                      style="transform: scaleX({Math.max(0.04, Math.min(1, item.progress / 100))})"
                    ></div>
                  </div>
                {/if}

                {#if item.errorMsg}
                  <div class="text-xs text-err dark:text-err-dark break-words">{item.errorMsg}</div>
                {/if}

                {#if item.projectId}
                  <button
                    type="button"
                    onclick={() => item.projectId && void studio.openProject(item.projectId)}
                    class="text-xs font-medium text-brand-700 dark:text-brand-400 hover:underline inline-flex items-center gap-1"
                  >
                    <span>{studio.isEnglish ? 'Open in editor' : 'فتح في المحرر'}</span>
                    <ArrowRight class="w-4 h-4 icon-directional" strokeWidth={1.5} />
                  </button>
                {/if}
              </div>
            {/each}
          {/if}
        </div>

        <div class="shrink-0 p-3 border-t border-studio-light-border dark:border-studio-border">
          {#if !studio.batchRunning}
            <button
              type="button"
              onclick={() => void studio.startBatchQueue()}
              disabled={studio.pendingBatchCount === 0 || studio.isTranscribing}
              class="btn-primary w-full h-9 rounded-lg font-medium text-[13px] disabled:opacity-40 flex items-center justify-center gap-2"
            >
              <Play class="w-4 h-4" strokeWidth={1.5} />
              <span>
                {studio.isEnglish ? 'Start queue' : 'تشغيل القائمة'}
                (<bdi dir="ltr" class="font-mono tabular-nums">{studio.pendingBatchCount}</bdi>)
              </span>
            </button>
          {:else}
            <button
              type="button"
              onclick={() => void studio.stopBatchQueue()}
              disabled={studio.batchStopping}
              class="w-full h-9 rounded-lg font-medium text-[13px] flex items-center justify-center gap-2 transition-colors duration-150 {studio.batchStopping
                ? 'bg-warn/12 text-warn dark:text-warn-dark border border-warn/40 cursor-wait'
                : 'text-white bg-err dark:bg-err-dark hover:opacity-90'}"
            >
              {#if studio.batchStopping}
                <Loader2 class="w-4 h-4 animate-spin" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Stopping queue' : 'جاري إيقاف القائمة'}</span>
              {:else}
                <Square class="w-4 h-4" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Stop queue' : 'إيقاف القائمة'}</span>
              {/if}
            </button>
          {/if}
        </div>
      </div>
    {/if}
  </aside>
{/if}
