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
    X,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { formatPlayerTime } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';
  import { revealInFileManager } from '../../lib/tauri';
  import type { ProjectMeta } from '../../lib/types';

  type MediaFilter = 'all' | 'video' | 'audio' | 'srt' | 'exported';
  type SortMode = 'updated' | 'title' | 'cues' | 'duration';

  const SORT_OPTIONS: Array<{ id: SortMode; en: string; ar: string }> = [
    { id: 'updated', en: 'Recently Updated', ar: 'الأحدث تعديلاً' },
    { id: 'title', en: 'Name (A–Z)', ar: 'الاسم (أ–ي)' },
    { id: 'cues', en: 'Cue Count', ar: 'عدد الأسطر' },
    { id: 'duration', en: 'Duration', ar: 'المدة الزمنية' },
  ];

  let searchQuery = $state('');
  let mediaFilter = $state<MediaFilter>('all');
  let sortMode = $state<SortMode>('updated');
  let sortMenuOpen = $state(false);
  let viewMode = $state<'list' | 'grid'>('list');

  // Inline rename state
  let renamingId = $state<string | null>(null);
  let renameDraft = $state('');

  // Inline delete confirm state
  let confirmingDeleteId = $state<string | null>(null);

  // Active exports popover project ID
  let openExportsId = $state<string | null>(null);

  const currentSortLabel = $derived.by(() => {
    const opt = SORT_OPTIONS.find((o) => o.id === sortMode) ?? SORT_OPTIONS[0];
    return studio.isEnglish ? opt.en : opt.ar;
  });

  function dialectFlag(id: string): string {
    return studio.dialects.find((d) => d.id === id)?.flag || '🌐';
  }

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

  function formatDateShort(ms: number): string {
    const d = new Date(ms);
    return d.toLocaleDateString(studio.isEnglish ? 'en-US' : 'ar-EG', {
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    });
  }

  function formatBadgeClass(fmt: string): string {
    const f = fmt.toLowerCase();
    if (f === 'srt') return 'bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 border-emerald-500/25';
    if (f === 'vtt') return 'bg-brand-500/15 text-brand-600 dark:text-brand-400 border-brand-500/25';
    return 'bg-slate-200/80 dark:bg-studio-elevated text-slate-600 dark:text-slate-300 border-slate-300/60 dark:border-studio-border';
  }

  const filterCounts = $derived.by(() => {
    const list = studio.projects;
    let video = 0;
    let audio = 0;
    let srt = 0;
    let exported = 0;
    for (const p of list) {
      if (p.hasVideo) video += 1;
      else if (p.mediaPath) audio += 1;
      else srt += 1;
      if (p.exports.length > 0) exported += 1;
    }
    return { all: list.length, video, audio, srt, exported };
  });

  const filteredProjects = $derived.by<ProjectMeta[]>(() => {
    const q = searchQuery.trim().toLowerCase();
    const list = studio.projects.filter((p) => {
      if (mediaFilter === 'video' && !p.hasVideo) return false;
      if (mediaFilter === 'audio' && (p.hasVideo || !p.mediaPath)) return false;
      if (mediaFilter === 'srt' && Boolean(p.mediaPath)) return false;
      if (mediaFilter === 'exported' && p.exports.length === 0) return false;

      if (!q) return true;
      if (p.title.toLowerCase().includes(q)) return true;
      if (p.mediaFilename.toLowerCase().includes(q)) return true;
      if (p.dialectId.toLowerCase().includes(q)) return true;
      if (p.modelId.toLowerCase().includes(q)) return true;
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

<div class="flex-1 overflow-y-auto p-4 sm:p-6 bg-studio-light-bg dark:bg-studio-bg">
  <div class="max-w-6xl mx-auto space-y-4">
    <!-- Non-blocking First-Run Model Warning -->
    {#if studio.modelsCatalog && !studio.hasAnyWhisperModel}
      <div class="rounded-xl border border-amber-500/35 bg-amber-500/8 dark:bg-amber-500/10 px-3.5 py-2.5 flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3">
        <div class="flex items-center gap-2.5">
          <AlertTriangle class="w-4 h-4 text-amber-500 shrink-0" />
          <span class="text-xs text-slate-700 dark:text-amber-200 font-semibold">
            {studio.isEnglish
              ? 'No local Whisper GGML model downloaded yet — download one for offline transcription, or import .SRT files right away.'
              : 'لم يتم تنزيل نموذج Whisper محلي بعد — حمّل نموذجاً للتفريغ المحلي، أو استورد ملفات .SRT فوراً.'}
          </span>
        </div>
        <button
          type="button"
          onclick={() => (studio.showModelManager = true)}
          class="px-3 py-1 rounded-lg bg-amber-500 hover:bg-amber-400 text-slate-950 font-bold text-xs flex items-center gap-1.5 shrink-0 transition"
        >
          <Download class="w-3.5 h-3.5" />
          <span>{studio.isEnglish ? 'Download Model' : 'تحميل نموذج'}</span>
        </button>
      </div>
    {/if}

    <!-- Page Header + Create / Open Actions -->
    <div class="flex flex-col lg:flex-row lg:items-center justify-between gap-3">
      <div class="flex items-center gap-2.5 flex-wrap min-w-0">
        <h1 class="text-lg sm:text-xl font-bold tracking-tight text-slate-900 dark:text-white">
          {studio.isEnglish ? 'Recent Projects' : 'المشاريع الأخيرة'}
        </h1>
        {#if studio.projects.length > 0}
          <span dir="ltr" class="text-[11px] font-mono font-bold px-2 py-0.5 rounded-md bg-slate-200/80 dark:bg-studio-elevated text-slate-600 dark:text-slate-300">
            {studio.projects.length}
          </span>
        {/if}
        {#if studio.activeProject}
          <button
            type="button"
            onclick={() => studio.returnToWorkspace()}
            class="px-2.5 py-1 rounded-lg bg-emerald-500/12 hover:bg-emerald-500/20 border border-emerald-500/30 text-emerald-700 dark:text-emerald-400 text-xs font-bold flex items-center gap-1.5 transition"
          >
            <span class="truncate max-w-[180px]">
              {studio.isEnglish ? `Resume: ${studio.activeProject.title}` : `متابعة: ${studio.activeProject.title}`}
            </span>
            <ArrowRight class="w-3.5 h-3.5 shrink-0" />
          </button>
        {/if}
      </div>

      <!-- Primary New Project Actions -->
      <div class="flex flex-wrap items-center gap-1.5 shrink-0">
        <button
          type="button"
          onclick={() => void studio.pickAndOpenMedia()}
          class="px-3 py-1.5 rounded-lg bg-brand-600 hover:bg-brand-500 text-white font-bold text-xs shadow-xs flex items-center gap-1.5 transition"
        >
          <FolderOpen class="w-3.5 h-3.5" />
          <span>{studio.isEnglish ? 'New from Video / Audio' : 'مشروع جديد (فيديو / صوت)'}</span>
        </button>

        <button
          type="button"
          onclick={() => void studio.pickAndImportSrt()}
          class="px-2.5 py-1.5 rounded-lg bg-white dark:bg-studio-panel hover:bg-slate-100 dark:hover:bg-studio-elevated text-slate-700 dark:text-slate-200 border border-slate-200 dark:border-studio-border-strong font-bold text-xs flex items-center gap-1.5 transition"
        >
          <Upload class="w-3.5 h-3.5 text-emerald-500" />
          <span>{studio.isEnglish ? 'Import .SRT' : 'استيراد .SRT'}</span>
        </button>

        <button
          type="button"
          onclick={() => void studio.pickAndEnqueueBatch()}
          class="px-2.5 py-1.5 rounded-lg bg-white dark:bg-studio-panel hover:bg-slate-100 dark:hover:bg-studio-elevated text-slate-700 dark:text-slate-200 border border-slate-200 dark:border-studio-border-strong font-bold text-xs flex items-center gap-1.5 transition"
        >
          <Layers class="w-3.5 h-3.5 text-brand-500" />
          <span>{studio.isEnglish ? 'Batch' : 'دفعة'}</span>
        </button>

        <button
          type="button"
          onclick={() => void studio.createBlankProject()}
          class="px-2.5 py-1.5 rounded-lg bg-transparent hover:bg-slate-200/60 dark:hover:bg-studio-elevated text-slate-600 dark:text-slate-300 border border-slate-200 dark:border-studio-border font-bold text-xs flex items-center gap-1.5 transition"
        >
          <FilePlus2 class="w-3.5 h-3.5" />
          <span>{studio.isEnglish ? 'Blank' : 'فارغ'}</span>
        </button>
      </div>
    </div>

    <!-- Recent Projects Content -->
    {#if studio.projects.length === 0}
      <!-- Clean Empty State + Drop Zone -->
      <div
        class="rounded-2xl border-2 border-dashed p-10 text-center space-y-4 transition {studio.dragOver
          ? 'border-brand-500 bg-brand-500/8'
          : 'border-slate-300 dark:border-studio-border-strong bg-white dark:bg-studio-panel/80'}"
      >
        <div class="w-11 h-11 rounded-2xl bg-brand-500/12 text-brand-500 mx-auto flex items-center justify-center">
          <Clock class="w-5 h-5" />
        </div>
        <div class="space-y-1 max-w-md mx-auto">
          <h2 class="text-sm font-bold text-slate-900 dark:text-white">
            {studio.isEnglish ? 'No projects yet' : 'لا توجد مشاريع بعد'}
          </h2>
          <p class="text-xs text-slate-500 dark:text-slate-400 leading-relaxed">
            {studio.isEnglish
              ? 'Drop a video, audio, or .SRT file anywhere to create your first project. Projects and saved export locations are tracked automatically.'
              : 'اسحب ملف فيديو أو صوت أو .SRT في أي مكان لإنشاء أول مشروع. يتم حفظ المشاريع ومسارات الملفات المصدّرة تلقائياً.'}
          </p>
        </div>
        <div class="flex flex-wrap items-center justify-center gap-2">
          <button
            type="button"
            onclick={() => void studio.pickAndOpenMedia()}
            class="px-4 py-2 rounded-xl bg-brand-600 hover:bg-brand-500 text-white font-bold text-xs flex items-center gap-2 transition"
          >
            <FolderOpen class="w-4 h-4" />
            <span>{studio.isEnglish ? 'Open Video or Audio' : 'اختيار فيديو أو صوت'}</span>
          </button>
          <button
            type="button"
            onclick={() => (studio.showModelManager = true)}
            class="px-3.5 py-2 rounded-xl bg-slate-100 dark:bg-studio-elevated hover:bg-slate-200 dark:hover:bg-dark-700 text-slate-700 dark:text-slate-200 border border-slate-200 dark:border-studio-border font-bold text-xs flex items-center gap-1.5 transition"
          >
            <Download class="w-3.5 h-3.5" />
            <span>{studio.isEnglish ? 'Manage Whisper Models' : 'إدارة نماذج Whisper'}</span>
          </button>
        </div>
      </div>
    {:else}
      <!-- Search, Filter Pills, Custom Sort Dropdown & View Toggle Bar -->
      <div class="rounded-xl border border-slate-200 dark:border-studio-border bg-white dark:bg-studio-panel p-2 flex flex-wrap items-center justify-between gap-2">
        <div class="flex flex-wrap items-center gap-2 flex-1 min-w-[220px]">
          <div class="relative w-full sm:w-60">
            <Search class="w-3.5 h-3.5 text-slate-400 absolute start-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              bind:value={searchQuery}
              placeholder={studio.isEnglish ? 'Search projects or exports...' : 'ابحث في المشاريع أو التصدير...'}
              class="w-full bg-slate-100 dark:bg-studio-bg border border-slate-200 dark:border-studio-border rounded-lg py-1 ps-8 pe-7 text-xs text-slate-800 dark:text-slate-100 focus:outline-none focus:border-brand-500 select-text"
            />
            {#if searchQuery}
              <button
                type="button"
                onclick={() => (searchQuery = '')}
                class="absolute end-1.5 top-1/2 -translate-y-1/2 p-0.5 text-slate-400 hover:text-slate-800 dark:hover:text-white"
                aria-label="Clear search"
              >
                <X class="w-3.5 h-3.5" />
              </button>
            {/if}
          </div>

          <div class="flex items-center gap-1 flex-wrap text-[11px]">
            {#each [
              { id: 'all', en: 'All', ar: 'الكل', count: filterCounts.all },
              { id: 'exported', en: 'Exported', ar: 'مُصدَّر', count: filterCounts.exported },
              { id: 'video', en: 'Video', ar: 'فيديو', count: filterCounts.video },
              { id: 'audio', en: 'Audio', ar: 'صوت', count: filterCounts.audio },
              { id: 'srt', en: 'SRT', ar: 'SRT', count: filterCounts.srt },
            ] as tab (tab.id)}
              <button
                type="button"
                onclick={() => (mediaFilter = tab.id as MediaFilter)}
                class="px-2 py-1 rounded-lg font-bold transition flex items-center gap-1 {mediaFilter === tab.id
                  ? 'bg-brand-600 text-white'
                  : 'bg-slate-100 dark:bg-studio-bg text-slate-600 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-studio-elevated'}"
              >
                <span>{studio.isEnglish ? tab.en : tab.ar}</span>
                <span dir="ltr" class="font-mono text-[10px] opacity-80">{tab.count}</span>
              </button>
            {/each}
          </div>
        </div>

        <div class="flex items-center gap-1.5 shrink-0">
          <!-- Custom Dark/Light Sort Popover (consistent with Studio dropdowns) -->
          <div class="relative" use:clickOutside={() => (sortMenuOpen = false)}>
            <button
              type="button"
              onclick={() => (sortMenuOpen = !sortMenuOpen)}
              class="bg-slate-100 dark:bg-studio-bg border border-slate-200 dark:border-studio-border hover:border-brand-500/60 rounded-lg px-2.5 py-1 text-xs font-bold text-slate-700 dark:text-slate-200 flex items-center gap-1.5 transition cursor-pointer"
              aria-label="Sort projects"
            >
              <ArrowUpDown class="w-3.5 h-3.5 text-brand-500 shrink-0" />
              <span>{currentSortLabel}</span>
              <ChevronDown
                class="w-3.5 h-3.5 text-slate-400 transition-transform {sortMenuOpen ? 'rotate-180' : ''}"
              />
            </button>

            {#if sortMenuOpen}
              <div class="absolute end-0 mt-1.5 w-48 rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl py-1 z-50">
                {#each SORT_OPTIONS as opt (opt.id)}
                  <button
                    type="button"
                    onclick={() => {
                      sortMode = opt.id;
                      sortMenuOpen = false;
                    }}
                    class="w-full px-3 py-1.5 text-start text-xs flex items-center justify-between gap-2 transition {sortMode === opt.id
                      ? 'bg-brand-500/15 text-brand-600 dark:text-brand-400 font-bold'
                      : 'text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
                  >
                    <span>{studio.isEnglish ? opt.en : opt.ar}</span>
                    {#if sortMode === opt.id}
                      <Check class="w-3.5 h-3.5 text-brand-500 shrink-0" />
                    {/if}
                  </button>
                {/each}
              </div>
            {/if}
          </div>

          <!-- List / Grid Toggle -->
          <div class="inline-flex rounded-lg border border-slate-200 dark:border-studio-border bg-slate-100 dark:bg-studio-bg p-0.5">
            <button
              type="button"
              onclick={() => (viewMode = 'list')}
              class="p-1 rounded-md transition {viewMode === 'list'
                ? 'bg-white dark:bg-studio-elevated text-brand-500 shadow-xs'
                : 'text-slate-400 hover:text-slate-700 dark:hover:text-slate-200'}"
              title={studio.isEnglish ? 'Compact list' : 'قائمة مضغوطة'}
              aria-label="List view"
            >
              <List class="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              onclick={() => (viewMode = 'grid')}
              class="p-1 rounded-md transition {viewMode === 'grid'
                ? 'bg-white dark:bg-studio-elevated text-brand-500 shadow-xs'
                : 'text-slate-400 hover:text-slate-700 dark:hover:text-slate-200'}"
              title={studio.isEnglish ? 'Grid view' : 'عرض شبكي'}
              aria-label="Grid view"
            >
              <LayoutGrid class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      </div>

      <!-- Projects Compact List / Compact Grid -->
      {#if filteredProjects.length === 0}
        <div class="rounded-xl border border-slate-200 dark:border-studio-border bg-white/70 dark:bg-studio-panel/50 py-10 text-center space-y-2 text-xs text-slate-400">
          <div>
            {studio.isEnglish ? 'No projects match your current filter.' : 'لا توجد مشاريع مطابقة للتصفية الحالية.'}
          </div>
          <button
            type="button"
            onclick={() => {
              searchQuery = '';
              mediaFilter = 'all';
            }}
            class="text-brand-500 font-bold hover:underline"
          >
            {studio.isEnglish ? 'Reset filters' : 'إعادة ضبط التصفية'}
          </button>
        </div>
      {:else if viewMode === 'list'}
        <!-- COMPACT LIST VIEW -->
        <div class="rounded-xl border border-slate-200 dark:border-studio-border bg-white dark:bg-studio-panel divide-y divide-slate-100 dark:divide-studio-border/70">
          {#each filteredProjects as prj (prj.id)}
            {@const isCurrent = studio.activeProject?.id === prj.id}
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
              class="group px-3 py-2 flex items-center justify-between gap-3 text-start transition cursor-pointer first:rounded-t-xl last:rounded-b-xl {isCurrent
                ? 'bg-brand-50/50 dark:bg-brand-500/[0.07]'
                : 'hover:bg-slate-50 dark:hover:bg-studio-elevated/45'}"
            >
              <!-- Left: Icon + Title + Filename -->
              <div class="flex items-center gap-2.5 min-w-0 flex-1">
                <div
                  class="w-7 h-7 rounded-lg shrink-0 flex items-center justify-center {prj.hasVideo
                    ? 'bg-brand-500/12 text-brand-500'
                    : prj.mediaPath
                      ? 'bg-emerald-500/12 text-emerald-500'
                      : 'bg-slate-100 dark:bg-studio-elevated text-slate-400'}"
                >
                  {#if prj.hasVideo}
                    <Film class="w-3.5 h-3.5" />
                  {:else if prj.mediaPath}
                    <FileAudio class="w-3.5 h-3.5" />
                  {:else}
                    <FileText class="w-3.5 h-3.5" />
                  {/if}
                </div>

                <div class="min-w-0 flex-1">
                  {#if renamingId === prj.id}
                    <!-- svelte-ignore a11y_no_static_element_interactions -->
                    <div
                      onclick={(e) => e.stopPropagation()}
                      onkeydown={(e) => e.stopPropagation()}
                      class="flex items-center gap-1 max-w-sm"
                    >
                      <input
                        type="text"
                        bind:value={renameDraft}
                        dir="auto"
                        onkeydown={(e) => {
                          if (e.key === 'Enter') void commitRename(prj.id);
                          else if (e.key === 'Escape') cancelRename();
                        }}
                        class="flex-1 min-w-0 px-2 py-0.5 rounded-md bg-white dark:bg-studio-bg border border-brand-500 text-xs font-bold text-slate-900 dark:text-white focus:outline-none select-text"
                      />
                      <button
                        type="button"
                        onclick={() => void commitRename(prj.id)}
                        class="p-1 rounded-md bg-brand-600 text-white hover:bg-brand-500"
                        aria-label="Save name"
                      >
                        <Check class="w-3 h-3" />
                      </button>
                      <button
                        type="button"
                        onclick={cancelRename}
                        class="p-1 rounded-md bg-slate-200 dark:bg-studio-elevated text-slate-600 dark:text-slate-300"
                        aria-label="Cancel rename"
                      >
                        <X class="w-3 h-3" />
                      </button>
                    </div>
                  {:else}
                    <div class="flex items-center gap-2 min-w-0">
                      <span class="font-bold text-xs text-slate-900 dark:text-white truncate" dir="auto">
                        {prj.title}
                      </span>
                      {#if isCurrent}
                        <span class="px-1.5 py-0.5 rounded text-[10px] font-bold bg-brand-600 text-white shrink-0">
                          {studio.isEnglish ? 'Open' : 'مفتوح'}
                        </span>
                      {/if}
                      <span
                        class="hidden md:inline text-[11px] text-slate-400 truncate max-w-[220px]"
                        dir="auto"
                        title={prj.mediaPath || prj.mediaFilename}
                      >
                        {prj.mediaFilename || 'subtitles.srt'}
                      </span>
                    </div>
                  {/if}
                </div>
              </div>

              <!-- Middle: Compact Metadata -->
              <div class="hidden sm:flex items-center gap-2.5 text-[11px] text-slate-500 dark:text-slate-400 shrink-0">
                <span title={dialectName(prj.dialectId)}>{dialectFlag(prj.dialectId)}</span>
                <span dir="ltr" class="font-mono font-semibold text-slate-700 dark:text-slate-300 w-16 text-end">
                  {prj.cueCount} {studio.isEnglish ? 'cues' : 'سطر'}
                </span>
                <span dir="ltr" class="font-mono w-12 text-end text-slate-400">
                  {prj.mediaDuration > 0 ? formatPlayerTime(prj.mediaDuration) : '—'}
                </span>
                <span class="hidden lg:inline w-28 text-end truncate text-slate-400">
                  {formatDateShort(prj.updatedAt)}
                </span>
              </div>

              <!-- Right: Exports Button + Compact Row Actions -->
              <div class="flex items-center gap-1 shrink-0">
                <!-- Exports Popover Button -->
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
                    class="px-2 py-1 rounded-lg text-[11px] font-bold border flex items-center gap-1 transition {prj.exports.length > 0
                      ? openExportsId === prj.id
                        ? 'bg-emerald-600 border-emerald-600 text-white'
                        : 'bg-emerald-500/10 hover:bg-emerald-500/20 border-emerald-500/30 text-emerald-600 dark:text-emerald-400 cursor-pointer'
                      : 'border-slate-200/70 dark:border-studio-border/60 text-slate-400 opacity-50 cursor-default'}"
                    title={prj.exports.length > 0
                      ? studio.isEnglish
                        ? `View ${prj.exports.length} saved export file(s)`
                        : `عرض ${prj.exports.length} ملف مصدّر`
                      : studio.isEnglish
                        ? 'Not exported yet'
                        : 'لم يُصدَّر بعد'}
                  >
                    <FileCheck2 class="w-3 h-3 shrink-0" />
                    <span>{studio.isEnglish ? 'Exports' : 'التصدير'}</span>
                    {#if prj.exports.length > 0}
                      <span dir="ltr" class="font-mono text-[10px]">({prj.exports.length})</span>
                    {/if}
                  </button>

                  {#if openExportsId === prj.id && prj.exports.length > 0}
                    <!-- svelte-ignore a11y_no_static_element_interactions -->
                    <div
                      onclick={(e) => e.stopPropagation()}
                      onkeydown={(e) => e.stopPropagation()}
                      class="absolute end-0 mt-1.5 w-80 max-w-[85vw] rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl p-2 z-50 space-y-1.5"
                    >
                      <div class="px-1.5 py-0.5 flex items-center justify-between text-[10px] font-bold uppercase tracking-wider text-slate-400">
                        <span>{studio.isEnglish ? 'Saved Export Locations' : 'مسارات الملفات المصدّرة'}</span>
                        <span dir="ltr" class="font-mono">{prj.exports.length}</span>
                      </div>
                      <div class="max-h-56 overflow-y-auto space-y-1">
                        {#each prj.exports as exp (exp.id)}
                          <div class="flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 bg-slate-50 dark:bg-studio-bg border border-slate-200/70 dark:border-studio-border/70 text-[11px]">
                            <div class="flex items-center gap-1.5 min-w-0 flex-1">
                              <span
                                dir="ltr"
                                class="px-1.5 py-0.5 rounded border font-mono text-[9px] font-bold uppercase shrink-0 {formatBadgeClass(exp.format)}"
                              >
                                {exp.format}
                              </span>
                              <div class="min-w-0 flex-1" dir="ltr" title={exp.filePath}>
                                <div class="font-mono text-[11px] font-semibold text-slate-700 dark:text-slate-200 truncate">
                                  {basenameOf(exp.filePath)}
                                </div>
                                {#if dirnameOf(exp.filePath)}
                                  <div class="font-mono text-[10px] text-slate-400 truncate">
                                    {dirnameOf(exp.filePath)}
                                  </div>
                                {/if}
                              </div>
                              {#if !exp.existsOnDisk}
                                <span
                                  class="px-1 py-0.5 rounded bg-amber-500/15 text-amber-500 text-[9px] font-bold shrink-0"
                                  title={studio.isEnglish ? 'File moved or deleted from disk' : 'الملف نُقل أو حُذف'}
                                >
                                  {studio.isEnglish ? 'Missing' : 'مفقود'}
                                </span>
                              {/if}
                            </div>

                            <div class="flex items-center gap-0.5 shrink-0">
                              {#if exp.existsOnDisk}
                                <button
                                  type="button"
                                  onclick={() => {
                                    void revealInFileManager(exp.filePath);
                                    openExportsId = null;
                                  }}
                                  class="p-1 rounded text-slate-400 hover:text-brand-500 hover:bg-brand-500/10 transition"
                                  title={studio.isEnglish ? 'Show in file manager' : 'فتح المجلد'}
                                  aria-label="Reveal export file"
                                >
                                  <FolderOpen class="w-3.5 h-3.5" />
                                </button>
                              {/if}
                              <button
                                type="button"
                                onclick={() => void studio.copyPathToClipboard(exp.filePath)}
                                class="p-1 rounded text-slate-400 hover:text-slate-800 dark:hover:text-white hover:bg-slate-200/70 dark:hover:bg-studio-elevated transition"
                                title={studio.isEnglish ? 'Copy full path' : 'نسخ المسار الكامل'}
                                aria-label="Copy export path"
                              >
                                <Copy class="w-3.5 h-3.5" />
                              </button>
                              <button
                                type="button"
                                onclick={() => void studio.removeProjectExportRecord(exp.id, prj.id)}
                                class="p-1 rounded text-slate-400 hover:text-red-500 hover:bg-red-500/10 transition"
                                title={studio.isEnglish ? 'Remove from history' : 'إزالة من السجل'}
                                aria-label="Remove export record"
                              >
                                <X class="w-3.5 h-3.5" />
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
                    class="px-2 py-1 rounded-lg bg-red-600 hover:bg-red-500 text-white text-[11px] font-bold transition"
                  >
                    {studio.isEnglish ? 'Delete' : 'حذف'}
                  </button>
                  <button
                    type="button"
                    onclick={(e) => {
                      e.stopPropagation();
                      confirmingDeleteId = null;
                    }}
                    class="p-1 rounded-lg text-slate-400 hover:text-slate-800 dark:hover:text-white"
                    aria-label="Cancel delete"
                  >
                    <X class="w-3.5 h-3.5" />
                  </button>
                {:else}
                  {#if prj.mediaPath}
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        if (prj.mediaPath) void revealInFileManager(prj.mediaPath);
                      }}
                      class="opacity-0 group-hover:opacity-100 focus:opacity-100 p-1 rounded-md text-slate-400 hover:text-brand-500 hover:bg-brand-500/10 transition"
                      title={studio.isEnglish ? 'Reveal source media' : 'فتح مجلد الوسائط'}
                      aria-label="Reveal media"
                    >
                      <ExternalLink class="w-3.5 h-3.5" />
                    </button>
                  {/if}
                  <button
                    type="button"
                    onclick={(e) => beginRename(prj, e)}
                    class="opacity-0 group-hover:opacity-100 focus:opacity-100 p-1 rounded-md text-slate-400 hover:text-slate-800 dark:hover:text-white hover:bg-slate-200/70 dark:hover:bg-studio-elevated transition"
                    title={studio.isEnglish ? 'Rename project' : 'إعادة التسمية'}
                    aria-label="Rename project"
                  >
                    <Pencil class="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    onclick={(e) => {
                      e.stopPropagation();
                      openExportsId = null;
                      confirmingDeleteId = prj.id;
                    }}
                    class="opacity-0 group-hover:opacity-100 focus:opacity-100 p-1 rounded-md text-slate-400 hover:text-red-500 hover:bg-red-500/10 transition"
                    title={studio.isEnglish ? 'Delete project' : 'حذف المشروع'}
                    aria-label="Delete project"
                  >
                    <Trash2 class="w-3.5 h-3.5" />
                  </button>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {:else}
        <!-- COMPACT GRID VIEW -->
        <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2.5">
          {#each filteredProjects as prj (prj.id)}
            {@const isCurrent = studio.activeProject?.id === prj.id}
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
              class="group rounded-xl border p-3 text-start transition cursor-pointer flex flex-col justify-between gap-2.5 {isCurrent
                ? 'border-brand-500 ring-1 ring-brand-500/25 bg-brand-50/40 dark:bg-brand-500/[0.06]'
                : 'border-slate-200 dark:border-studio-border bg-white dark:bg-studio-panel hover:border-brand-500/60'}"
            >
              <div class="flex items-start justify-between gap-2">
                <div class="flex items-center gap-2 min-w-0 flex-1">
                  <div
                    class="w-7 h-7 rounded-lg shrink-0 flex items-center justify-center {prj.hasVideo
                      ? 'bg-brand-500/12 text-brand-500'
                      : prj.mediaPath
                        ? 'bg-emerald-500/12 text-emerald-500'
                        : 'bg-slate-100 dark:bg-studio-elevated text-slate-400'}"
                  >
                    {#if prj.hasVideo}
                      <Film class="w-3.5 h-3.5" />
                    {:else if prj.mediaPath}
                      <FileAudio class="w-3.5 h-3.5" />
                    {:else}
                      <FileText class="w-3.5 h-3.5" />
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
                          class="flex-1 min-w-0 px-2 py-0.5 rounded-md bg-white dark:bg-studio-bg border border-brand-500 text-xs font-bold text-slate-900 dark:text-white focus:outline-none select-text"
                        />
                        <button
                          type="button"
                          onclick={() => void commitRename(prj.id)}
                          class="p-1 rounded-md bg-brand-600 text-white"
                          aria-label="Save name"
                        >
                          <Check class="w-3 h-3" />
                        </button>
                        <button
                          type="button"
                          onclick={cancelRename}
                          class="p-1 rounded-md bg-slate-200 dark:bg-studio-elevated text-slate-600 dark:text-slate-300"
                          aria-label="Cancel rename"
                        >
                          <X class="w-3 h-3" />
                        </button>
                      </div>
                    {:else}
                      <div class="flex items-center gap-1.5 min-w-0">
                        <span class="font-bold text-xs text-slate-900 dark:text-white truncate" dir="auto">
                          {prj.title}
                        </span>
                        {#if isCurrent}
                          <span class="px-1.5 py-0.5 rounded text-[9px] font-bold bg-brand-600 text-white shrink-0">
                            {studio.isEnglish ? 'Open' : 'مفتوح'}
                          </span>
                        {/if}
                      </div>
                      <div class="text-[11px] text-slate-400 truncate" dir="auto" title={prj.mediaPath || prj.mediaFilename}>
                        {prj.mediaFilename || 'subtitles.srt'}
                      </div>
                    {/if}
                  </div>
                </div>

                <div class="flex items-center gap-0.5 shrink-0">
                  {#if confirmingDeleteId === prj.id}
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        confirmingDeleteId = null;
                        void studio.deleteProjectById(prj.id);
                      }}
                      class="px-1.5 py-0.5 rounded-md bg-red-600 hover:bg-red-500 text-white text-[10px] font-bold"
                    >
                      {studio.isEnglish ? 'Delete' : 'حذف'}
                    </button>
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        confirmingDeleteId = null;
                      }}
                      class="p-0.5 rounded text-slate-400 hover:text-slate-800 dark:hover:text-white"
                      aria-label="Cancel delete"
                    >
                      <X class="w-3 h-3" />
                    </button>
                  {:else}
                    <button
                      type="button"
                      onclick={(e) => beginRename(prj, e)}
                      class="opacity-0 group-hover:opacity-100 focus:opacity-100 p-1 rounded text-slate-400 hover:text-slate-800 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-studio-elevated transition"
                      title={studio.isEnglish ? 'Rename project' : 'إعادة التسمية'}
                      aria-label="Rename project"
                    >
                      <Pencil class="w-3 h-3" />
                    </button>
                    <button
                      type="button"
                      onclick={(e) => {
                        e.stopPropagation();
                        openExportsId = null;
                        confirmingDeleteId = prj.id;
                      }}
                      class="opacity-0 group-hover:opacity-100 focus:opacity-100 p-1 rounded text-slate-400 hover:text-red-500 hover:bg-red-500/10 transition"
                      title={studio.isEnglish ? 'Delete project' : 'حذف المشروع'}
                      aria-label="Delete project"
                    >
                      <Trash2 class="w-3 h-3" />
                    </button>
                  {/if}
                </div>
              </div>

              <!-- Compact Footer: Metadata + Exports Button -->
              <div class="flex items-center justify-between gap-2 text-[11px] text-slate-500 dark:text-slate-400 pt-2 border-t border-slate-100 dark:border-studio-border/70">
                <div class="flex items-center gap-1.5 min-w-0">
                  <span title={dialectName(prj.dialectId)}>{dialectFlag(prj.dialectId)}</span>
                  <span dir="ltr" class="font-mono font-bold text-slate-700 dark:text-slate-300">
                    {prj.cueCount}
                  </span>
                  {#if prj.mediaDuration > 0}
                    <span>·</span>
                    <span dir="ltr" class="font-mono">{formatPlayerTime(prj.mediaDuration)}</span>
                  {/if}
                  <span>·</span>
                  <span class="truncate">{formatDateShort(prj.updatedAt)}</span>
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
                    class="px-2 py-0.5 rounded-md text-[10px] font-bold border flex items-center gap-1 transition {prj.exports.length > 0
                      ? openExportsId === prj.id
                        ? 'bg-emerald-600 border-emerald-600 text-white'
                        : 'bg-emerald-500/10 hover:bg-emerald-500/20 border-emerald-500/30 text-emerald-600 dark:text-emerald-400 cursor-pointer'
                      : 'border-slate-200/70 dark:border-studio-border/60 text-slate-400 opacity-50 cursor-default'}"
                  >
                    <FileCheck2 class="w-3 h-3" />
                    <span>{studio.isEnglish ? 'Exports' : 'التصدير'}</span>
                    {#if prj.exports.length > 0}
                      <span dir="ltr" class="font-mono">({prj.exports.length})</span>
                    {/if}
                  </button>

                  {#if openExportsId === prj.id && prj.exports.length > 0}
                    <!-- svelte-ignore a11y_no_static_element_interactions -->
                    <div
                      onclick={(e) => e.stopPropagation()}
                      onkeydown={(e) => e.stopPropagation()}
                      class="absolute end-0 mt-1.5 w-76 max-w-[85vw] rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl p-2 z-50 space-y-1.5"
                    >
                      <div class="px-1.5 py-0.5 flex items-center justify-between text-[10px] font-bold uppercase tracking-wider text-slate-400">
                        <span>{studio.isEnglish ? 'Saved Export Locations' : 'مسارات الملفات المصدّرة'}</span>
                        <span dir="ltr" class="font-mono">{prj.exports.length}</span>
                      </div>
                      <div class="max-h-52 overflow-y-auto space-y-1">
                        {#each prj.exports as exp (exp.id)}
                          <div class="flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 bg-slate-50 dark:bg-studio-bg border border-slate-200/70 dark:border-studio-border/70 text-[11px]">
                            <div class="flex items-center gap-1.5 min-w-0 flex-1">
                              <span
                                dir="ltr"
                                class="px-1.5 py-0.5 rounded border font-mono text-[9px] font-bold uppercase shrink-0 {formatBadgeClass(exp.format)}"
                              >
                                {exp.format}
                              </span>
                              <div class="min-w-0 flex-1" dir="ltr" title={exp.filePath}>
                                <div class="font-mono text-[11px] font-semibold text-slate-700 dark:text-slate-200 truncate">
                                  {basenameOf(exp.filePath)}
                                </div>
                                {#if dirnameOf(exp.filePath)}
                                  <div class="font-mono text-[10px] text-slate-400 truncate">
                                    {dirnameOf(exp.filePath)}
                                  </div>
                                {/if}
                              </div>
                              {#if !exp.existsOnDisk}
                                <span class="px-1 py-0.5 rounded bg-amber-500/15 text-amber-500 text-[9px] font-bold shrink-0">
                                  {studio.isEnglish ? 'Missing' : 'مفقود'}
                                </span>
                              {/if}
                            </div>

                            <div class="flex items-center gap-0.5 shrink-0">
                              {#if exp.existsOnDisk}
                                <button
                                  type="button"
                                  onclick={() => {
                                    void revealInFileManager(exp.filePath);
                                    openExportsId = null;
                                  }}
                                  class="p-1 rounded text-slate-400 hover:text-brand-500 hover:bg-brand-500/10 transition"
                                  title={studio.isEnglish ? 'Show in file manager' : 'فتح المجلد'}
                                  aria-label="Reveal export file"
                                >
                                  <FolderOpen class="w-3.5 h-3.5" />
                                </button>
                              {/if}
                              <button
                                type="button"
                                onclick={() => void studio.copyPathToClipboard(exp.filePath)}
                                class="p-1 rounded text-slate-400 hover:text-slate-800 dark:hover:text-white hover:bg-slate-200/70 dark:hover:bg-studio-elevated transition"
                                title={studio.isEnglish ? 'Copy full path' : 'نسخ المسار الكامل'}
                                aria-label="Copy export path"
                              >
                                <Copy class="w-3.5 h-3.5" />
                              </button>
                              <button
                                type="button"
                                onclick={() => void studio.removeProjectExportRecord(exp.id, prj.id)}
                                class="p-1 rounded text-slate-400 hover:text-red-500 hover:bg-red-500/10 transition"
                                title={studio.isEnglish ? 'Remove from history' : 'إزالة من السجل'}
                                aria-label="Remove export record"
                              >
                                <X class="w-3.5 h-3.5" />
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
