<script lang="ts">
  import {
    AlertTriangle,
    AudioWaveform,
    CheckCircle2,
    ChevronDown,
    Clock,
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
    X,
    XCircle,
    Zap,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { formatBytes, formatPlayerTime } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';
  import { revealInFileManager } from '../../lib/tauri';
  import type { SpeedPreset } from '../../lib/types';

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
</script>

{#if studio.leftRailOpen}
  <aside
    style="width: {studio.leftRailWidth}px"
    class="shrink-0 border-e border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-chrome flex flex-col overflow-hidden"
  >
    <!-- 3-Tab Rail Header -->
    <div class="shrink-0 p-2 border-b border-studio-light-border dark:border-studio-border grid grid-cols-3 gap-1 bg-slate-50/70 dark:bg-studio-bg/50">
      <button
        type="button"
        onclick={() => (studio.leftRailTab = 'studio')}
        class="py-1.5 px-2 rounded-lg text-xs font-bold flex items-center justify-center gap-1.5 transition {studio.leftRailTab === 'studio'
          ? 'bg-white dark:bg-studio-elevated text-slate-900 dark:text-white shadow-xs border border-slate-200/80 dark:border-studio-border-strong'
          : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-200'}"
      >
        <Sliders class="w-3.5 h-3.5" />
        <span>{studio.isEnglish ? 'Studio' : 'الاستوديو'}</span>
      </button>

      <button
        type="button"
        onclick={() => (studio.leftRailTab = 'projects')}
        class="py-1.5 px-2 rounded-lg text-xs font-bold flex items-center justify-center gap-1.5 transition {studio.leftRailTab === 'projects'
          ? 'bg-white dark:bg-studio-elevated text-slate-900 dark:text-white shadow-xs border border-slate-200/80 dark:border-studio-border-strong'
          : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-200'}"
      >
        <Clock class="w-3.5 h-3.5" />
        <span>{studio.isEnglish ? 'Projects' : 'المشاريع'}</span>
      </button>

      <button
        type="button"
        onclick={() => (studio.leftRailTab = 'batch')}
        class="py-1.5 px-2 rounded-lg text-xs font-bold flex items-center justify-center gap-1.5 transition relative {studio.leftRailTab === 'batch'
          ? 'bg-white dark:bg-studio-elevated text-slate-900 dark:text-white shadow-xs border border-slate-200/80 dark:border-studio-border-strong'
          : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-200'}"
      >
        <Layers class="w-3.5 h-3.5" />
        <span>{studio.isEnglish ? 'Batch' : 'الدفعة'}</span>
        {#if studio.pendingBatchCount > 0}
          <span dir="ltr" class="text-[10px] font-mono px-1 rounded-full bg-brand-600 text-white">
            {studio.pendingBatchCount}
          </span>
        {/if}
      </button>
    </div>

    <!-- TAB 1: STUDIO CONFIG -->
    {#if studio.leftRailTab === 'studio'}
      <div class="flex-1 overflow-y-auto p-3.5 space-y-4">
        <!-- Media Source Card -->
        <div class="space-y-2">
          <div class="flex items-center justify-between">
            <span class="text-[11px] font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">
              {studio.isEnglish ? 'Media Source' : 'ملف الوسائط'}
            </span>
            {#if studio.mediaPath && !studio.isTranscribing}
              <button
                type="button"
                onclick={() => void studio.clearCurrentMedia()}
                class="text-xs font-bold text-red-500 hover:underline flex items-center gap-1"
              >
                <Trash2 class="w-3 h-3" />
                <span>{studio.isEnglish ? 'Clear' : 'إزالة'}</span>
              </button>
            {/if}
          </div>

          {#if !studio.mediaPath}
            <button
              type="button"
              onclick={() => void studio.pickAndOpenMedia()}
              class="w-full border-2 border-dashed border-slate-300 dark:border-studio-border-strong hover:border-brand-500/70 rounded-xl p-4 flex flex-col items-center justify-center gap-2 bg-slate-50/70 dark:bg-studio-panel/60 transition"
            >
              <div class="w-9 h-9 rounded-lg bg-brand-500/10 text-brand-500 flex items-center justify-center">
                <FolderOpen class="w-4 h-4" />
              </div>
              <span class="text-xs font-bold text-slate-600 dark:text-slate-300">
                {studio.isEnglish ? 'Open Video or Audio File' : 'اختر ملف فيديو أو صوت'}
              </span>
            </button>
          {:else}
            <div class="rounded-xl border border-slate-200 dark:border-studio-border bg-slate-50/80 dark:bg-studio-panel p-3 space-y-2.5">
              <div class="flex items-start gap-2.5 min-w-0">
                <div class="w-8 h-8 rounded-lg shrink-0 flex items-center justify-center {studio.hasVideo ? 'bg-brand-500/15 text-brand-500' : 'bg-emerald-500/15 text-emerald-500'}">
                  {#if studio.hasVideo}
                    <Film class="w-4 h-4" />
                  {:else}
                    <FileAudio class="w-4 h-4" />
                  {/if}
                </div>
                <div class="min-w-0 flex-1">
                  <div class="text-xs font-bold text-slate-800 dark:text-slate-100 truncate" dir="auto">
                    {studio.probedInfo?.filename || studio.activeProject?.mediaFilename}
                  </div>
                  <div class="text-[11px] text-slate-400 flex items-center gap-1.5 flex-wrap mt-0.5 font-mono" dir="ltr">
                    {#if studio.duration > 0}
                      <span class="text-brand-500 font-bold">{formatPlayerTime(studio.duration)}</span>
                    {/if}
                    {#if studio.probedInfo?.sizeBytes}
                      <span>· {formatBytes(studio.probedInfo.sizeBytes)}</span>
                    {/if}
                    {#if studio.probedInfo?.codecName}
                      <span class="uppercase">· {studio.probedInfo.codecName}</span>
                    {/if}
                  </div>
                </div>
              </div>

              {#if studio.mediaError}
                <div class="text-[11px] text-amber-500 font-bold flex items-center gap-1">
                  <AlertTriangle class="w-3.5 h-3.5 shrink-0" />
                  <span>{studio.isEnglish ? 'File moved or missing on disk' : 'الملف غير موجود في مساره الأصلي'}</span>
                </div>
              {/if}

              <div class="grid grid-cols-2 gap-1.5">
                <button
                  type="button"
                  onclick={() => void studio.pickAndOpenMedia()}
                  class="py-1.5 px-2 rounded-lg text-xs font-bold bg-white dark:bg-studio-elevated border border-slate-200 dark:border-studio-border-strong text-slate-700 dark:text-slate-200 hover:border-brand-500/50 transition"
                >
                  {studio.isEnglish ? 'Change' : 'تغيير'}
                </button>
                <button
                  type="button"
                  onclick={() => studio.mediaPath && void revealInFileManager(studio.mediaPath)}
                  class="py-1.5 px-2 rounded-lg text-xs font-bold bg-white dark:bg-studio-elevated border border-slate-200 dark:border-studio-border-strong text-slate-600 dark:text-slate-300 hover:border-brand-500/50 flex items-center justify-center gap-1 transition"
                >
                  <ExternalLink class="w-3 h-3" />
                  <span>{studio.isEnglish ? 'Reveal' : 'المجلد'}</span>
                </button>
              </div>
            </div>
          {/if}
        </div>

        <!-- Spoken Dialect Popover -->
        <div class="space-y-1.5" use:clickOutside={() => (dialectOpen = false)}>
          <div class="flex items-center justify-between">
            <span class="text-[11px] font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">
              {studio.isEnglish ? 'Arabic Dialect' : 'اللهجة العربية'}
            </span>
            <button
              type="button"
              onclick={() => (studio.showSettingsModal = true)}
              class="text-xs font-bold text-brand-600 dark:text-brand-400 hover:underline"
            >
              {studio.isEnglish ? 'Edit Prompt' : 'تعديل التهيئة'}
            </button>
          </div>

          <div class="relative">
            <button
              type="button"
              onclick={() => (dialectOpen = !dialectOpen)}
              class="w-full p-2.5 rounded-xl bg-slate-50 dark:bg-studio-panel border border-slate-200 dark:border-studio-border hover:border-brand-500/50 flex items-center justify-between text-start transition"
            >
              <div class="flex items-center gap-2 min-w-0">
                <span class="text-lg shrink-0">{studio.currentDialectObj.flag}</span>
                <div class="min-w-0">
                  <div class="font-bold text-xs text-slate-800 dark:text-slate-100 truncate">
                    {studio.isEnglish ? studio.currentDialectObj.name_en : studio.currentDialectObj.name_ar}
                  </div>
                  <div class="text-[11px] text-slate-400 truncate">{studio.currentDialectObj.region}</div>
                </div>
              </div>
              <ChevronDown class="w-4 h-4 text-slate-400 shrink-0" />
            </button>

            {#if dialectOpen}
              <div class="absolute inset-x-0 mt-1.5 max-h-60 overflow-y-auto rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl py-1 z-40">
                {#each studio.dialects as d (d.id)}
                  <button
                    type="button"
                    onclick={() => {
                      studio.selectDialect(d.id);
                      dialectOpen = false;
                    }}
                    class="w-full px-3 py-2 text-start flex items-center justify-between gap-2 text-xs transition {studio.selectedDialect === d.id
                      ? 'bg-brand-500/10 text-brand-600 dark:text-brand-400 font-bold'
                      : 'text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
                  >
                    <div class="flex items-center gap-2 min-w-0">
                      <span>{d.flag}</span>
                      <span class="truncate">{studio.isEnglish ? d.name_en : d.name_ar}</span>
                    </div>
                    {#if studio.selectedDialect === d.id}
                      <CheckCircle2 class="w-3.5 h-3.5 text-brand-500 shrink-0" />
                    {/if}
                  </button>
                {/each}
              </div>
            {/if}
          </div>

          {#if studio.currentDialectObj.keywords.length > 0}
            <div class="flex flex-wrap gap-1 pt-0.5">
              {#each studio.currentDialectObj.keywords.slice(0, 7) as kw (kw)}
                <span class="text-[11px] px-1.5 py-0.5 rounded-md bg-slate-100 dark:bg-studio-panel border border-slate-200/80 dark:border-studio-border text-slate-600 dark:text-slate-300">
                  {kw}
                </span>
              {/each}
            </div>
          {/if}
        </div>

        <!-- GGML Whisper Model Custom Popover -->
        <div class="space-y-1.5" use:clickOutside={() => (modelOpen = false)}>
          <div class="flex items-center justify-between">
            <span class="text-[11px] font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">
              {studio.isEnglish ? 'Whisper GGML Model' : 'نموذج Whisper المحلي'}
            </span>
            <button
              type="button"
              onclick={() => (studio.showModelManager = true)}
              class="text-xs font-bold text-brand-600 dark:text-brand-400 hover:underline flex items-center gap-1"
            >
              <Download class="w-3 h-3" />
              <span>{studio.isEnglish ? 'Manage' : 'إدارة'}</span>
            </button>
          </div>

          <div class="relative">
            <button
              type="button"
              onclick={() => (modelOpen = !modelOpen)}
              class="w-full p-2.5 rounded-xl bg-slate-50 dark:bg-studio-panel border flex items-center justify-between text-start transition {studio.selectedModelStatus?.downloaded
                ? 'border-slate-200 dark:border-studio-border hover:border-brand-500/50'
                : 'border-amber-500/40 bg-amber-500/5'}"
            >
              <div class="min-w-0">
                <div class="text-xs font-bold text-slate-800 dark:text-slate-100 truncate">
                  {studio.selectedModelStatus
                    ? studio.isEnglish
                      ? studio.selectedModelStatus.nameEn
                      : studio.selectedModelStatus.nameAr
                    : studio.modelId}
                </div>
                <div class="text-[11px] flex items-center gap-1.5 mt-0.5">
                  {#if studio.selectedModelStatus?.downloaded}
                    <span class="text-emerald-500 font-bold">
                      {studio.isEnglish ? '✓ Ready offline' : '✓ جاهز محلياً'}
                    </span>
                    <span dir="ltr" class="font-mono text-slate-400">
                      · {studio.selectedModelStatus.ramEstimate}
                    </span>
                  {:else}
                    <span class="text-amber-500 font-bold">
                      {studio.isEnglish ? 'Not downloaded yet' : 'غير محمّل بعد'}
                    </span>
                  {/if}
                </div>
              </div>
              <ChevronDown class="w-4 h-4 text-slate-400 shrink-0" />
            </button>

            {#if modelOpen && studio.modelsCatalog}
              <div class="absolute inset-x-0 mt-1.5 max-h-64 overflow-y-auto rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl py-1 z-40">
                {#each studio.modelsCatalog.models as m (m.id)}
                  <button
                    type="button"
                    onclick={() => {
                      studio.modelId = m.id;
                      studio.persistConfig();
                      modelOpen = false;
                    }}
                    class="w-full px-3 py-2 text-start flex items-center justify-between gap-2 text-xs transition {studio.modelId === m.id
                      ? 'bg-brand-500/10 text-brand-600 dark:text-brand-400 font-bold'
                      : 'text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
                  >
                    <div class="min-w-0">
                      <div class="truncate">{studio.isEnglish ? m.nameEn : m.nameAr}</div>
                      <div dir="ltr" class="text-[10px] font-mono text-slate-400">
                        {m.estimatedMb} MB · RAM {m.ramEstimate}
                      </div>
                    </div>
                    {#if m.downloaded}
                      <span class="text-[10px] px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-500 font-bold shrink-0">
                        {studio.isEnglish ? 'Ready' : 'جاهز'}
                      </span>
                    {:else}
                      <span class="text-[10px] px-1.5 py-0.5 rounded bg-slate-200 dark:bg-studio-elevated text-slate-400 shrink-0">
                        {studio.isEnglish ? 'Download' : 'تحميل'}
                      </span>
                    {/if}
                  </button>
                {/each}
              </div>
            {/if}
          </div>
        </div>

        <!-- CPU Speed / Accuracy Preset -->
        <div class="space-y-1.5">
          <span class="text-[11px] font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">
            {studio.isEnglish ? 'Speed / Quality Preset' : 'نمط السرعة والدقة'}
          </span>
          <div class="grid grid-cols-3 gap-1 p-1 rounded-xl bg-slate-100 dark:bg-studio-bg border border-slate-200 dark:border-studio-border">
            {#each presets as p (p.id)}
              <button
                type="button"
                onclick={() => {
                  studio.speedPreset = p.id;
                  studio.persistConfig();
                }}
                class="py-1.5 rounded-lg text-xs font-bold transition {studio.speedPreset === p.id
                  ? 'bg-white dark:bg-studio-elevated text-brand-600 dark:text-brand-400 shadow-xs'
                  : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-200'}"
              >
                {studio.isEnglish ? p.en : p.ar}
              </button>
            {/each}
          </div>
        </div>

        <!-- Audio Enhancement (DSP) Quick Card -->
        <div class="space-y-1.5">
          <div class="flex items-center justify-between">
            <span class="text-[11px] font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">
              {studio.isEnglish ? 'Audio Enhancement' : 'تحسين الصوت (DSP)'}
            </span>
            <button
              type="button"
              onclick={() => (studio.showAudioEnhanceModal = true)}
              class="text-xs font-bold text-brand-600 dark:text-brand-400 hover:underline"
            >
              {studio.isEnglish ? 'Tune / Export' : 'ضبط / تصدير'}
            </button>
          </div>

          <div
            class="rounded-xl border p-2.5 flex items-center justify-between gap-2 transition {studio.enhanceBeforeTranscribe
              ? 'border-emerald-500/35 bg-emerald-500/8'
              : 'border-slate-200 dark:border-studio-border bg-slate-50 dark:bg-studio-panel'}"
          >
            <button
              type="button"
              onclick={() => (studio.showAudioEnhanceModal = true)}
              class="flex items-center gap-2 min-w-0 flex-1 text-start group"
            >
              <div
                class="w-7 h-7 rounded-lg shrink-0 flex items-center justify-center {studio.enhanceBeforeTranscribe
                  ? 'bg-emerald-500/15 text-emerald-500'
                  : 'bg-slate-200/70 dark:bg-studio-elevated text-slate-500 dark:text-slate-400 group-hover:text-brand-500'}"
              >
                <AudioWaveform class="w-3.5 h-3.5" />
              </div>
              <div class="min-w-0">
                <div class="text-xs font-bold text-slate-800 dark:text-slate-100 truncate">
                  {studio.enhanceBeforeTranscribe
                    ? studio.isEnglish
                      ? 'Pre-Transcribe DSP On'
                      : 'التحسين قبل التفريغ مفعّل'
                    : studio.isEnglish
                      ? 'DSP Off · Export WAV'
                      : 'متوقف · ضبط أو تصدير WAV'}
                </div>
                <div dir="ltr" class="text-[10px] font-mono text-slate-400 truncate">
                  {Math.round(studio.enhanceParams.hpfHz)}Hz · {Math.round(studio.enhanceParams.denoiseStrength * 100)}% · {studio.enhanceParams.targetLufs.toFixed(0)} LUFS{studio.enhanceParams.adaptiveEq ? ' · EQ' : ''}
                </div>
              </div>
            </button>

            <input
              type="checkbox"
              checked={studio.enhanceBeforeTranscribe}
              onchange={(e) => studio.setEnhanceBeforeTranscribe(e.currentTarget.checked)}
              title={studio.isEnglish
                ? 'Enable audio enhancement before transcription'
                : 'تفعيل تحسين الصوت قبل التفريغ'}
              aria-label="Enable audio enhancement before transcription"
              class="rounded border-slate-300 text-emerald-600 focus:ring-emerald-500 cursor-pointer shrink-0"
            />
          </div>
        </div>

        <!-- Extra Keywords -->
        <div class="space-y-1.5">
          <label for="rail-keywords" class="block text-[11px] font-bold text-slate-500 dark:text-slate-400 uppercase tracking-wider">
            {studio.isEnglish ? 'Custom Vocabulary' : 'أسماء أو مصطلحات خاصة'}
          </label>
          <input
            id="rail-keywords"
            type="text"
            value={studio.extraKeywords}
            oninput={(e) => {
              studio.extraKeywords = e.currentTarget.value;
              studio.persistConfig();
            }}
            placeholder={studio.isEnglish ? 'Names, brands, places...' : 'اسم القناة، مدن، مصطلحات...'}
            class="w-full rounded-xl bg-slate-50 dark:bg-studio-panel border border-slate-200 dark:border-studio-border px-3 py-2 text-xs text-slate-800 dark:text-slate-100 focus:outline-none focus:border-brand-500 select-text"
          />
        </div>
      </div>

      <!-- Sticky Bottom Action Footer -->
      <div class="shrink-0 p-3 border-t border-studio-light-border dark:border-studio-border bg-slate-50/70 dark:bg-studio-bg/60 space-y-2">
        <div class="flex items-center gap-1.5">
          <button
            type="button"
            onclick={() => void studio.startTranscription()}
            disabled={!studio.canTranscribe}
            class="flex-1 py-2.5 px-3 rounded-xl font-bold text-xs text-white bg-brand-600 hover:bg-brand-500 disabled:opacity-40 disabled:cursor-not-allowed shadow-sm flex items-center justify-center gap-2 transition min-w-0"
          >
            {#if !studio.isTranscribing}
              <Zap class="w-4 h-4 shrink-0" />
              <span class="truncate">
                {studio.cues.length > 0
                  ? studio.isEnglish
                    ? 'Re-Transcribe (New v)'
                    : 'إعادة التفريغ (نسخة جديدة)'
                  : studio.isEnglish
                    ? 'Start Local Transcription'
                    : 'بدء التفريغ المحلي'}
              </span>
            {:else}
              <Loader2 class="w-4 h-4 animate-spin shrink-0" />
              <span dir="ltr" class="font-mono">{studio.progressPct}%</span>
              {#if studio.liveRtf > 0}
                <span dir="ltr" class="font-mono opacity-80">{studio.liveRtf}x</span>
              {/if}
            {/if}
          </button>

          {#if studio.isTranscribing}
            <button
              type="button"
              onclick={() => void studio.stopTranscription()}
              disabled={studio.isStoppingTranscription}
              class="py-2.5 px-3 rounded-xl font-bold text-xs border flex items-center gap-1.5 shrink-0 transition {studio.isStoppingTranscription
                ? 'bg-amber-500/15 border-amber-500/40 text-amber-500 cursor-wait'
                : 'bg-red-500/15 hover:bg-red-500 text-red-500 hover:text-white border-red-500/30'}"
              title={studio.isEnglish ? 'Stop & keep cues' : 'إيقاف والاحتفاظ بالأسطر'}
            >
              {#if studio.isStoppingTranscription}
                <Loader2 class="w-3.5 h-3.5 animate-spin shrink-0" />
                <span>{studio.isEnglish ? 'Stopping...' : 'جاري الإيقاف...'}</span>
              {:else}
                <Square class="w-3.5 h-3.5 shrink-0" />
                <span>{studio.isEnglish ? 'Stop' : 'إيقاف'}</span>
              {/if}
            </button>
          {/if}
        </div>

        {#if studio.isTranscribing}
          <div class="space-y-1">
            <div class="w-full h-1.5 bg-slate-200 dark:bg-studio-elevated rounded-full overflow-hidden">
              <div
                class="h-full transition-all duration-200 {studio.isStoppingTranscription ? 'bg-amber-500 animate-pulse' : 'bg-brand-500'}"
                style="width: {Math.max(4, studio.progressPct)}%"
              ></div>
            </div>
            {#if studio.progressMsg}
              <div class="text-[11px] truncate {studio.isStoppingTranscription ? 'text-amber-500 font-bold' : 'text-slate-400'}">
                {studio.progressMsg}
              </div>
            {/if}
          </div>
        {/if}

        <div class="grid grid-cols-2 gap-1.5">
          <button
            type="button"
            onclick={() => void studio.pickAndImportSrt()}
            class="py-1.5 px-2 rounded-lg text-xs font-bold text-slate-600 dark:text-slate-300 hover:bg-slate-200/70 dark:hover:bg-studio-elevated border border-slate-200 dark:border-studio-border flex items-center justify-center gap-1.5 transition"
          >
            <Upload class="w-3.5 h-3.5" />
            <span>{studio.isEnglish ? 'Import SRT' : 'استيراد SRT'}</span>
          </button>
          <button
            type="button"
            onclick={() => void studio.createBlankProject()}
            class="py-1.5 px-2 rounded-lg text-xs font-bold text-slate-600 dark:text-slate-300 hover:bg-slate-200/70 dark:hover:bg-studio-elevated border border-slate-200 dark:border-studio-border flex items-center justify-center gap-1.5 transition"
          >
            <FilePlus2 class="w-3.5 h-3.5" />
            <span>{studio.isEnglish ? 'New Blank' : 'مشروع جديد'}</span>
          </button>
        </div>
      </div>

    <!-- TAB 2: RECENT PROJECTS -->
    {:else if studio.leftRailTab === 'projects'}
      <div class="flex-1 flex flex-col overflow-hidden p-3 space-y-2.5">
        <input
          type="text"
          bind:value={projectFilter}
          placeholder={studio.isEnglish ? 'Search projects...' : 'بحث في المشاريع...'}
          class="w-full rounded-lg bg-slate-100 dark:bg-studio-panel border border-slate-200 dark:border-studio-border px-2.5 py-1.5 text-xs focus:outline-none focus:border-brand-500 select-text"
        />

        <div class="flex-1 overflow-y-auto space-y-1.5">
          {#if filteredProjects.length === 0}
            <div class="py-8 text-center text-xs text-slate-400">
              {studio.isEnglish ? 'No projects found.' : 'لا توجد مشاريع مطابقة.'}
            </div>
          {:else}
            {#each filteredProjects as prj (prj.id)}
              <div
                role="button"
                tabindex="0"
                onclick={() => void studio.openProject(prj.id)}
                onkeydown={(e) => {
                  if (e.key === 'Enter') void studio.openProject(prj.id);
                }}
                class="group p-2.5 rounded-xl border transition cursor-pointer flex items-center justify-between gap-2 {studio.activeProject?.id === prj.id
                  ? 'border-brand-500 bg-brand-500/8'
                  : 'border-slate-200/80 dark:border-studio-border bg-slate-50/50 dark:bg-studio-panel/60 hover:border-slate-300 dark:hover:border-studio-border-strong'}"
              >
                <div class="min-w-0 flex-1">
                  <div class="text-xs font-bold text-slate-800 dark:text-slate-100 truncate" dir="auto">
                    {prj.title}
                  </div>
                  <div class="text-[11px] text-slate-400 flex items-center gap-1.5 mt-0.5 font-mono" dir="ltr">
                    <span>{prj.cueCount} cues</span>
                    {#if prj.mediaDuration > 0}
                      <span>· {formatPlayerTime(prj.mediaDuration)}</span>
                    {/if}
                    {#if prj.exports.length > 0}
                      <span class="text-emerald-500 font-bold">· {prj.exports.length} exp</span>
                    {/if}
                  </div>
                </div>
                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    void studio.deleteProjectById(prj.id);
                  }}
                  class="opacity-0 group-hover:opacity-100 p-1 rounded text-slate-400 hover:text-red-500 hover:bg-red-500/10 transition"
                  aria-label="Delete project"
                >
                  <Trash2 class="w-3.5 h-3.5" />
                </button>
              </div>
            {/each}
          {/if}
        </div>
      </div>

    <!-- TAB 3: BATCH QUEUE -->
    {:else}
      <div class="flex-1 flex flex-col overflow-hidden">
        <div class="p-3 border-b border-studio-light-border dark:border-studio-border space-y-2">
          <div class="flex items-center justify-between gap-2">
            <button
              type="button"
              onclick={() => void studio.pickAndEnqueueBatch()}
              class="flex-1 py-1.5 px-2.5 rounded-lg text-xs font-bold bg-slate-100 dark:bg-studio-elevated hover:bg-slate-200 dark:hover:bg-dark-700 text-slate-700 dark:text-slate-200 border border-slate-200 dark:border-studio-border-strong flex items-center justify-center gap-1.5 transition"
            >
              <Plus class="w-3.5 h-3.5" />
              <span>{studio.isEnglish ? 'Add Files' : 'إضافة ملفات'}</span>
            </button>
            {#if studio.batchItems.some((i) => i.status !== 'pending' && i.status !== 'running')}
              <button
                type="button"
                onclick={() => void studio.clearFinishedBatch()}
                class="py-1.5 px-2.5 rounded-lg text-xs font-bold text-slate-500 hover:text-slate-800 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-studio-elevated transition"
              >
                {studio.isEnglish ? 'Clear Done' : 'تنظيف'}
              </button>
            {/if}
          </div>

          <label class="flex items-center justify-between gap-2 text-xs text-slate-600 dark:text-slate-300 cursor-pointer">
            <span>{studio.isEnglish ? 'Auto-export .srt beside video' : 'تصدير .srt تلقائياً بجانب كل فيديو'}</span>
            <input
              type="checkbox"
              checked={studio.autoExportBatchSrt}
              onchange={(e) => {
                studio.autoExportBatchSrt = e.currentTarget.checked;
                studio.persistConfig();
              }}
              class="rounded border-slate-300 text-brand-600 focus:ring-brand-500"
            />
          </label>

          <div class="flex items-center justify-between gap-2 text-xs text-slate-600 dark:text-slate-300">
            <label class="flex items-center gap-1.5 cursor-pointer min-w-0">
              <input
                type="checkbox"
                checked={studio.enhanceBeforeTranscribe}
                onchange={(e) => studio.setEnhanceBeforeTranscribe(e.currentTarget.checked)}
                class="rounded border-slate-300 text-emerald-600 focus:ring-emerald-500"
              />
              <span class="truncate">
                {studio.isEnglish ? 'Enhance audio before transcribing' : 'تحسين الصوت قبل التفريغ'}
              </span>
            </label>
            <button
              type="button"
              onclick={() => (studio.showAudioEnhanceModal = true)}
              class="text-[11px] font-bold text-brand-600 dark:text-brand-400 hover:underline shrink-0"
            >
              {studio.isEnglish ? 'Tune' : 'ضبط'}
            </button>
          </div>
        </div>

        <div class="flex-1 overflow-y-auto p-3 space-y-2">
          {#if studio.batchItems.length === 0}
            <div class="py-10 text-center text-xs text-slate-400 space-y-1">
              <Layers class="w-6 h-6 mx-auto opacity-40" />
              <div>{studio.isEnglish ? 'Batch queue is empty' : 'قائمة الدفعة فارغة'}</div>
              <div class="text-[11px] opacity-80">
                {studio.isEnglish ? 'Drop multiple media files anywhere' : 'اسحب عدة ملفات فيديو/صوت دفعة واحدة'}
              </div>
            </div>
          {:else}
            {#each studio.batchItems as item (item.id)}
              <div class="rounded-xl border border-slate-200 dark:border-studio-border bg-slate-50/80 dark:bg-studio-panel p-2.5 space-y-1.5 text-xs">
                <div class="flex items-start justify-between gap-2">
                  <div class="min-w-0 flex-1">
                    <div class="font-bold text-slate-800 dark:text-slate-100 truncate" dir="auto">
                      {item.filename}
                    </div>
                    <div class="text-[10px] font-mono text-slate-400 flex items-center gap-1.5 mt-0.5" dir="ltr">
                      <span>{item.modelId}</span>
                      <span>· {item.dialectId}</span>
                      <span>· {item.preset}</span>
                    </div>
                  </div>
                  <div class="flex items-center gap-1 shrink-0">
                    {#if item.status === 'completed'}
                      <CheckCircle2 class="w-4 h-4 text-emerald-500" />
                    {:else if item.status === 'failed'}
                      <button
                        type="button"
                        onclick={() => void studio.retryBatchItem(item.id)}
                        class="p-1 rounded text-amber-500 hover:bg-amber-500/10"
                        title={studio.isEnglish ? 'Retry' : 'إعادة المحاولة'}
                      >
                        <RefreshCw class="w-3.5 h-3.5" />
                      </button>
                      <XCircle class="w-4 h-4 text-red-500" />
                    {:else if item.status === 'running'}
                      <Loader2 class="w-4 h-4 text-brand-500 animate-spin" />
                    {/if}
                    {#if item.status !== 'running'}
                      <button
                        type="button"
                        onclick={() => void studio.removeBatchItem(item.id)}
                        class="p-1 rounded text-slate-400 hover:text-red-500"
                        aria-label="Remove item"
                      >
                        <X class="w-3.5 h-3.5" />
                      </button>
                    {/if}
                  </div>
                </div>

                {#if item.status === 'running'}
                  <div class="w-full h-1.5 bg-slate-200 dark:bg-studio-bg rounded-full overflow-hidden">
                    <div class="h-full bg-brand-500 transition-all" style="width: {Math.max(4, item.progress)}%"></div>
                  </div>
                {/if}

                {#if item.errorMsg}
                  <div class="text-[11px] text-red-400 break-words">{item.errorMsg}</div>
                {/if}

                {#if item.projectId}
                  <button
                    type="button"
                    onclick={() => item.projectId && void studio.openProject(item.projectId)}
                    class="text-[11px] font-bold text-brand-500 hover:underline"
                  >
                    {studio.isEnglish ? 'Open in Editor →' : 'فتح في المحرر ←'}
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
              class="w-full py-2.5 rounded-xl font-bold text-xs text-white bg-brand-600 hover:bg-brand-500 disabled:opacity-40 flex items-center justify-center gap-2 transition"
            >
              <Play class="w-4 h-4" />
              <span>
                {studio.isEnglish
                  ? `Start Queue (${studio.pendingBatchCount})`
                  : `تشغيل القائمة (${studio.pendingBatchCount})`}
              </span>
            </button>
          {:else}
            <button
              type="button"
              onclick={() => void studio.stopBatchQueue()}
              disabled={studio.batchStopping}
              class="w-full py-2.5 rounded-xl font-bold text-xs flex items-center justify-center gap-2 transition {studio.batchStopping
                ? 'bg-amber-500/20 text-amber-500 border border-amber-500/40 cursor-wait'
                : 'text-white bg-red-600 hover:bg-red-500'}"
            >
              {#if studio.batchStopping}
                <Loader2 class="w-4 h-4 animate-spin" />
                <span>{studio.isEnglish ? 'Stopping Queue...' : 'جاري إيقاف القائمة...'}</span>
              {:else}
                <Square class="w-4 h-4" />
                <span>{studio.isEnglish ? 'Stop Batch Queue' : 'إيقاف قائمة الدفعة'}</span>
              {/if}
            </button>
          {/if}
        </div>
      </div>
    {/if}
  </aside>
{/if}
