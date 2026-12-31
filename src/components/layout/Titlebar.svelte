<script lang="ts">
  import {
    ArrowUpCircle,
    AudioWaveform,
    Camera,
    ChevronDown,
    Clock,
    Code2,
    Command,
    Copy,
    Cpu,
    Download,
    FileCheck2,
    Film,
    FolderOpen,
    ListVideo,
    Loader2,
    Maximize2,
    Minimize2,
    Minus,
    Moon,
    PanelLeft,
    PictureInPicture2,
    Save,
    Settings,
    Sun,
    Trash2,
    X,
    Zap,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { studio } from '../../lib/studio.svelte';
  import { revealInFileManager } from '../../lib/tauri';

  let historyOpen = $state(false);
  let exportOpen = $state(false);
  let modelMenuOpen = $state(false);

  function basenameOf(path: string): string {
    const parts = path.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  function formatRelTime(ms: number): string {
    const d = new Date(ms);
    return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  }
</script>

<!-- CUSTOM FRAMELESS STUDIO TITLEBAR (outer dir="ltr" pins window controls to physical right) -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<header
  dir="ltr"
  data-tauri-drag-region
  ondblclick={() => void studio.toggleMaximizeWindow()}
  class="h-11 shrink-0 border-b border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-chrome px-2.5 flex items-center gap-2 z-40 select-none"
>
  <!-- Inner Studio Navigation (follows Arabic RTL / English LTR naturally) -->
  <div
    dir={studio.isEnglish ? 'ltr' : 'rtl'}
    data-tauri-drag-region
    class="flex-1 flex items-center justify-between gap-2 min-w-0"
  >
    <!-- Start: Brand, Rail Toggle, Active Project Pill -->
  <div class="flex items-center gap-1.5 min-w-0">
    <button
      type="button"
      onclick={() => (studio.leftRailOpen = !studio.leftRailOpen)}
      class="no-drag p-1.5 rounded-lg text-slate-500 dark:text-slate-400 hover:text-slate-900 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-studio-elevated transition"
      title={studio.isEnglish ? 'Toggle studio sidebar' : 'إظهار/إخفاء اللوحة الجانبية'}
      aria-label="Toggle sidebar"
    >
      <PanelLeft class="w-4 h-4" />
    </button>

    <button
      type="button"
      onclick={() => void studio.showProjectsPage()}
      class="no-drag flex items-center gap-2 px-1.5 py-1 rounded-lg hover:bg-slate-100 dark:hover:bg-studio-elevated transition group"
      title={studio.isEnglish ? 'Recent Projects' : 'المشاريع الأخيرة'}
    >
      <div class="w-6 h-6 rounded-md bg-gradient-to-br from-teal-400 to-emerald-600 flex items-center justify-center text-slate-950 shadow-xs">
        <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round">
          <path d="M5 11v2M9 7v8M12 5v10M15 7v8M19 11v2M6 19h12" />
        </svg>
      </div>
      <span class="font-bold text-sm tracking-tight text-slate-900 dark:text-white">
        {studio.isEnglish ? 'SubCraft' : 'ساب كرافت'}
      </span>
    </button>

    <button
      type="button"
      onclick={() =>
        studio.currentView === 'projects' && studio.isWorkspaceOpen
          ? studio.returnToWorkspace()
          : void studio.showProjectsPage()}
      class="no-drag px-2 py-1 rounded-lg text-xs font-bold border flex items-center gap-1.5 transition {studio.currentView === 'projects'
        ? 'bg-brand-500/12 border-brand-500/30 text-brand-600 dark:text-brand-400'
        : 'border-slate-200 dark:border-studio-border text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
      title={studio.isEnglish ? 'Browse Recent Projects' : 'تصفح المشاريع الأخيرة'}
    >
      <FolderOpen class="w-3.5 h-3.5" />
      <span class="hidden sm:inline">{studio.isEnglish ? 'Projects' : 'المشاريع'}</span>
    </button>

    {#if studio.activeProject}
      <span class="text-slate-300 dark:text-slate-700 text-xs">/</span>
      <button
        type="button"
        onclick={() => studio.returnToWorkspace()}
        class="no-drag flex items-center gap-1.5 min-w-0 max-w-[210px] px-2 py-0.5 rounded-md bg-slate-100/90 dark:bg-studio-panel border border-slate-200/80 dark:border-studio-border hover:border-brand-500/50 transition"
        title={studio.isEnglish ? 'Open active project workspace' : 'العودة لمساحة عمل المشروع المفتوح'}
      >
        <span class="text-xs font-bold text-slate-700 dark:text-slate-200 truncate" dir="auto">
          {studio.activeProject.title}
        </span>
        {#if studio.hasUnsavedExport && studio.cues.length > 0}
          <span
            class="w-1.5 h-1.5 rounded-full bg-amber-400 shrink-0"
            title={studio.isEnglish ? 'Unsaved export changes (Ctrl+S)' : 'تعديلات غير مصدّرة بعد (Ctrl+S)'}
          ></span>
        {/if}
      </button>
    {/if}
  </div>

  <!-- Center: View Mode Switcher & Video Preview Toggle -->
  <div class="flex items-center gap-1.5">
    {#if studio.isWorkspaceOpen && studio.currentView === 'workspace'}
      <div class="no-drag inline-flex rounded-lg border border-slate-200 dark:border-studio-border bg-slate-100 dark:bg-studio-bg p-0.5 text-xs">
        <button
          type="button"
          onclick={() => studio.setTab('visual')}
          class="px-2.5 py-1 rounded-md transition flex items-center gap-1.5 {studio.activeTab === 'visual'
            ? 'bg-white dark:bg-studio-elevated font-bold text-slate-900 dark:text-white shadow-xs'
            : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-200'}"
        >
          <ListVideo class="w-3.5 h-3.5 text-brand-500" />
          <span>{studio.isEnglish ? 'Timeline' : 'المحرر'}</span>
          {#if studio.cues.length > 0}
            <span dir="ltr" class="text-[11px] font-mono px-1.5 rounded bg-brand-500/15 text-brand-600 dark:text-brand-400">
              {studio.cues.length}
            </span>
          {/if}
        </button>
        <button
          type="button"
          onclick={() => studio.setTab('raw')}
          class="px-2.5 py-1 rounded-md transition flex items-center gap-1.5 {studio.activeTab === 'raw'
            ? 'bg-white dark:bg-studio-elevated font-bold text-slate-900 dark:text-white shadow-xs'
            : 'text-slate-500 dark:text-slate-400 hover:text-slate-800 dark:hover:text-slate-200'}"
        >
          <Code2 class="w-3.5 h-3.5 text-emerald-500" />
          <span class="hidden sm:inline">{studio.isEnglish ? 'Raw SRT' : 'كود SRT'}</span>
        </button>
      </div>

      {#if studio.hasVideo}
        <button
          type="button"
          onclick={() => {
            studio.videoPreviewMode =
              studio.videoPreviewMode === 'hidden'
                ? 'docked'
                : studio.videoPreviewMode === 'docked'
                  ? 'pip'
                  : 'hidden';
          }}
          class="no-drag px-2 py-1 rounded-lg text-xs font-bold border flex items-center gap-1.5 transition {studio.videoPreviewMode !== 'hidden'
            ? 'bg-brand-500/10 border-brand-500/30 text-brand-600 dark:text-brand-400'
            : 'border-slate-200 dark:border-studio-border text-slate-500 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
          title={studio.isEnglish ? 'Cycle video preview (Docked / PiP / Hidden)' : 'تبديل معاينة الفيديو (مدمج / عائم / مخفي)'}
        >
          {#if studio.videoPreviewMode === 'pip'}
            <PictureInPicture2 class="w-3.5 h-3.5" />
          {:else}
            <Film class="w-3.5 h-3.5" />
          {/if}
          <span class="hidden md:inline">
            {studio.videoPreviewMode === 'docked'
              ? studio.isEnglish
                ? 'Video'
                : 'فيديو'
              : studio.videoPreviewMode === 'pip'
                ? 'PiP'
                : studio.isEnglish
                  ? 'Show Video'
                  : 'إظهار الفيديو'}
          </span>
        </button>
      {/if}
    {/if}
  </div>

  <!-- End: Update Badge, RAM/Model Pill, History, Quick-Save & Export, Command Palette, Settings, Theme/Lang, Window Controls -->
  <div class="no-drag flex items-center gap-1">
    <!-- App Update Available / Progress Pill -->
    {#if studio.availableUpdate || studio.updatePhase === 'downloading' || studio.updatePhase === 'installing' || studio.updatePhase === 'ready-to-restart'}
      <button
        type="button"
        onclick={() => (studio.showUpdateModal = true)}
        class="px-2 py-1 rounded-lg text-xs font-bold border border-emerald-500/40 bg-emerald-500/15 hover:bg-emerald-500/25 text-emerald-700 dark:text-emerald-300 flex items-center gap-1.5 transition"
        title={studio.isEnglish
          ? `Update available: v${studio.availableUpdate?.version ?? ''}`
          : `يتوفر تحديث جديد: v${studio.availableUpdate?.version ?? ''}`}
      >
        {#if studio.isUpdateBusy}
          <Loader2 class="w-3.5 h-3.5 animate-spin shrink-0" />
          <span dir="ltr" class="font-mono text-[11px]">
            {#if studio.updatePhase === 'installing'}
              {studio.isEnglish ? 'Installing' : 'تثبيت'}
            {:else if studio.updateProgress.percent !== null}
              {studio.updateProgress.percent}%
            {:else}
              ...
            {/if}
          </span>
        {:else}
          <span class="relative flex h-2 w-2 shrink-0">
            <span class="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75"></span>
            <span class="relative inline-flex rounded-full h-2 w-2 bg-emerald-500"></span>
          </span>
          <ArrowUpCircle class="w-3.5 h-3.5 shrink-0" />
          <span class="hidden lg:inline">
            {studio.updatePhase === 'ready-to-restart'
              ? studio.isEnglish
                ? 'Restart'
                : 'إعادة تشغيل'
              : studio.isEnglish
                ? `v${studio.availableUpdate?.version}`
                : `تحديث v${studio.availableUpdate?.version}`}
          </span>
        {/if}
      </button>
    {/if}

    <!-- Audio Enhancement (DSP) Trigger -->
    <button
      type="button"
      onclick={() => (studio.showAudioEnhanceModal = true)}
      class="px-2 py-1 rounded-lg text-xs font-bold border flex items-center gap-1.5 transition {studio.enhanceBeforeTranscribe
        ? 'border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400 hover:bg-emerald-500/20'
        : 'border-slate-200 dark:border-studio-border bg-slate-50 dark:bg-studio-panel text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
      title={studio.isEnglish
        ? 'Audio Enhancement (DSP & Enhanced WAV Export)'
        : 'تحسين الصوت (DSP وتصدير WAV محسّن)'}
    >
      <AudioWaveform class="w-3.5 h-3.5 shrink-0" />
      <span class="hidden lg:inline">{studio.isEnglish ? 'Enhance' : 'تحسين الصوت'}</span>
      {#if studio.enhanceBeforeTranscribe}
        <span class="w-1.5 h-1.5 rounded-full bg-emerald-500 shrink-0"></span>
      {/if}
    </button>

    <!-- Model & RAM Status Pill -->
    <div class="relative" use:clickOutside={() => (modelMenuOpen = false)}>
      <button
        type="button"
        onclick={() => (modelMenuOpen = !modelMenuOpen)}
        class="px-2 py-1 rounded-lg text-xs font-mono border flex items-center gap-1.5 transition {!studio.hasAnyWhisperModel
          ? 'border-amber-500/40 bg-amber-500/10 text-amber-600 dark:text-amber-400'
          : studio.telemetry.loaded_model_id
            ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400'
            : 'border-slate-200 dark:border-studio-border bg-slate-50 dark:bg-studio-panel text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
        title={studio.isEnglish ? 'Whisper Model & RAM Status' : 'حالة نموذج Whisper واستهلاك الذاكرة'}
      >
        <Cpu class="w-3.5 h-3.5 shrink-0" />
        <span dir="ltr" class="hidden xl:inline max-w-[130px] truncate">
          {#if !studio.hasAnyWhisperModel}
            No Model
          {:else if studio.telemetry.loaded_model_id}
            {studio.telemetry.loaded_model_id}
          {:else}
            {studio.modelId}
          {/if}
        </span>
        {#if studio.telemetry.rss_mb > 0}
          <span dir="ltr" class="text-[11px] opacity-75">
            {Math.round(studio.telemetry.rss_mb)}MB
          </span>
        {/if}
      </button>

      {#if modelMenuOpen}
        <div class="absolute end-0 mt-1.5 w-64 rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl p-2 z-50 text-xs space-y-2">
          <div class="px-2 py-1.5 rounded-lg bg-slate-50 dark:bg-studio-bg border border-slate-200/70 dark:border-studio-border space-y-1">
            <div class="flex items-center justify-between text-slate-500 dark:text-slate-400">
              <span>{studio.isEnglish ? 'App Memory (RSS)' : 'استهلاك الذاكرة'}</span>
              <span dir="ltr" class="font-mono font-bold text-slate-800 dark:text-slate-100">
                {studio.telemetry.rss_mb.toFixed(0)} MB
              </span>
            </div>
            <div class="flex items-center justify-between text-slate-500 dark:text-slate-400">
              <span>{studio.isEnglish ? 'Loaded in RAM' : 'محمّل بالذاكرة'}</span>
              <span dir="ltr" class="font-mono font-bold {studio.telemetry.loaded_model_id ? 'text-emerald-500' : 'text-slate-400'}">
                {studio.telemetry.loaded_model_id ?? (studio.isEnglish ? 'Idle' : 'فارغ')}
              </span>
            </div>
          </div>

          {#if studio.telemetry.loaded_model_id}
            <button
              type="button"
              onclick={() => {
                void studio.unloadModelFromRam();
                modelMenuOpen = false;
              }}
              disabled={studio.isTranscribing || studio.batchRunning}
              class="w-full px-2.5 py-1.5 rounded-lg bg-amber-500/10 hover:bg-amber-500/20 text-amber-600 dark:text-amber-400 font-bold flex items-center justify-center gap-1.5 disabled:opacity-40 transition"
            >
              <Zap class="w-3.5 h-3.5" />
              <span>{studio.isEnglish ? 'Unload Model (Free RAM)' : 'تفريغ النموذج من الرام'}</span>
            </button>
          {/if}

          <button
            type="button"
            onclick={() => {
              studio.showModelManager = true;
              modelMenuOpen = false;
            }}
            class="w-full px-2.5 py-1.5 rounded-lg bg-brand-600 hover:bg-brand-500 text-white font-bold flex items-center justify-center gap-1.5 transition"
          >
            <Download class="w-3.5 h-3.5" />
            <span>{studio.isEnglish ? 'Open Model Manager' : 'فتح مدير النماذج (GGML)'}</span>
          </button>
        </div>
      {/if}
    </div>

    <!-- Version History -->
    {#if studio.activeProject}
      <div class="relative" use:clickOutside={() => (historyOpen = false)}>
        <button
          type="button"
          onclick={() => (historyOpen = !historyOpen)}
          class="px-2 py-1 rounded-lg text-xs font-bold border border-slate-200 dark:border-studio-border hover:bg-slate-100 dark:hover:bg-studio-elevated text-slate-600 dark:text-slate-300 flex items-center gap-1 transition"
          title={studio.isEnglish ? 'Version Snapshots' : 'سجل النسخ واللقطات'}
        >
          <Clock class="w-3.5 h-3.5" />
          {#if studio.activeVersionObj}
            <span dir="ltr" class="font-mono text-brand-500">v{studio.activeVersionObj.versionNumber}</span>
          {/if}
        </button>

        {#if historyOpen}
          <div class="absolute end-0 mt-1.5 w-80 rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl py-2 z-50 text-xs">
            <div class="px-3 pb-2 border-b border-slate-100 dark:border-studio-border flex items-center justify-between">
              <span class="font-bold text-slate-800 dark:text-slate-100">
                {studio.isEnglish ? 'Project Snapshots' : 'نسخ المشروع (SQLite)'}
              </span>
              {#if studio.cues.length > 0}
                <button
                  type="button"
                  onclick={() => void studio.createManualSnapshot()}
                  class="px-2 py-1 rounded-md bg-brand-500/10 hover:bg-brand-500 hover:text-white text-brand-600 dark:text-brand-400 font-bold flex items-center gap-1 transition"
                >
                  <Camera class="w-3.5 h-3.5" />
                  <span>{studio.isEnglish ? 'Snapshot' : 'لقطة'}</span>
                </button>
              {/if}
            </div>
            <div class="max-h-60 overflow-y-auto divide-y divide-slate-100 dark:divide-studio-border/60">
              {#if studio.versions.length === 0}
                <div class="px-3 py-5 text-center text-slate-400">
                  {studio.isEnglish ? 'No snapshots yet.' : 'لا توجد نسخ بعد.'}
                </div>
              {:else}
                {#each studio.versions as ver (ver.id)}
                  <div
                    role="button"
                    tabindex="0"
                    onclick={() => {
                      void studio.switchToVersion(ver.id);
                      historyOpen = false;
                    }}
                    onkeydown={(e) => {
                      if (e.key === 'Enter') {
                        void studio.switchToVersion(ver.id);
                        historyOpen = false;
                      }
                    }}
                    class="px-3 py-2 flex items-center justify-between gap-2 cursor-pointer transition {studio.activeVersionId === ver.id
                      ? 'bg-brand-500/10'
                      : 'hover:bg-slate-50 dark:hover:bg-studio-elevated'}"
                  >
                    <div class="min-w-0 flex-1">
                      <div class="flex items-center gap-1.5">
                        <span dir="ltr" class="font-mono font-bold px-1.5 py-0.5 rounded text-[11px] {studio.activeVersionId === ver.id ? 'bg-brand-600 text-white' : 'bg-slate-200 dark:bg-studio-elevated text-slate-600 dark:text-slate-300'}">
                          v{ver.versionNumber}
                        </span>
                        <span class="font-bold text-slate-800 dark:text-slate-100 truncate">{ver.label}</span>
                        {#if ver.isModified}
                          <span class="text-[10px] px-1 rounded bg-amber-500/15 text-amber-500 font-bold">
                            {studio.isEnglish ? 'Edited' : 'معدّل'}
                          </span>
                        {/if}
                      </div>
                      <div class="text-[11px] text-slate-400 mt-0.5 flex items-center gap-1.5">
                        <span>{ver.cueCount} {studio.isEnglish ? 'cues' : 'سطر'}</span>
                        <span>·</span>
                        <span dir="ltr" class="font-mono">{formatRelTime(ver.updatedAt)}</span>
                      </div>
                    </div>
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        void studio.deleteVersionById(ver.id);
                      }}
                      class="p-1 rounded text-slate-400 hover:text-red-500 hover:bg-red-500/10 transition"
                      aria-label="Delete version"
                    >
                      <Trash2 class="w-3.5 h-3.5" />
                    </button>
                  </div>
                {/each}
              {/if}
            </div>
          </div>
        {/if}
      </div>
    {/if}

    <!-- Quick-Save & Export Split Control -->
    {#if studio.cues.length > 0}
      <div class="relative inline-flex items-center" use:clickOutside={() => (exportOpen = false)}>
        <button
          type="button"
          onclick={() => void studio.quickSaveSrt()}
          class="px-2.5 py-1 rounded-s-lg text-xs font-bold bg-brand-600 hover:bg-brand-500 text-white flex items-center gap-1.5 transition"
          title={studio.isEnglish ? 'Quick Save SRT (Ctrl+S)' : 'حفظ سريع لملف SRT (Ctrl+S)'}
        >
          <Save class="w-3.5 h-3.5" />
          <span class="hidden sm:inline">{studio.isEnglish ? 'Save' : 'حفظ'}</span>
        </button>
        <button
          type="button"
          onclick={() => (exportOpen = !exportOpen)}
          class="px-1.5 py-1 rounded-e-lg text-xs font-bold bg-brand-700 hover:bg-brand-600 text-white border-s border-brand-500/50 transition"
          aria-label="Export options"
        >
          <ChevronDown class="w-3.5 h-3.5" />
        </button>

        {#if exportOpen}
          <div class="absolute end-0 top-full mt-1.5 w-60 rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl py-1.5 z-50 text-xs">
            <div class="px-3 py-1 text-[11px] font-bold text-slate-400 uppercase">
              {studio.isEnglish ? 'Export Subtitle File' : 'تصدير ملف الترجمة'}
            </div>
            <button
              type="button"
              onclick={() => {
                void studio.exportFileAs('srt');
                exportOpen = false;
              }}
              class="w-full px-3 py-2 text-start hover:bg-slate-100 dark:hover:bg-studio-elevated flex items-center justify-between transition"
            >
              <span class="font-bold text-emerald-600 dark:text-emerald-400">YouTube SubRip (.SRT)</span>
              <span class="text-[10px] font-mono bg-emerald-500/10 text-emerald-500 px-1.5 py-0.5 rounded">YouTube</span>
            </button>
            <button
              type="button"
              onclick={() => {
                void studio.exportFileAs('vtt');
                exportOpen = false;
              }}
              class="w-full px-3 py-2 text-start hover:bg-slate-100 dark:hover:bg-studio-elevated flex items-center justify-between text-slate-700 dark:text-slate-200 transition"
            >
              <span>WebVTT (.VTT)</span>
              <span class="text-[10px] font-mono text-slate-400">HTML5</span>
            </button>
            <button
              type="button"
              onclick={() => {
                void studio.exportFileAs('txt');
                exportOpen = false;
              }}
              class="w-full px-3 py-2 text-start hover:bg-slate-100 dark:hover:bg-studio-elevated flex items-center justify-between text-slate-700 dark:text-slate-200 transition"
            >
              <span>{studio.isEnglish ? 'Plain Transcript (.TXT)' : 'نص مفرغ عادي (.TXT)'}</span>
              <span class="text-[10px] font-mono text-slate-400">TXT</span>
            </button>
            <div class="my-1 border-t border-slate-100 dark:border-studio-border"></div>
            <button
              type="button"
              onclick={() => {
                void studio.copySrtToClipboard();
                exportOpen = false;
              }}
              class="w-full px-3 py-2 text-start hover:bg-slate-100 dark:hover:bg-studio-elevated flex items-center gap-2 text-slate-700 dark:text-slate-200 transition"
            >
              <Copy class="w-3.5 h-3.5 text-slate-400" />
              <span>{studio.isEnglish ? 'Copy SRT to Clipboard' : 'نسخ SRT للحافظة'}</span>
            </button>
            <div class="mt-1 pt-1.5 px-3 py-1 border-t border-slate-100 dark:border-studio-border">
              <label class="flex items-center justify-between cursor-pointer">
                <span class="text-slate-600 dark:text-slate-300">
                  {studio.isEnglish ? 'YouTube RTL Fix (RLM)' : 'ضبط اتجاه يوتيوب (RLM)'}
                </span>
                <input
                  type="checkbox"
                  checked={studio.useRtlMark}
                  onchange={(e) => {
                    studio.useRtlMark = e.currentTarget.checked;
                    studio.persistConfig();
                  }}
                  class="rounded border-slate-300 text-brand-600 focus:ring-brand-500"
                />
              </label>
            </div>
            {#if studio.activeProject && studio.activeProject.exports.length > 0}
              <div class="mt-1 pt-1.5 px-3 pb-1 border-t border-slate-100 dark:border-studio-border space-y-1">
                <div class="text-[10px] font-bold text-slate-400 uppercase flex items-center gap-1">
                  <FileCheck2 class="w-3 h-3 text-emerald-500" />
                  <span>{studio.isEnglish ? 'Saved Exports' : 'الملفات المصدّرة'}</span>
                </div>
                <div class="max-h-36 overflow-y-auto space-y-1">
                  {#each studio.activeProject.exports.slice(0, 5) as exp (exp.id)}
                    <div class="flex items-center justify-between gap-1.5 rounded-md bg-slate-50 dark:bg-studio-bg px-2 py-1 text-[11px]">
                      <div class="min-w-0 flex-1 flex items-center gap-1.5" dir="ltr" title={exp.filePath}>
                        <span class="font-mono text-[9px] font-bold uppercase px-1 rounded bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 shrink-0">
                          {exp.format}
                        </span>
                        <span class="font-mono truncate text-slate-700 dark:text-slate-200">
                          {basenameOf(exp.filePath)}
                        </span>
                      </div>
                      <button
                        type="button"
                        onclick={() => {
                          void revealInFileManager(exp.filePath);
                          exportOpen = false;
                        }}
                        class="p-0.5 rounded text-slate-400 hover:text-brand-500 shrink-0"
                        title={studio.isEnglish ? 'Reveal in folder' : 'فتح المجلد'}
                        aria-label="Reveal export"
                      >
                        <FolderOpen class="w-3 h-3" />
                      </button>
                      <button
                        type="button"
                        onclick={() => void studio.copyPathToClipboard(exp.filePath)}
                        class="p-0.5 rounded text-slate-400 hover:text-slate-700 dark:hover:text-white shrink-0"
                        title={studio.isEnglish ? 'Copy path' : 'نسخ المسار'}
                        aria-label="Copy path"
                      >
                        <Copy class="w-3 h-3" />
                      </button>
                    </div>
                  {/each}
                </div>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {/if}

    <!-- Command Palette Trigger -->
    <button
      type="button"
      onclick={() => (studio.showCommandPalette = true)}
      class="px-2 py-1 rounded-lg border border-slate-200 dark:border-studio-border hover:bg-slate-100 dark:hover:bg-studio-elevated text-slate-500 dark:text-slate-400 flex items-center gap-1 text-xs transition"
      title={studio.isEnglish ? 'Command Palette (Ctrl+K)' : 'لوحة الأوامر السريعة (Ctrl+K)'}
    >
      <Command class="w-3.5 h-3.5" />
      <kbd dir="ltr" class="hidden xl:inline font-mono text-[10px]">Ctrl+K</kbd>
    </button>

    <!-- Settings -->
    <button
      type="button"
      onclick={() => (studio.showSettingsModal = true)}
      class="p-1.5 rounded-lg text-slate-500 dark:text-slate-400 hover:text-slate-900 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-studio-elevated transition"
      title={studio.isEnglish ? 'Settings' : 'الإعدادات'}
      aria-label="Settings"
    >
      <Settings class="w-4 h-4" />
    </button>

    <!-- Lang Toggle -->
    <button
      type="button"
      onclick={() => studio.toggleLanguage()}
      class="px-1.5 py-1 rounded-lg text-xs font-bold text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-studio-elevated transition"
      title={studio.isEnglish ? 'Switch to Arabic' : 'Switch to English'}
    >
      {studio.isEnglish ? 'عربي' : 'EN'}
    </button>

    <!-- Theme Toggle -->
    <button
      type="button"
      onclick={() => studio.toggleTheme()}
      class="p-1.5 rounded-lg text-slate-500 dark:text-slate-400 hover:text-slate-900 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-studio-elevated transition"
      aria-label="Toggle theme"
    >
      {#if studio.isDark}
        <Sun class="w-4 h-4 text-amber-400" />
      {:else}
        <Moon class="w-4 h-4" />
      {/if}
    </button>
  </div>
  </div>

  <!-- Frameless Window Controls — ALWAYS pinned to physical right corner -->
  <div class="no-drag flex items-center gap-0.5 pl-2 border-l border-slate-200 dark:border-studio-border shrink-0">
    <button
      type="button"
      onclick={() => void studio.minimizeWindow()}
      class="w-7 h-7 rounded-md flex items-center justify-center text-slate-500 dark:text-slate-400 hover:bg-slate-200/70 dark:hover:bg-studio-elevated hover:text-slate-900 dark:hover:text-white transition"
      aria-label="Minimize"
    >
      <Minus class="w-3.5 h-3.5" />
    </button>
    <button
      type="button"
      onclick={() => void studio.toggleMaximizeWindow()}
      class="w-7 h-7 rounded-md flex items-center justify-center text-slate-500 dark:text-slate-400 hover:bg-slate-200/70 dark:hover:bg-studio-elevated hover:text-slate-900 dark:hover:text-white transition"
      aria-label="Maximize"
    >
      {#if studio.isMaximized}
        <Minimize2 class="w-3.5 h-3.5" />
      {:else}
        <Maximize2 class="w-3.5 h-3.5" />
      {/if}
    </button>
    <button
      type="button"
      onclick={() => void studio.closeWindow()}
      class="w-7 h-7 rounded-md flex items-center justify-center text-slate-500 dark:text-slate-400 hover:bg-red-500 hover:text-white transition"
      aria-label="Close"
    >
      <X class="w-4 h-4" />
    </button>
  </div>
</header>
