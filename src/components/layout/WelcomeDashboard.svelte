<script lang="ts">
  import {
    AlertTriangle,
    ArrowRight,
    ArrowUpDown,
    Check,
    ChevronDown,
    Clock,
    Copy,
    Download,
    ExternalLink,
    FileAudio,
    FileCheck2,
    FilePlus2,
    FileText,
    Film,
    FolderOpen,
    Layers,
    LayoutGrid,
    List,
    Pencil,
    Search,
    Trash2,
    Upload,
    Volume2,
    X,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { formatPlayerTime } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';
  import { revealInFileManager } from '../../lib/tauri';
  import type { ProjectMeta } from '../../lib/types';
  import { dialectCode, formatDateShort } from '../../lib/ui';

  type MediaFilter = 'all' | 'tts' | 'video' | 'audio' | 'srt' | 'exported';
  type SortMode = 'updated' | 'title' | 'cues' | 'duration';

  const SORT_OPTIONS: Array<{ id: SortMode; en: string; ar: string }> = [
    { id: 'updated', en: 'Recently updated', ar: 'الأحدث تعديلاً' },
    { id: 'title', en: 'Name', ar: 'الاسم' },
    { id: 'cues', en: 'Cue count', ar: 'عدد الأسطر' },
    { id: 'duration', en: 'Duration', ar: 'المدة الزمنية' },
  ];

  let searchQuery = $state('');
  let mediaFilter = $state<MediaFilter>('all');
  let sortMode = $state<SortMode>('updated');
  let sortMenuOpen = $state(false);
  let viewMode = $state<'list' | 'grid'>('list');

  let renamingId = $state<string | null>(null);
  let renameDraft = $state('');
  let confirmingDeleteId = $state<string | null>(null);
  let openExportsId = $state<string | null>(null);

  const currentSortLabel = $derived.by(() => {
    const opt = SORT_OPTIONS.find((o) => o.id === sortMode) ?? SORT_OPTIONS[0];
    return studio.isEnglish ? opt.en : opt.ar;
  });

  function dialectName(id: string): string {
    const d = studio.dialects.find((x) => x.id === id);
    if (!d) return id;
    return studio.isEnglish ? d.name_en : d.name_ar;
  }

  function basenameOf(path: string): string {
    const parts = path.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  function dirnameOf(path: string): string {
    const idx = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
    return idx > 0 ? path.slice(0, idx) : '';
  }

  function isTts(p: ProjectMeta): boolean {
    return p.projectType === 'tts';
  }

  function ttsVoiceName(voiceId: string): string {
    const found = studio.ttsCatalog?.voices.find((v) => v.id === voiceId);
    if (!found) return voiceId;
    return studio.isEnglish ? found.nameEn : found.nameAr;
  }

  const filterCounts = $derived.by(() => {
    const list = studio.projects;
    let tts = 0;
    let video = 0;
    let audio = 0;
    let srt = 0;
    let exported = 0;
    for (const p of list) {
      if (isTts(p)) tts += 1;
      else if (p.hasVideo) video += 1;
      else if (p.mediaPath) audio += 1;
      else srt += 1;
      if (p.exports.length > 0) exported += 1;
    }
    return { all: list.length, tts, video, audio, srt, exported };
  });

  const filteredProjects = $derived.by<ProjectMeta[]>(() => {
    const q = searchQuery.trim().toLowerCase();
    const list = studio.projects.filter((p) => {
      if (mediaFilter === 'tts' && !isTts(p)) return false;
      if (mediaFilter === 'video' && (isTts(p) || !p.hasVideo)) return false;
      if (mediaFilter === 'audio' && (isTts(p) || p.hasVideo || !p.mediaPath)) return false;
      if (mediaFilter === 'srt' && (isTts(p) || Boolean(p.mediaPath))) return false;
      if (mediaFilter === 'exported' && p.exports.length === 0) return false;

      if (!q) return true;
      if (p.title.toLowerCase().includes(q)) return true;
      if (p.mediaFilename.toLowerCase().includes(q)) return true;
      if (p.dialectId.toLowerCase().includes(q)) return true;
      if (p.modelId.toLowerCase().includes(q)) return true;
      if (p.ttsPayload?.text && p.ttsPayload.text.toLowerCase().includes(q)) return true;
      if (p.exports.some((e) => e.filePath.toLowerCase().includes(q))) return true;
      return false;
    });

    const sorted = [...list];
    if (sortMode === 'title') {
      sorted.sort((a, b) => a.title.localeCompare(b.title));
    } else if (sortMode === 'cues') {
      sorted.sort((a, b) => b.cueCount - a.cueCount || b.updatedAt - a.updatedAt);
    } else if (sortMode === 'duration') {
      sorted.sort((a, b) => b.mediaDuration - a.mediaDuration || b.updatedAt - a.updatedAt);
    } else {
      sorted.sort((a, b) => b.updatedAt - a.updatedAt);
    }
    return sorted;
  });

  function beginRename(prj: ProjectMeta, e: MouseEvent) {
    e.stopPropagation();
    confirmingDeleteId = null;
    openExportsId = null;
    renamingId = prj.id;
    renameDraft = prj.title;
  }

  async function commitRename(projectId: string) {
    const trimmed = renameDraft.trim();
    renamingId = null;
    if (!trimmed) return;
    await studio.renameProjectById(projectId, trimmed);
  }

  function cancelRename() {
    renamingId = null;
    renameDraft = '';
  }

  function toggleExportsPopover(projectId: string, e: MouseEvent) {
    e.stopPropagation();
    confirmingDeleteId = null;
    openExportsId = openExportsId === projectId ? null : projectId;
  }
</script>

<div class="flex-1 overflow-y-auto p-6 bg-studio-light-bg dark:bg-studio-bg">
  <div class="max-w-6xl mx-auto space-y-6 animate-studio-enter">
    <!-- First-Run Model Notice -->
    {#if studio.modelsCatalog && !studio.hasAnyWhisperModel}
      <div class="rounded-xl border border-warn/35 dark:border-warn-dark/35 bg-warn/8 dark:bg-warn-dark/10 px-4 py-3 flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3">
        <div class="flex items-center gap-3">
          <AlertTriangle class="w-4 h-4 text-warn dark:text-warn-dark shrink-0" strokeWidth={1.5} />
          <span class="text-[13px] text-ink-light dark:text-ink">
            {studio.isEnglish
              ? 'No Whisper model downloaded yet — download one for offline transcription or import an SRT file'
              : 'لم يتم تنزيل نموذج Whisper محلي بعد — حمّل نموذجاً للتفريغ المحلي أو استورد ملف SRT مباشرة'}
          </span>
        </div>
        <button
          type="button"
          onclick={() => (studio.showModelManager = true)}
          class="btn-primary h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-2 shrink-0"
        >
          <Download class="w-4 h-4" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Download model' : 'تحميل نموذج'}</span>
        </button>
      </div>
    {/if}

    <!-- Page Header + Emerald Primary CTA + Supporting Teal Voiceover Action -->
    <div class="flex flex-col lg:flex-row lg:items-center justify-between gap-4">
      <div class="flex items-center gap-3 flex-wrap min-w-0">
        <h1 class="text-xl font-medium text-ink-light dark:text-ink">
          {studio.isEnglish ? 'Projects' : 'المشاريع'}
        </h1>
        {#if studio.projects.length > 0}
          <bdi dir="ltr" class="studio-badge-brand">
            {studio.projects.length}
          </bdi>
        {/if}
        {#if studio.activeProject}
          <button
            type="button"
            onclick={() => studio.returnToWorkspace()}
            class="h-8 px-3 rounded-lg border border-brand-600/35 dark:border-brand-500/35 bg-brand-500/10 text-brand-700 dark:text-brand-400 text-[13px] font-medium flex items-center gap-2 transition-colors duration-150 hover:bg-brand-500/16"
          >
            <span class="truncate max-w-[200px]">
              {studio.isEnglish ? 'Resume' : 'متابعة'}: <bdi>{studio.activeProject.title}</bdi>
            </span>
            <ArrowRight class="w-4 h-4 icon-directional shrink-0" strokeWidth={1.5} />
          </button>
        {/if}
      </div>

      <!-- Actions: Primary Emerald + Supporting Teal + Quiet Secondary -->
      <div class="flex flex-wrap items-center gap-2 shrink-0">
        <button
          type="button"
          onclick={() => void studio.pickAndOpenMedia()}
          class="btn-primary h-9 px-4 rounded-lg text-[13px] font-medium flex items-center gap-2"
        >
          <FolderOpen class="w-4 h-4" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'New from media' : 'مشروع من فيديو أو صوت'}</span>
        </button>

        <button
          type="button"
          onclick={() => void studio.createNewTtsProject()}
          class="btn-support h-9 px-3 rounded-lg text-[13px] font-medium flex items-center gap-2"
        >
          <Volume2 class="w-4 h-4" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'New voiceover' : 'تعليق صوتي جديد'}</span>
        </button>

        <button
          type="button"
          onclick={() => void studio.pickAndImportSrt()}
          class="btn-secondary h-9 px-3 rounded-lg text-[13px] font-medium flex items-center gap-2"
        >
          <Upload class="w-4 h-4 text-brand-600 dark:text-brand-400" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Import SRT' : 'استيراد SRT'}</span>
        </button>

        <button
          type="button"
          onclick={() => void studio.pickAndEnqueueBatch()}
          class="btn-secondary h-9 px-3 rounded-lg text-[13px] font-medium flex items-center gap-2"
        >
          <Layers class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Batch' : 'دفعة'}</span>
        </button>

        <button
          type="button"
          onclick={() => void studio.createBlankProject()}
          class="h-9 px-3 rounded-lg text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center gap-2 transition-colors duration-150"
        >
          <FilePlus2 class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Blank' : 'فارغ'}</span>
        </button>
      </div>
    </div>

    <!-- Recent Projects Content -->
    {#if studio.projects.length === 0}
      <div
        class="rounded-2xl border border-dashed p-12 text-center space-y-4 transition-colors duration-150 {studio.dragOver
          ? 'border-brand-500 bg-brand-500/8'
          : 'border-studio-light-border-strong dark:border-studio-border-strong bg-studio-light-chrome dark:bg-studio-panel'}"
      >
        <div class="w-10 h-10 rounded-xl bg-brand-500/12 border border-brand-500/25 text-brand-600 dark:text-brand-400 mx-auto flex items-center justify-center">
          <Clock class="w-4 h-4" strokeWidth={1.5} />
        </div>
        <div class="space-y-1 max-w-md mx-auto">
          <h2 class="text-base font-medium text-ink-light dark:text-ink">
            {studio.isEnglish ? 'No projects yet' : 'لا توجد مشاريع بعد'}
          </h2>
          <p class="text-[13px] text-ink-light-secondary dark:text-ink-secondary leading-[1.7]">
            {studio.isEnglish
              ? 'Drop a video, audio, or SRT file anywhere to create your first project. Saved export locations are tracked automatically.'
              : 'اسحب ملف فيديو أو صوت أو SRT في أي مكان لإنشاء أول مشروع. يتم حفظ المشاريع ومسارات التصدير تلقائياً.'}
          </p>
        </div>
        <div class="flex flex-wrap items-center justify-center gap-2 pt-2">
          <button
            type="button"
            onclick={() => void studio.pickAndOpenMedia()}
            class="btn-primary h-9 px-4 rounded-lg text-[13px] font-medium flex items-center gap-2"
          >
            <FolderOpen class="w-4 h-4" strokeWidth={1.5} />
            <span>{studio.isEnglish ? 'Open video or audio' : 'اختيار فيديو أو صوت'}</span>
          </button>
          <button
            type="button"
            onclick={() => void studio.createNewTtsProject()}
            class="btn-support h-9 px-4 rounded-lg text-[13px] font-medium flex items-center gap-2"
          >
            <Volume2 class="w-4 h-4" strokeWidth={1.5} />
            <span>{studio.isEnglish ? 'New voiceover' : 'تعليق صوتي جديد'}</span>
          </button>
          <button
            type="button"
            onclick={() => (studio.showModelManager = true)}
            class="h-9 px-3 rounded-lg text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center gap-2 transition-colors duration-150"
          >
            <Download class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
            <span>{studio.isEnglish ? 'Whisper models' : 'نماذج Whisper'}</span>
          </button>
        </div>
      </div>
    {:else}
      <!-- Filter, Search, Sort & View Controls -->
      <div class="rounded-xl border border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-panel p-2 flex flex-wrap items-center justify-between gap-2">
        <div class="flex flex-wrap items-center gap-2 flex-1 min-w-[240px]">
          <div class="relative w-full sm:w-60">
            <Search class="w-4 h-4 text-ink-light-muted dark:text-ink-muted absolute start-3 top-1/2 -translate-y-1/2 pointer-events-none" strokeWidth={1.5} />
            <input
              type="text"
              bind:value={searchQuery}
              placeholder={studio.isEnglish ? 'Search' : 'بحث'}
              class="w-full h-8 bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border rounded-lg ps-9 pe-8 text-[13px] text-ink-light dark:text-ink placeholder:text-ink-light-muted dark:placeholder:text-ink-muted focus:outline-none focus:border-brand-500 select-text"
            />
            {#if searchQuery}
              <button
                type="button"
                onclick={() => (searchQuery = '')}
                class="absolute end-2 top-1/2 -translate-y-1/2 p-0.5 text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink"
                aria-label="Clear search"
              >
                <X class="w-4 h-4" strokeWidth={1.5} />
              </button>
            {/if}
          </div>

          <div class="flex items-center gap-1 flex-wrap text-xs">
            {#each [
              { id: 'all', en: 'All', ar: 'الكل', count: filterCounts.all },
              { id: 'tts', en: 'Voiceover', ar: 'تعليق صوتي', count: filterCounts.tts },
              { id: 'exported', en: 'Exported', ar: 'مُصدَّر', count: filterCounts.exported },
              { id: 'video', en: 'Video', ar: 'فيديو', count: filterCounts.video },
              { id: 'audio', en: 'Audio', ar: 'صوت', count: filterCounts.audio },
              { id: 'srt', en: 'SRT', ar: 'SRT', count: filterCounts.srt },
            ] as tab (tab.id)}
              <button
                type="button"
                onclick={() => (mediaFilter = tab.id as MediaFilter)}
                class="h-8 px-2.5 rounded-lg font-medium transition-colors duration-150 flex items-center gap-1.5 {mediaFilter === tab.id
                  ? 'studio-active-surface text-brand-700 dark:text-brand-400'
                  : 'text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
              >
                <span>{studio.isEnglish ? tab.en : tab.ar}</span>
                <bdi dir="ltr" class="font-mono tabular-nums text-xs {mediaFilter === tab.id ? 'text-brand-700 dark:text-brand-400' : 'text-ink-light-muted dark:text-ink-muted'}">
                  {tab.count}
                </bdi>
              </button>
            {/each}
          </div>
        </div>

        <div class="flex items-center gap-2 shrink-0">
          <!-- Sort Popover -->
          <div class="relative" use:clickOutside={() => (sortMenuOpen = false)}>
            <button
              type="button"
              onclick={() => (sortMenuOpen = !sortMenuOpen)}
              class="h-8 px-3 rounded-lg bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border hover:border-brand-500/45 text-[13px] font-medium text-ink-light-secondary dark:text-ink-secondary flex items-center gap-2 transition-colors duration-150"
              aria-label="Sort projects"
            >
              <ArrowUpDown class="w-4 h-4 text-brand-600 dark:text-brand-400 shrink-0" strokeWidth={1.5} />
              <span>{currentSortLabel}</span>
              <ChevronDown
                class="w-4 h-4 text-ink-light-muted dark:text-ink-muted transition-transform duration-150 {sortMenuOpen ? 'rotate-180' : ''}"
                strokeWidth={1.5}
              />
            </button>

            {#if sortMenuOpen}
              <div class="studio-popover absolute end-0 mt-2 w-48 rounded-xl p-1.5 z-50 space-y-0.5">
                {#each SORT_OPTIONS as opt (opt.id)}
                  <button
                    type="button"
                    onclick={() => {
                      sortMode = opt.id;
                      sortMenuOpen = false;
                    }}
                    class="w-full px-2.5 py-2 rounded-lg text-start text-[13px] flex items-center justify-between gap-2 transition-colors duration-150 {sortMode === opt.id
                      ? 'bg-brand-500/14 text-ink-light dark:text-ink font-medium'
                      : 'text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
                  >
                    <span>{studio.isEnglish ? opt.en : opt.ar}</span>
                    {#if sortMode === opt.id}
                      <Check class="w-4 h-4 text-brand-600 dark:text-brand-400 shrink-0" strokeWidth={1.75} />
                    {/if}
                  </button>
                {/each}
              </div>
            {/if}
          </div>

          <!-- List / Grid Toggle -->
          <div class="inline-flex rounded-lg border border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg p-0.5">
            <button
              type="button"
              onclick={() => (viewMode = 'list')}
              class="h-7 w-7 rounded-md flex items-center justify-center transition-colors duration-150 {viewMode === 'list'
                ? 'studio-active-surface text-brand-700 dark:text-brand-400'
                : 'text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink'}"
              title={studio.isEnglish ? 'List view' : 'عرض قائمة'}
              aria-label="List view"
            >
              <List class="w-4 h-4" strokeWidth={1.5} />
            </button>
            <button
              type="button"
              onclick={() => (viewMode = 'grid')}
              class="h-7 w-7 rounded-md flex items-center justify-center transition-colors duration-150 {viewMode === 'grid'
                ? 'studio-active-surface text-brand-700 dark:text-brand-400'
                : 'text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink'}"
              title={studio.isEnglish ? 'Grid view' : 'عرض شبكي'}
              aria-label="Grid view"
            >
              <LayoutGrid class="w-4 h-4" strokeWidth={1.5} />
            </button>
          </div>
        </div>
      </div>

      <!-- Projects List / Grid -->
      {#if filteredProjects.length === 0}
        <div class="rounded-xl border border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-panel py-12 text-center space-y-2 text-[13px] text-ink-light-muted dark:text-ink-muted">
          <div>
            {studio.isEnglish ? 'No projects match this filter' : 'لا توجد مشاريع مطابقة للتصفية'}
          </div>
          <button
            type="button"
            onclick={() => {
              searchQuery = '';
              mediaFilter = 'all';
            }}
            class="text-brand-700 dark:text-brand-400 font-medium hover:underline"
          >
            {studio.isEnglish ? 'Reset filters' : 'إعادة ضبط التصفية'}
          </button>
        </div>
      {:else if viewMode === 'list'}
        <div class="rounded-xl border border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-panel divide-y divide-studio-light-border dark:divide-studio-border">
          {#each filteredProjects as prj (prj.id)}
            {@const prjIsTts = isTts(prj)}
            {@const isCurrent = prjIsTts ? studio.activeTtsProject?.id === prj.id : studio.activeProject?.id === prj.id}
            <div
              role="button"
              tabindex="0"
              onclick={() => {
                if (renamingId !== prj.id) {
                  void studio.openProject(prj.id);
                }
              }}
              onkeydown={(e) => {
                if (renamingId !== prj.id && (e.key === 'Enter' || e.key === ' ')) {
                  e.preventDefault();
                  void studio.openProject(prj.id);
                }
              }}
              class="group px-4 py-3 flex items-center justify-between gap-4 text-start transition-colors duration-150 cursor-pointer first:rounded-t-xl last:rounded-b-xl {isCurrent
                ? 'bg-brand-500/10'
                : 'hover:bg-studio-light-panel dark:hover:bg-studio-elevated/60'}"
            >
              <!-- Start: Harmonious Media Icon + Title + Subtitle -->
              <div class="flex items-center gap-3 min-w-0 flex-1">
                <div class="w-8 h-8 rounded-lg shrink-0 flex items-center justify-center border {prjIsTts
                  ? 'bg-support/12 dark:bg-support-dark/12 border-support/25 dark:border-support-dark/25 text-support dark:text-support-dark'
                  : prj.hasVideo
                    ? 'bg-brand-500/12 border-brand-500/25 text-brand-600 dark:text-brand-400'
                    : prj.mediaPath
                      ? 'bg-support/10 dark:bg-support-dark/10 border-support/20 dark:border-support-dark/20 text-support dark:text-support-dark'
                      : 'bg-studio-light-panel dark:bg-studio-elevated border-studio-light-border dark:border-studio-border text-ink-light-muted dark:text-ink-muted'}">
                  {#if prjIsTts}
                    <Volume2 class="w-4 h-4" strokeWidth={1.5} />
                  {:else if prj.hasVideo}
                    <Film class="w-4 h-4" strokeWidth={1.5} />
                  {:else if prj.mediaPath}
                    <FileAudio class="w-4 h-4" strokeWidth={1.5} />
                  {:else}
                    <FileText class="w-4 h-4" strokeWidth={1.5} />
                  {/if}
                </div>

                <div class="min-w-0 flex-1">
                  {#if renamingId === prj.id}
                    <!-- svelte-ignore a11y_no_static_element_interactions -->
                    <div
                      onclick={(e) => e.stopPropagation()}
                      onkeydown={(e) => e.stopPropagation()}
                      class="flex items-center gap-2 max-w-sm"
                    >
                      <input
                        type="text"
                        bind:value={renameDraft}
                        dir="auto"
                        onkeydown={(e) => {
                          if (e.key === 'Enter') void commitRename(prj.id);
                          else if (e.key === 'Escape') cancelRename();
                        }}
                        class="flex-1 min-w-0 h-8 px-2 rounded-md bg-studio-light-bg dark:bg-studio-bg border border-brand-500 text-[13px] font-medium text-ink-light dark:text-ink focus:outline-none select-text"
                      />
                      <button
                        type="button"
                        onclick={() => void commitRename(prj.id)}
                        class="btn-primary h-8 w-8 rounded-md flex items-center justify-center"
                        aria-label="Save name"
                      >
                        <Check class="w-4 h-4" strokeWidth={1.5} />
                      </button>
                      <button
                        type="button"
                        onclick={cancelRename}
                        class="btn-secondary h-8 w-8 rounded-md flex items-center justify-center"
                        aria-label="Cancel rename"
                      >
                        <X class="w-4 h-4" strokeWidth={1.5} />
                      </button>
                    </div>
                  {:else}
                    <div class="flex items-center gap-2 min-w-0">
                      <span class="font-medium text-sm text-ink-light dark:text-ink truncate">
                        <bdi>{prj.title}</bdi>
                      </span>
                      {#if prjIsTts}
                        <bdi dir="ltr" class="studio-badge-support shrink-0">TTS</bdi>
                      {/if}
                      {#if isCurrent}
                        <span class="text-xs font-medium text-brand-700 dark:text-brand-400 shrink-0">
                          {studio.isEnglish ? 'Open' : 'مفتوح'}
                        </span>
                      {/if}
                      <span
                        class="hidden md:inline text-xs text-ink-light-muted dark:text-ink-muted truncate max-w-[240px]"
                        title={prjIsTts ? (prj.ttsPayload?.text || prj.modelId) : (prj.mediaPath || prj.mediaFilename)}
                      >
                        <bdi>{prjIsTts ? ttsVoiceName(prj.ttsPayload?.voiceId || prj.modelId) : (prj.mediaFilename || 'subtitles.srt')}</bdi>
                      </span>
                    </div>
                  {/if}
                </div>
              </div>

              <!-- Aligned Telemetry Columns -->
              <div class="hidden sm:flex items-center gap-4 text-xs text-ink-light-secondary dark:text-ink-secondary shrink-0 font-mono tabular-nums">
                {#if prjIsTts}
                  <span class="w-10 text-end text-support dark:text-support-dark" dir="ltr">
                    {(prj.ttsPayload?.language || 'AR').toUpperCase()}
                  </span>
                  <span class="w-20 text-end text-ink-light dark:text-ink" dir="ltr">
                    {prj.ttsPayload?.text?.trim().length ?? 0} ch
                  </span>
                {:else}
                  <span class="w-10 text-end text-brand-700 dark:text-brand-400" dir="ltr" title={dialectName(prj.dialectId)}>
                    {dialectCode(prj.dialectId)}
                  </span>
                  <span class="w-20 text-end text-ink-light dark:text-ink" dir="ltr">
                    {prj.cueCount} cues
                  </span>
                {/if}
                <span class="w-14 text-end text-ink-light-muted dark:text-ink-muted" dir="ltr">
                  {prj.mediaDuration > 0 ? formatPlayerTime(prj.mediaDuration) : '—'}
                </span>
                <span class="hidden lg:inline w-28 text-end truncate font-sans text-ink-light-muted dark:text-ink-muted">
                  {formatDateShort(prj.updatedAt, studio.isEnglish)}
                </span>
              </div>

              <!-- End: Exports & Row Actions -->
              <div class="flex items-center gap-1 shrink-0">
                <div
                  class="relative"
                  use:clickOutside={() => {
                    if (openExportsId === prj.id) openExportsId = null;
                  }}
                >
                  <button
                    type="button"
                    disabled={prj.exports.length === 0}
                    onclick={(e) => toggleExportsPopover(prj.id, e)}
                    class="h-8 px-2.5 rounded-lg text-xs font-medium border flex items-center gap-1.5 transition-colors duration-150 {prj.exports.length > 0
                      ? openExportsId === prj.id
                        ? 'studio-active-surface border-brand-500/60 text-brand-700 dark:text-brand-400'
                        : 'border-brand-600/30 dark:border-brand-500/30 bg-brand-500/8 text-brand-700 dark:text-brand-400 hover:bg-brand-500/15 cursor-pointer'
                      : 'border-transparent text-ink-light-muted dark:text-ink-muted opacity-40 cursor-default'}"
                    title={prj.exports.length > 0
                      ? studio.isEnglish
                        ? `View ${prj.exports.length} saved exports`
                        : `عرض ${prj.exports.length} ملفات مصدّرة`
                      : studio.isEnglish
                        ? 'No exports yet'
                        : 'لم يُصدَّر بعد'}
                  >
                    <FileCheck2 class="w-4 h-4 shrink-0" strokeWidth={1.5} />
                    <span>{studio.isEnglish ? 'Exports' : 'التصدير'}</span>
                    {#if prj.exports.length > 0}
                      <bdi dir="ltr" class="font-mono tabular-nums">{prj.exports.length}</bdi>
                    {/if}
                  </button>

                  {#if openExportsId === prj.id && prj.exports.length > 0}
                    <!-- svelte-ignore a11y_no_static_element_interactions -->
                    <div
                      onclick={(e) => e.stopPropagation()}
                      onkeydown={(e) => e.stopPropagation()}
                      class="studio-popover absolute end-0 mt-2 w-80 max-w-[85vw] rounded-xl p-3 z-50 space-y-2"
                    >
                      <div class="flex items-center justify-between text-xs font-medium text-ink-light-muted dark:text-ink-muted">
                        <span>{studio.isEnglish ? 'Saved export locations' : 'مسارات الملفات المصدّرة'}</span>
                        <bdi dir="ltr" class="font-mono tabular-nums">{prj.exports.length}</bdi>
                      </div>
                      <div class="max-h-56 overflow-y-auto space-y-1">
                        {#each prj.exports as exp (exp.id)}
                          <div class="flex items-center justify-between gap-2 rounded-lg px-2 py-2 bg-studio-light-panel dark:bg-studio-bg border border-studio-light-border dark:border-studio-border text-xs">
                            <div class="flex items-center gap-2 min-w-0 flex-1">
                              <bdi dir="ltr" class="studio-badge-brand shrink-0 uppercase">{exp.format}</bdi>
                              <div class="min-w-0 flex-1" dir="ltr" title={exp.filePath}>
                                <div class="font-mono font-medium text-ink-light dark:text-ink truncate">
                                  {basenameOf(exp.filePath)}
                                </div>
                                {#if dirnameOf(exp.filePath)}
                                  <div class="font-mono text-xs text-ink-light-muted dark:text-ink-muted truncate">
                                    {dirnameOf(exp.filePath)}
                                  </div>
                                {/if}
                              </div>
                              {#if !exp.existsOnDisk}
                                <span class="text-xs text-warn dark:text-warn-dark shrink-0">
                                  {studio.isEnglish ? 'Missing' : 'مفقود'}
                                </span>
                              {/if}
                            </div>

                            <div class="flex items-center gap-1 shrink-0">
                              {#if exp.existsOnDisk}
                                <button
                                  type="button"
                                  onclick={() => {
                                    void revealInFileManager(exp.filePath);
                                    openExportsId = null;
                                  }}
                                  class="p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-brand-600 dark:hover:text-brand-400"
                                  title={studio.isEnglish ? 'Reveal in folder' : 'فتح المجلد'}
                                  aria-label="Reveal export file"
                                >
                                  <FolderOpen class="w-4 h-4" strokeWidth={1.5} />
                                </button>
                              {/if}
                              <button
                                type="button"
                                onclick={() => void studio.copyPathToClipboard(exp.filePath)}
                                class="p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink"
                                title={studio.isEnglish ? 'Copy path' : 'نسخ المسار'}
                                aria-label="Copy export path"
                              >
                                <Copy class="w-4 h-4" strokeWidth={1.5} />
                              </button>
                              <button
                                type="button"
                                onclick={() => void studio.removeProjectExportRecord(exp.id, prj.id)}
                                class="p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark"
                                title={studio.isEnglish ? 'Remove from history' : 'إزالة من السجل'}
                                aria-label="Remove export record"
                              >
                                <X class="w-4 h-4" strokeWidth={1.5} />
                              </button>
                            </div>
                          </div>
                        {/each}
                      </div>
                    </div>
                  {/if}
                </div>

                {#if confirmingDeleteId === prj.id}
                  <button
                    type="button"
                    onclick={(e) => {
                      e.stopPropagation();
                      confirmingDeleteId = null;
                      void studio.deleteProjectById(prj.id);
                    }}
                    class="h-8 px-2.5 rounded-lg bg-err dark:bg-err-dark text-white text-xs font-medium"
                  >
                    {studio.isEnglish ? 'Delete' : 'حذف'}
                  </button>
                  <button
                    type="button"
                    onclick={(e) => {
                      e.stopPropagation();
                      confirmingDeleteId = null;
                    }}
                    class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink"
                    aria-label="Cancel delete"
                  >
                    <X class="w-4 h-4" strokeWidth={1.5} />
                  </button>
                {:else}
                  {#if prj.mediaPath}
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        if (prj.mediaPath) void revealInFileManager(prj.mediaPath);
                      }}
                      class="opacity-0 group-hover:opacity-100 focus:opacity-100 h-8 w-8 rounded-md flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-brand-600 dark:hover:text-brand-400 hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-opacity duration-150"
                      title={studio.isEnglish ? 'Reveal media' : 'فتح مجلد الوسائط'}
                      aria-label="Reveal media"
                    >
                      <ExternalLink class="w-4 h-4" strokeWidth={1.5} />
                    </button>
                  {/if}
                  <button
                    type="button"
                    onclick={(e) => beginRename(prj, e)}
                    class="opacity-0 group-hover:opacity-100 focus:opacity-100 h-8 w-8 rounded-md flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-opacity duration-150"
                    title={studio.isEnglish ? 'Rename' : 'إعادة التسمية'}
                    aria-label="Rename project"
                  >
                    <Pencil class="w-4 h-4" strokeWidth={1.5} />
                  </button>
                  <button
                    type="button"
                    onclick={(e) => {
                      e.stopPropagation();
                      openExportsId = null;
                      confirmingDeleteId = prj.id;
                    }}
                    class="opacity-0 group-hover:opacity-100 focus:opacity-100 h-8 w-8 rounded-md flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark hover:bg-err/10 transition-opacity duration-150"
                    title={studio.isEnglish ? 'Delete' : 'حذف'}
                    aria-label="Delete project"
                  >
                    <Trash2 class="w-4 h-4" strokeWidth={1.5} />
                  </button>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {:else}
        <!-- GRID VIEW -->
        <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
          {#each filteredProjects as prj (prj.id)}
            {@const prjIsTts = isTts(prj)}
            {@const isCurrent = prjIsTts ? studio.activeTtsProject?.id === prj.id : studio.activeProject?.id === prj.id}
            <div
              role="button"
              tabindex="0"
              onclick={() => {
                if (renamingId !== prj.id) {
                  void studio.openProject(prj.id);
                }
              }}
              onkeydown={(e) => {
                if (renamingId !== prj.id && (e.key === 'Enter' || e.key === ' ')) {
                  e.preventDefault();
                  void studio.openProject(prj.id);
                }
              }}
              class="group rounded-xl border p-4 text-start transition-colors duration-150 cursor-pointer flex flex-col justify-between gap-3 {isCurrent
                ? 'border-brand-500/60 bg-brand-500/10'
                : 'border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-panel hover:border-brand-500/45'}"
            >
              <div class="flex items-start justify-between gap-2">
                <div class="flex items-center gap-3 min-w-0 flex-1">
                  <div class="w-8 h-8 rounded-lg shrink-0 flex items-center justify-center border {prjIsTts
                    ? 'bg-support/12 dark:bg-support-dark/12 border-support/25 dark:border-support-dark/25 text-support dark:text-support-dark'
                    : prj.hasVideo
                      ? 'bg-brand-500/12 border-brand-500/25 text-brand-600 dark:text-brand-400'
                      : prj.mediaPath
                        ? 'bg-support/10 dark:bg-support-dark/10 border-support/20 dark:border-support-dark/20 text-support dark:text-support-dark'
                        : 'bg-studio-light-panel dark:bg-studio-elevated border-studio-light-border dark:border-studio-border text-ink-light-muted dark:text-ink-muted'}">
                    {#if prjIsTts}
                      <Volume2 class="w-4 h-4" strokeWidth={1.5} />
                    {:else if prj.hasVideo}
                      <Film class="w-4 h-4" strokeWidth={1.5} />
                    {:else if prj.mediaPath}
                      <FileAudio class="w-4 h-4" strokeWidth={1.5} />
                    {:else}
                      <FileText class="w-4 h-4" strokeWidth={1.5} />
                    {/if}
                  </div>
                  <div class="min-w-0 flex-1">
                    {#if renamingId === prj.id}
                      <!-- svelte-ignore a11y_no_static_element_interactions -->
                      <div
                        onclick={(e) => e.stopPropagation()}
                        onkeydown={(e) => e.stopPropagation()}
                        class="flex items-center gap-1"
                      >
                        <input
                          type="text"
                          bind:value={renameDraft}
                          dir="auto"
                          onkeydown={(e) => {
                            if (e.key === 'Enter') void commitRename(prj.id);
                            else if (e.key === 'Escape') cancelRename();
                          }}
                          class="flex-1 min-w-0 h-8 px-2 rounded-md bg-studio-light-bg dark:bg-studio-bg border border-brand-500 text-[13px] font-medium text-ink-light dark:text-ink focus:outline-none select-text"
                        />
                        <button
                          type="button"
                          onclick={() => void commitRename(prj.id)}
                          class="btn-primary h-8 w-8 rounded-md flex items-center justify-center"
                          aria-label="Save name"
                        >
                          <Check class="w-4 h-4" strokeWidth={1.5} />
                        </button>
                        <button
                          type="button"
                          onclick={cancelRename}
                          class="btn-secondary h-8 w-8 rounded-md flex items-center justify-center"
                          aria-label="Cancel rename"
                        >
                          <X class="w-4 h-4" strokeWidth={1.5} />
                        </button>
                      </div>
                    {:else}
                      <div class="flex items-center gap-2 min-w-0">
                        <span class="font-medium text-sm text-ink-light dark:text-ink truncate">
                          <bdi>{prj.title}</bdi>
                        </span>
                        {#if prjIsTts}
                          <bdi dir="ltr" class="studio-badge-support shrink-0">TTS</bdi>
                        {/if}
                        {#if isCurrent}
                          <span class="text-xs font-medium text-brand-700 dark:text-brand-400 shrink-0">
                            {studio.isEnglish ? 'Open' : 'مفتوح'}
                          </span>
                        {/if}
                      </div>
                      <div class="text-xs text-ink-light-muted dark:text-ink-muted truncate" title={prjIsTts ? (prj.ttsPayload?.text || prj.modelId) : (prj.mediaPath || prj.mediaFilename)}>
                        <bdi>{prjIsTts ? ttsVoiceName(prj.ttsPayload?.voiceId || prj.modelId) : (prj.mediaFilename || 'subtitles.srt')}</bdi>
                      </div>
                    {/if}
                  </div>
                </div>

                <div class="flex items-center gap-1 shrink-0">
                  {#if confirmingDeleteId === prj.id}
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        confirmingDeleteId = null;
                        void studio.deleteProjectById(prj.id);
                      }}
                      class="h-7 px-2 rounded-md bg-err dark:bg-err-dark text-white text-xs font-medium"
                    >
                      {studio.isEnglish ? 'Delete' : 'حذف'}
                    </button>
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        confirmingDeleteId = null;
                      }}
                      class="p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink"
                      aria-label="Cancel delete"
                    >
                      <X class="w-4 h-4" strokeWidth={1.5} />
                    </button>
                  {:else}
                    <button
                      type="button"
                      onclick={(e) => beginRename(prj, e)}
                      class="opacity-0 group-hover:opacity-100 focus:opacity-100 p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink transition-opacity duration-150"
                      title={studio.isEnglish ? 'Rename' : 'إعادة التسمية'}
                      aria-label="Rename project"
                    >
                      <Pencil class="w-4 h-4" strokeWidth={1.5} />
                    </button>
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        openExportsId = null;
                        confirmingDeleteId = prj.id;
                      }}
                      class="opacity-0 group-hover:opacity-100 focus:opacity-100 p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark transition-opacity duration-150"
                      title={studio.isEnglish ? 'Delete' : 'حذف'}
                      aria-label="Delete project"
                    >
                      <Trash2 class="w-4 h-4" strokeWidth={1.5} />
                    </button>
                  {/if}
                </div>
              </div>

              <!-- Footer: Telemetry + Exports -->
              <div class="flex items-center justify-between gap-2 text-xs text-ink-light-muted dark:text-ink-muted pt-3 border-t border-studio-light-border dark:border-studio-border">
                <div class="flex items-center gap-2 min-w-0 font-mono tabular-nums" dir="ltr">
                  {#if prjIsTts}
                    <span class="text-support dark:text-support-dark">{prj.ttsPayload?.text?.trim().length ?? 0} ch</span>
                  {:else}
                    <span class="text-brand-700 dark:text-brand-400" title={dialectName(prj.dialectId)}>{dialectCode(prj.dialectId)}</span>
                    <span class="text-ink-light dark:text-ink">{prj.cueCount}</span>
                  {/if}
                  {#if prj.mediaDuration > 0}
                    <span>· {formatPlayerTime(prj.mediaDuration)}</span>
                  {/if}
                </div>

                <div
                  class="relative shrink-0"
                  use:clickOutside={() => {
                    if (openExportsId === prj.id) openExportsId = null;
                  }}
                >
                  <button
                    type="button"
                    disabled={prj.exports.length === 0}
                    onclick={(e) => toggleExportsPopover(prj.id, e)}
                    class="h-7 px-2 rounded-md text-xs font-medium border flex items-center gap-1.5 transition-colors duration-150 {prj.exports.length > 0
                      ? openExportsId === prj.id
                        ? 'studio-active-surface border-brand-500/60 text-brand-700 dark:text-brand-400'
                        : 'border-brand-600/30 dark:border-brand-500/30 bg-brand-500/8 text-brand-700 dark:text-brand-400 hover:bg-brand-500/15 cursor-pointer'
                      : 'border-transparent opacity-40 cursor-default'}"
                  >
                    <FileCheck2 class="w-4 h-4" strokeWidth={1.5} />
                    {#if prj.exports.length > 0}
                      <bdi dir="ltr" class="font-mono tabular-nums">{prj.exports.length}</bdi>
                    {:else}
                      <span>0</span>
                    {/if}
                  </button>

                  {#if openExportsId === prj.id && prj.exports.length > 0}
                    <!-- svelte-ignore a11y_no_static_element_interactions -->
                    <div
                      onclick={(e) => e.stopPropagation()}
                      onkeydown={(e) => e.stopPropagation()}
                      class="studio-popover absolute end-0 mt-2 w-72 max-w-[85vw] rounded-xl p-3 z-50 space-y-2"
                    >
                      <div class="flex items-center justify-between text-xs font-medium text-ink-light-muted dark:text-ink-muted">
                        <span>{studio.isEnglish ? 'Saved export locations' : 'مسارات الملفات المصدّرة'}</span>
                        <bdi dir="ltr" class="font-mono tabular-nums">{prj.exports.length}</bdi>
                      </div>
                      <div class="max-h-52 overflow-y-auto space-y-1">
                        {#each prj.exports as exp (exp.id)}
                          <div class="flex items-center justify-between gap-2 rounded-lg px-2 py-2 bg-studio-light-panel dark:bg-studio-bg border border-studio-light-border dark:border-studio-border text-xs">
                            <div class="flex items-center gap-2 min-w-0 flex-1">
                              <bdi dir="ltr" class="studio-badge-brand shrink-0 uppercase">{exp.format}</bdi>
                              <div class="min-w-0 flex-1" dir="ltr" title={exp.filePath}>
                                <div class="font-mono font-medium text-ink-light dark:text-ink truncate">
                                  {basenameOf(exp.filePath)}
                                </div>
                                {#if dirnameOf(exp.filePath)}
                                  <div class="font-mono text-xs text-ink-light-muted dark:text-ink-muted truncate">
                                    {dirnameOf(exp.filePath)}
                                  </div>
                                {/if}
                              </div>
                              {#if !exp.existsOnDisk}
                                <span class="text-xs text-warn dark:text-warn-dark shrink-0">
                                  {studio.isEnglish ? 'Missing' : 'مفقود'}
                                </span>
                              {/if}
                            </div>

                            <div class="flex items-center gap-1 shrink-0">
                              {#if exp.existsOnDisk}
                                <button
                                  type="button"
                                  onclick={() => {
                                    void revealInFileManager(exp.filePath);
                                    openExportsId = null;
                                  }}
                                  class="p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-brand-600 dark:hover:text-brand-400"
                                  title={studio.isEnglish ? 'Reveal in folder' : 'فتح المجلد'}
                                  aria-label="Reveal export file"
                                >
                                  <FolderOpen class="w-4 h-4" strokeWidth={1.5} />
                                </button>
                              {/if}
                              <button
                                type="button"
                                onclick={() => void studio.copyPathToClipboard(exp.filePath)}
                                class="p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink"
                                title={studio.isEnglish ? 'Copy path' : 'نسخ المسار'}
                                aria-label="Copy export path"
                              >
                                <Copy class="w-4 h-4" strokeWidth={1.5} />
                              </button>
                              <button
                                type="button"
                                onclick={() => void studio.removeProjectExportRecord(exp.id, prj.id)}
                                class="p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-err dark:hover:text-err-dark"
                                title={studio.isEnglish ? 'Remove from history' : 'إزالة من السجل'}
                                aria-label="Remove export record"
                              >
                                <X class="w-4 h-4" strokeWidth={1.5} />
                              </button>
                            </div>
                          </div>
                        {/each}
                      </div>
                    </div>
                  {/if}
                </div>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    {/if}
  </div>
</div>
