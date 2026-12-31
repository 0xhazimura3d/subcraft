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
    Volume2,
    X,
    Zap,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { studio } from '../../lib/studio.svelte';
  import { revealInFileManager } from '../../lib/tauri';
  import { formatTimeShort } from '../../lib/ui';

  let historyOpen = $state(false);
  let exportOpen = $state(false);
  let modelMenuOpen = $state(false);

  function basenameOf(path: string): string {
    const parts = path.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }
</script>

<!-- CUSTOM FRAMELESS STUDIO TITLEBAR (outer dir="ltr" pins window controls to physical right) -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<header
  dir="ltr"
  data-tauri-drag-region
  ondblclick={() => void studio.toggleMaximizeWindow()}
  class="h-12 shrink-0 border-b border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-chrome px-3 flex items-center gap-2 z-40 select-none"
>
  <!-- Inner Studio Navigation (follows Arabic RTL / English LTR naturally) -->
  <div
    dir={studio.isEnglish ? 'ltr' : 'rtl'}
    data-tauri-drag-region
    class="flex-1 flex items-center justify-between gap-2 min-w-0"
  >
    <!-- Start: Rail Toggle, Emerald Brand Mark, View Nav, Active Project -->
    <div class="flex items-center gap-2 min-w-0">
      <button
        type="button"
        onclick={() => {
          if (studio.currentView === 'tts') {
            studio.ttsSidebarOpen = !studio.ttsSidebarOpen;
          } else {
            studio.leftRailOpen = !studio.leftRailOpen;
          }
        }}
        class="no-drag h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
        title={studio.currentView === 'tts'
          ? studio.isEnglish
            ? 'Toggle voice controls'
            : 'إظهار أو إخفاء لوحة الصوت'
          : studio.isEnglish
            ? 'Toggle sidebar'
            : 'إظهار أو إخفاء اللوحة الجانبية'}
        aria-label="Toggle sidebar"
      >
        <PanelLeft class="w-4 h-4 icon-directional" strokeWidth={1.5} />
      </button>

      <button
        type="button"
        onclick={() => void studio.showProjectsPage()}
        class="no-drag h-8 flex items-center gap-2 px-2 rounded-lg hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
        title={studio.isEnglish ? 'Projects' : 'المشاريع'}
      >
        <span class="w-6 h-6 rounded-md bg-brand-500 text-[#041a11] flex items-center justify-center shrink-0">
          <svg class="w-3.5 h-3.5" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round">
            <path d="M5 11v2M9 7v8M12 5v10M15 7v8M19 11v2M6 19h12" />
          </svg>
        </span>
        <span class="font-semibold text-[15px] leading-none text-ink-light dark:text-ink">
          {studio.isEnglish ? 'SubCraft' : 'ساب كرافت'}
        </span>
      </button>

      <div class="h-4 w-px bg-studio-light-border dark:bg-studio-border shrink-0"></div>

      <button
        type="button"
        onclick={() =>
          studio.currentView === 'projects' && studio.isWorkspaceOpen
            ? studio.returnToWorkspace()
            : void studio.showProjectsPage()}
        class="no-drag h-8 px-3 rounded-lg text-[13px] font-medium flex items-center gap-2 transition-colors duration-150 {studio.currentView === 'projects'
          ? 'studio-active-surface text-brand-700 dark:text-brand-400'
          : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
        title={studio.isEnglish ? 'Projects' : 'المشاريع'}
      >
        <FolderOpen
          class="w-4 h-4 shrink-0 {studio.currentView === 'projects' ? 'text-brand-600 dark:text-brand-400' : 'text-ink-light-muted dark:text-ink-muted'}"
          strokeWidth={1.5}
        />
        <span class="hidden sm:inline">{studio.isEnglish ? 'Projects' : 'المشاريع'}</span>
      </button>

      <button
        type="button"
        onclick={() => void studio.openTtsStudio()}
        class="no-drag h-8 px-3 rounded-lg text-[13px] font-medium flex items-center gap-2 transition-colors duration-150 {studio.currentView === 'tts'
          ? 'bg-support/12 dark:bg-support-dark/12 border border-support/35 dark:border-support-dark/35 text-support dark:text-support-dark'
          : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
        title={studio.isEnglish ? 'Voiceover Studio' : 'استوديو الصوت'}
      >
        <Volume2
          class="w-4 h-4 shrink-0 {studio.currentView === 'tts' ? 'text-support dark:text-support-dark' : 'text-ink-light-muted dark:text-ink-muted'}"
          strokeWidth={1.5}
        />
        <span class="hidden sm:inline">{studio.isEnglish ? 'Voiceover' : 'استوديو الصوت'}</span>
      </button>

      {#if studio.activeProject}
        <span class="text-ink-light-muted dark:text-ink-muted text-xs">/</span>
        <button
          type="button"
          onclick={() => studio.returnToWorkspace()}
          class="no-drag h-8 flex items-center gap-2 min-w-0 max-w-[200px] px-2.5 rounded-lg border border-studio-light-border dark:border-studio-border bg-studio-light-panel dark:bg-studio-panel hover:border-brand-500/45 transition-colors duration-150"
          title={studio.isEnglish ? 'Return to active project' : 'العودة إلى المشروع المفتوح'}
        >
          <span class="text-[13px] font-medium text-ink-light dark:text-ink truncate">
            <bdi>{studio.activeProject.title}</bdi>
          </span>
          {#if studio.hasUnsavedExport && studio.cues.length > 0}
            <span
              class="w-1.5 h-1.5 rounded-full bg-warn dark:bg-warn-dark shrink-0"
              title={studio.isEnglish ? 'Unsaved export changes (Ctrl+S)' : 'تعديلات غير مصدّرة بعد (Ctrl+S)'}
            ></span>
          {/if}
        </button>
      {/if}
    </div>

    <!-- Center: Editor Mode Switcher & Video Preview Toggle -->
    <div class="flex items-center gap-2">
      {#if studio.isWorkspaceOpen && studio.currentView === 'workspace'}
        <div class="no-drag inline-flex items-center rounded-lg border border-studio-light-border dark:border-studio-border bg-studio-light-panel dark:bg-studio-bg p-0.5 text-[13px]">
          <button
            type="button"
            onclick={() => studio.setTab('visual')}
            class="h-7 px-3 rounded-md transition-colors duration-150 flex items-center gap-2 {studio.activeTab === 'visual'
              ? 'studio-active-surface font-medium text-ink-light dark:text-ink'
              : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
          >
            <ListVideo
              class="w-4 h-4 {studio.activeTab === 'visual' ? 'text-brand-600 dark:text-brand-400' : 'text-ink-light-muted dark:text-ink-muted'}"
              strokeWidth={1.5}
            />
            <span>{studio.isEnglish ? 'Timeline' : 'المحرر'}</span>
            {#if studio.cues.length > 0}
              <bdi dir="ltr" class="font-mono text-xs tabular-nums text-brand-700 dark:text-brand-400">
                {studio.cues.length}
              </bdi>
            {/if}
          </button>
          <button
            type="button"
            onclick={() => studio.setTab('raw')}
            class="h-7 px-3 rounded-md transition-colors duration-150 flex items-center gap-2 {studio.activeTab === 'raw'
              ? 'studio-active-surface font-medium text-ink-light dark:text-ink'
              : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
          >
            <Code2
              class="w-4 h-4 {studio.activeTab === 'raw' ? 'text-brand-600 dark:text-brand-400' : 'text-ink-light-muted dark:text-ink-muted'}"
              strokeWidth={1.5}
            />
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
            class="no-drag h-8 px-3 rounded-lg text-[13px] font-medium border flex items-center gap-2 transition-colors duration-150 {studio.videoPreviewMode !== 'hidden'
              ? 'border-brand-600/35 dark:border-brand-500/35 bg-brand-500/10 text-brand-700 dark:text-brand-400'
              : 'border-studio-light-border dark:border-studio-border text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
            title={studio.isEnglish ? 'Cycle video preview' : 'تبديل معاينة الفيديو'}
          >
            {#if studio.videoPreviewMode === 'pip'}
              <PictureInPicture2 class="w-4 h-4" strokeWidth={1.5} />
            {:else}
              <Film class="w-4 h-4" strokeWidth={1.5} />
            {/if}
            <span class="hidden md:inline">
              {studio.videoPreviewMode === 'docked'
                ? studio.isEnglish
                  ? 'Video'
                  : 'فيديو'
                : studio.videoPreviewMode === 'pip'
                  ? 'PiP'
                  : studio.isEnglish
                    ? 'Show video'
                    : 'إظهار الفيديو'}
            </span>
          </button>
        {/if}
      {/if}
    </div>

    <!-- End: Update, Audio DSP, Model/RAM Telemetry, Snapshots, Save/Export, Palette, Settings, Lang, Theme -->
    <div class="no-drag flex items-center gap-1">
      {#if studio.availableUpdate || studio.updatePhase === 'downloading' || studio.updatePhase === 'installing' || studio.updatePhase === 'ready-to-restart'}
        <button
          type="button"
          onclick={() => (studio.showUpdateModal = true)}
          class="h-8 px-2.5 rounded-lg text-[13px] font-medium border border-brand-600/35 dark:border-brand-500/35 bg-brand-500/12 text-brand-700 dark:text-brand-400 flex items-center gap-2 transition-colors duration-150"
          title={studio.isEnglish
            ? `Update available v${studio.availableUpdate?.version ?? ''}`
            : `يتوفر تحديث v${studio.availableUpdate?.version ?? ''}`}
        >
          {#if studio.isUpdateBusy}
            <Loader2 class="w-4 h-4 animate-spin shrink-0" strokeWidth={1.5} />
            <bdi dir="ltr" class="font-mono text-xs tabular-nums">
              {#if studio.updatePhase === 'installing'}
                {studio.isEnglish ? 'Installing' : 'تثبيت'}
              {:else if studio.updateProgress.percent !== null}
                {studio.updateProgress.percent}%
              {:else}
                0%
              {/if}
            </bdi>
          {:else}
            <span class="w-2 h-2 rounded-full bg-brand-500 shrink-0"></span>
            <ArrowUpCircle class="w-4 h-4 shrink-0" strokeWidth={1.5} />
            <span class="hidden lg:inline">
              {#if studio.updatePhase === 'ready-to-restart'}
                {studio.isEnglish ? 'Restart' : 'إعادة تشغيل'}
              {:else}
                <bdi dir="ltr" class="font-mono text-xs tabular-nums">v{studio.availableUpdate?.version}</bdi>
              {/if}
            </span>
          {/if}
        </button>
      {/if}

      <!-- Audio Enhancement (DSP) Trigger -->
      <button
        type="button"
        onclick={() => (studio.showAudioEnhanceModal = true)}
        class="h-8 px-2.5 rounded-lg text-[13px] font-medium border flex items-center gap-2 transition-colors duration-150 {studio.enhanceBeforeTranscribe
          ? 'border-support/40 dark:border-support-dark/40 bg-support/12 dark:bg-support-dark/12 text-support dark:text-support-dark'
          : 'border-studio-light-border dark:border-studio-border text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
        title={studio.isEnglish ? 'Audio Enhancement DSP' : 'تحسين الصوت DSP'}
      >
        <AudioWaveform
          class="w-4 h-4 shrink-0 {studio.enhanceBeforeTranscribe ? 'text-support dark:text-support-dark' : 'text-ink-light-muted dark:text-ink-muted'}"
          strokeWidth={1.5}
        />
        <span class="hidden lg:inline">{studio.isEnglish ? 'Enhance' : 'تحسين الصوت'}</span>
        {#if studio.enhanceBeforeTranscribe}
          <span class="w-1.5 h-1.5 rounded-full bg-support dark:bg-support-dark shrink-0"></span>
        {/if}
      </button>

      <!-- Model & RAM Telemetry Pill -->
      <div class="relative" use:clickOutside={() => (modelMenuOpen = false)}>
        <button
          type="button"
          onclick={() => (modelMenuOpen = !modelMenuOpen)}
          class="h-8 px-2.5 rounded-lg text-xs font-mono tabular-nums border flex items-center gap-2 transition-colors duration-150 {!studio.hasAnyWhisperModel
            ? 'border-warn/45 dark:border-warn-dark/45 bg-warn/10 dark:bg-warn-dark/10 text-warn dark:text-warn-dark'
            : studio.telemetry.loaded_model_id
              ? 'border-brand-600/35 dark:border-brand-500/35 bg-brand-500/10 text-brand-700 dark:text-brand-400'
              : 'border-studio-light-border dark:border-studio-border bg-studio-light-panel/70 dark:bg-studio-panel text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
          title={studio.isEnglish ? 'Whisper Model and Memory' : 'نموذج Whisper والذاكرة'}
        >
          <Cpu class="w-4 h-4 shrink-0" strokeWidth={1.5} />
          <bdi dir="ltr" class="hidden xl:inline max-w-[128px] truncate">
            {#if !studio.hasAnyWhisperModel}
              No model
            {:else if studio.telemetry.loaded_model_id}
              {studio.telemetry.loaded_model_id}
            {:else}
              {studio.modelId}
            {/if}
          </bdi>
          {#if studio.telemetry.rss_mb > 0}
            <bdi dir="ltr" class="opacity-75">
              {Math.round(studio.telemetry.rss_mb)} MB
            </bdi>
          {/if}
        </button>

        {#if modelMenuOpen}
          <div class="studio-popover absolute end-0 mt-2 w-64 rounded-xl p-3 z-50 text-[13px] space-y-3">
            <div class="px-3 py-2 rounded-lg bg-studio-light-panel dark:bg-studio-bg border border-studio-light-border dark:border-studio-border space-y-1">
              <div class="flex items-center justify-between text-ink-light-secondary dark:text-ink-secondary">
                <span>{studio.isEnglish ? 'App memory' : 'استهلاك الذاكرة'}</span>
                <bdi dir="ltr" class="font-mono text-xs font-medium tabular-nums text-ink-light dark:text-ink">
                  {studio.telemetry.rss_mb.toFixed(0)} MB
                </bdi>
              </div>
              <div class="flex items-center justify-between text-ink-light-secondary dark:text-ink-secondary">
                <span>{studio.isEnglish ? 'Loaded in RAM' : 'محمّل بالذاكرة'}</span>
                <bdi dir="ltr" class="font-mono text-xs font-medium {studio.telemetry.loaded_model_id ? 'text-brand-700 dark:text-brand-400' : 'text-ink-light-muted dark:text-ink-muted'}">
                  {studio.telemetry.loaded_model_id ?? (studio.isEnglish ? 'Idle' : 'فارغ')}
                </bdi>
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
                class="btn-secondary w-full h-8 px-3 rounded-lg text-[13px] font-medium flex items-center justify-center gap-2 disabled:opacity-40"
              >
                <Zap class="w-4 h-4 text-warn dark:text-warn-dark" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Unload model' : 'تفريغ النموذج'}</span>
              </button>
            {/if}

            <button
              type="button"
              onclick={() => {
                studio.showModelManager = true;
                modelMenuOpen = false;
              }}
              class="btn-primary w-full h-8 px-3 rounded-lg text-[13px] font-medium flex items-center justify-center gap-2"
            >
              <Download class="w-4 h-4" strokeWidth={1.5} />
              <span>{studio.isEnglish ? 'Model manager' : 'مدير النماذج'}</span>
            </button>
          </div>
        {/if}
      </div>

      <!-- Version History -->
      {#if studio.activeProject && studio.currentView === 'workspace'}
        <div class="relative" use:clickOutside={() => (historyOpen = false)}>
          <button
            type="button"
            onclick={() => (historyOpen = !historyOpen)}
            class="h-8 px-2.5 rounded-lg text-[13px] font-medium border border-studio-light-border dark:border-studio-border hover:bg-studio-light-panel dark:hover:bg-studio-elevated text-ink-light-secondary dark:text-ink-secondary flex items-center gap-2 transition-colors duration-150"
            title={studio.isEnglish ? 'Version snapshots' : 'نسخ المشروع'}
          >
            <Clock class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
            {#if studio.activeVersionObj}
              <bdi dir="ltr" class="font-mono text-xs tabular-nums text-brand-700 dark:text-brand-400">
                v{studio.activeVersionObj.versionNumber}
              </bdi>
            {/if}
          </button>

          {#if historyOpen}
            <div class="studio-popover absolute end-0 mt-2 w-80 rounded-xl py-2 z-50 text-[13px]">
              <div class="px-3 pb-2 border-b border-studio-light-border dark:border-studio-border flex items-center justify-between">
                <span class="font-medium text-ink-light dark:text-ink">
                  {studio.isEnglish ? 'Project snapshots' : 'نسخ المشروع'}
                </span>
                {#if studio.cues.length > 0}
                  <button
                    type="button"
                    onclick={() => void studio.createManualSnapshot()}
                    class="btn-secondary h-7 px-2.5 rounded-md text-xs font-medium flex items-center gap-1.5"
                  >
                    <Camera class="w-4 h-4 text-brand-600 dark:text-brand-400" strokeWidth={1.5} />
                    <span>{studio.isEnglish ? 'Snapshot' : 'لقطة'}</span>
                  </button>
                {/if}
              </div>
              <div class="max-h-60 overflow-y-auto divide-y divide-studio-light-border dark:divide-studio-border">
                {#if studio.versions.length === 0}
                  <div class="px-3 py-6 text-center text-ink-light-muted dark:text-ink-muted">
                    {studio.isEnglish ? 'No snapshots yet' : 'لا توجد نسخ بعد'}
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
                      class="px-3 py-2 flex items-center justify-between gap-2 cursor-pointer transition-colors duration-150 {studio.activeVersionId === ver.id
                        ? 'bg-brand-500/12'
                        : 'hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
                    >
                      <div class="min-w-0 flex-1">
                        <div class="flex items-center gap-2">
                          <bdi dir="ltr" class="font-mono text-xs tabular-nums font-medium {studio.activeVersionId === ver.id ? 'text-brand-700 dark:text-brand-400' : 'text-ink-light-muted dark:text-ink-muted'}">
                            v{ver.versionNumber}
                          </bdi>
                          <span class="font-medium text-ink-light dark:text-ink truncate"><bdi>{ver.label}</bdi></span>
                          {#if ver.isModified}
                            <span class="text-xs text-warn dark:text-warn-dark">
                              {studio.isEnglish ? 'Edited' : 'معدّل'}
                            </span>
                          {/if}
                        </div>
                        <div class="text-xs text-ink-light-muted dark:text-ink-muted mt-0.5 flex items-center gap-2">
                          <span class="tabular-nums">{ver.cueCount} {studio.isEnglish ? 'cues' : 'سطر'}</span>
                          <span>·</span>
                          <bdi dir="ltr" class="font-mono tabular-nums">{formatTimeShort(ver.updatedAt, studio.isEnglish)}</bdi>
                        </div>
                      </div>
                      <button
                        type="button"
                        onclick={(e) => {
                          e.stopPropagation();
                          void studio.deleteVersionById(ver.id);
                        }}
                        class="h-7 w-7 rounded-md flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark hover:bg-err/10 transition-colors duration-150"
                        aria-label="Delete version"
                      >
                        <Trash2 class="w-4 h-4" strokeWidth={1.5} />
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
      {#if studio.cues.length > 0 && studio.currentView === 'workspace'}
        <div class="relative inline-flex items-center" use:clickOutside={() => (exportOpen = false)}>
          <button
            type="button"
            onclick={() => void studio.quickSaveSrt()}
            class="btn-primary h-8 px-3 rounded-s-lg text-[13px] font-medium flex items-center gap-2"
            title={studio.isEnglish ? 'Save SRT (Ctrl+S)' : 'حفظ SRT (Ctrl+S)'}
          >
            <Save class="w-4 h-4" strokeWidth={1.5} />
            <span class="hidden sm:inline">{studio.isEnglish ? 'Save' : 'حفظ'}</span>
          </button>
          <button
            type="button"
            onclick={() => (exportOpen = !exportOpen)}
            class="btn-primary h-8 px-2 rounded-e-lg border-s border-black/15 dark:border-black/20 flex items-center justify-center"
            aria-label="Export options"
          >
            <ChevronDown class="w-4 h-4" strokeWidth={1.5} />
          </button>

          {#if exportOpen}
            <div class="studio-popover absolute end-0 top-full mt-2 w-64 rounded-xl py-2 z-50 text-[13px]">
              <div class="px-3 py-1 text-xs font-medium text-ink-light-muted dark:text-ink-muted">
                {studio.isEnglish ? 'Export subtitles' : 'تصدير ملف الترجمة'}
              </div>
              <button
                type="button"
                onclick={() => {
                  void studio.exportFileAs('srt');
                  exportOpen = false;
                }}
                class="w-full px-3 py-2 text-start hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center justify-between transition-colors duration-150"
              >
                <span class="font-medium text-ink-light dark:text-ink">SubRip</span>
                <bdi dir="ltr" class="studio-badge-brand">SRT</bdi>
              </button>
              <button
                type="button"
                onclick={() => {
                  void studio.exportFileAs('vtt');
                  exportOpen = false;
                }}
                class="w-full px-3 py-2 text-start hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center justify-between text-ink-light-secondary dark:text-ink-secondary transition-colors duration-150"
              >
                <span>WebVTT</span>
                <bdi dir="ltr" class="font-mono text-xs text-ink-light-muted dark:text-ink-muted">VTT</bdi>
              </button>
              <button
                type="button"
                onclick={() => {
                  void studio.exportFileAs('txt');
                  exportOpen = false;
                }}
                class="w-full px-3 py-2 text-start hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center justify-between text-ink-light-secondary dark:text-ink-secondary transition-colors duration-150"
              >
                <span>{studio.isEnglish ? 'Plain transcript' : 'نص مفرغ'}</span>
                <bdi dir="ltr" class="font-mono text-xs text-ink-light-muted dark:text-ink-muted">TXT</bdi>
              </button>
              <div class="my-1 border-t border-studio-light-border dark:border-studio-border"></div>
              <button
                type="button"
                onclick={() => {
                  void studio.copySrtToClipboard();
                  exportOpen = false;
                }}
                class="w-full px-3 py-2 text-start hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center gap-2 text-ink-light-secondary dark:text-ink-secondary transition-colors duration-150"
              >
                <Copy class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
                <span>{studio.isEnglish ? 'Copy SRT' : 'نسخ SRT'}</span>
              </button>
              <div class="mt-1 pt-2 px-3 pb-1 border-t border-studio-light-border dark:border-studio-border">
                <label class="flex items-center justify-between cursor-pointer text-xs text-ink-light-secondary dark:text-ink-secondary">
                  <span>{studio.isEnglish ? 'YouTube RTL mark (RLM)' : 'علامة اتجاه يوتيوب (RLM)'}</span>
                  <input
                    type="checkbox"
                    checked={studio.useRtlMark}
                    onchange={(e) => {
                      studio.useRtlMark = e.currentTarget.checked;
                      studio.persistConfig();
                    }}
                    class="rounded"
                  />
                </label>
              </div>
              {#if studio.activeProject && studio.activeProject.exports.length > 0}
                <div class="mt-1 pt-2 px-3 pb-1 border-t border-studio-light-border dark:border-studio-border space-y-2">
                  <div class="text-xs font-medium text-ink-light-muted dark:text-ink-muted flex items-center gap-2">
                    <FileCheck2 class="w-4 h-4 text-brand-600 dark:text-brand-400" strokeWidth={1.5} />
                    <span>{studio.isEnglish ? 'Saved exports' : 'الملفات المصدّرة'}</span>
                  </div>
                  <div class="max-h-36 overflow-y-auto space-y-1">
                    {#each studio.activeProject.exports.slice(0, 5) as exp (exp.id)}
                      <div class="flex items-center justify-between gap-2 rounded-lg bg-studio-light-panel dark:bg-studio-bg px-2 py-1 text-xs">
                        <div class="min-w-0 flex-1 flex items-center gap-2" dir="ltr" title={exp.filePath}>
                          <span class="font-mono text-xs text-brand-700 dark:text-brand-400 shrink-0 uppercase">
                            {exp.format}
                          </span>
                          <span class="font-mono truncate text-ink-light dark:text-ink">
                            {basenameOf(exp.filePath)}
                          </span>
                        </div>
                        <button
                          type="button"
                          onclick={() => {
                            void revealInFileManager(exp.filePath);
                            exportOpen = false;
                          }}
                          class="p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-brand-600 dark:hover:text-brand-400 shrink-0"
                          title={studio.isEnglish ? 'Reveal in folder' : 'فتح المجلد'}
                          aria-label="Reveal export"
                        >
                          <FolderOpen class="w-4 h-4" strokeWidth={1.5} />
                        </button>
                        <button
                          type="button"
                          onclick={() => void studio.copyPathToClipboard(exp.filePath)}
                          class="p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink shrink-0"
                          title={studio.isEnglish ? 'Copy path' : 'نسخ المسار'}
                          aria-label="Copy path"
                        >
                          <Copy class="w-4 h-4" strokeWidth={1.5} />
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
        class="h-8 px-2 rounded-lg border border-studio-light-border dark:border-studio-border hover:bg-studio-light-panel dark:hover:bg-studio-elevated text-ink-light-secondary dark:text-ink-secondary flex items-center gap-2 text-xs transition-colors duration-150"
        title={studio.isEnglish ? 'Command palette (Ctrl+K)' : 'لوحة الأوامر (Ctrl+K)'}
      >
        <Command class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
        <kbd dir="ltr" class="hidden xl:inline studio-kbd">Ctrl+K</kbd>
      </button>

      <!-- Settings -->
      <button
        type="button"
        onclick={() => (studio.showSettingsModal = true)}
        class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
        title={studio.isEnglish ? 'Settings' : 'الإعدادات'}
        aria-label="Settings"
      >
        <Settings class="w-4 h-4" strokeWidth={1.5} />
      </button>

      <!-- Lang Toggle -->
      <button
        type="button"
        onclick={() => studio.toggleLanguage()}
        class="h-8 px-2 rounded-lg text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
        title={studio.isEnglish ? 'Switch to Arabic' : 'Switch to English'}
      >
        {studio.isEnglish ? 'عربي' : 'EN'}
      </button>

      <!-- Theme Toggle -->
      <button
        type="button"
        onclick={() => studio.toggleTheme()}
        class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
        aria-label="Toggle theme"
      >
        {#if studio.isDark}
          <Sun class="w-4 h-4 text-warn-dark" strokeWidth={1.5} />
        {:else}
          <Moon class="w-4 h-4" strokeWidth={1.5} />
        {/if}
      </button>
    </div>
  </div>

  <!-- Frameless Window Controls — pinned to physical right corner -->
  <div class="no-drag flex items-center gap-1 pl-2 border-l border-studio-light-border dark:border-studio-border shrink-0">
    <button
      type="button"
      onclick={() => void studio.minimizeWindow()}
      class="w-8 h-8 rounded-md flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink transition-colors duration-150"
      aria-label="Minimize"
    >
      <Minus class="w-4 h-4" strokeWidth={1.5} />
    </button>
    <button
      type="button"
      onclick={() => void studio.toggleMaximizeWindow()}
      class="w-8 h-8 rounded-md flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink transition-colors duration-150"
      aria-label="Maximize"
    >
      {#if studio.isMaximized}
        <Minimize2 class="w-4 h-4" strokeWidth={1.5} />
      {:else}
        <Maximize2 class="w-4 h-4" strokeWidth={1.5} />
      {/if}
    </button>
    <button
      type="button"
      onclick={() => void studio.closeWindow()}
      class="w-8 h-8 rounded-md flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:bg-err dark:hover:bg-err-dark hover:text-white transition-colors duration-150"
      aria-label="Close"
    >
      <X class="w-4 h-4" strokeWidth={1.5} />
    </button>
  </div>
</header>
