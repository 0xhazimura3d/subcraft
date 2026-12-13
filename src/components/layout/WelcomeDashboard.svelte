<script lang="ts">
  import {
    AlertTriangle,
    Clock,
    Download,
    FileAudio,
    FilePlus2,
    FileText,
    Film,
    FolderOpen,
    Layers,
    ShieldCheck,
    Trash2,
    Upload,
  } from 'lucide-svelte';
  import { formatPlayerTime } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';

  function dialectFlag(id: string): string {
    return studio.dialects.find((d) => d.id === id)?.flag || '🌐';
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
</script>

<div class="flex-1 overflow-y-auto p-6 sm:p-8 bg-studio-light-bg dark:bg-studio-bg">
  <div class="max-w-5xl mx-auto space-y-6">
    <!-- Non-blocking First-Run Model Warning -->
    {#if studio.modelsCatalog && !studio.hasAnyWhisperModel}
      <div class="rounded-2xl border border-amber-500/35 bg-amber-500/8 dark:bg-amber-500/10 p-4 flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
        <div class="flex items-start gap-3">
          <div class="w-9 h-9 rounded-xl bg-amber-500/15 text-amber-500 flex items-center justify-center shrink-0 mt-0.5">
            <AlertTriangle class="w-5 h-5" />
          </div>
          <div class="space-y-0.5">
            <h3 class="text-sm font-bold text-slate-900 dark:text-amber-200">
              {studio.isEnglish
                ? 'No local Whisper GGML model downloaded yet'
                : 'لم يتم تنزيل أي نموذج Whisper محلي بعد'}
            </h3>
            <p class="text-xs text-slate-600 dark:text-slate-300 leading-relaxed">
              {studio.isEnglish
                ? 'Choose which GGML model you want to download for local Arabic transcription (e.g. Small Q5 ~190 MB or Large-v3 Turbo Q5 ~574 MB). You can still import and edit .SRT files offline right away.'
                : 'اختر نموذج GGML الذي تفضله للتفريغ المحلي (مثل Small Q5 بحجم 190MB أو Large-v3 Turbo Q5 بحجم 574MB). يمكنك استيراد وتعديل ملفات .SRT فوراً بدون إنترنت.'}
            </p>
          </div>
        </div>
        <button
          type="button"
          onclick={() => (studio.showModelManager = true)}
          class="px-4 py-2 rounded-xl bg-amber-500 hover:bg-amber-400 text-slate-950 font-bold text-xs flex items-center gap-1.5 shrink-0 shadow-sm transition"
        >
          <Download class="w-4 h-4" />
          <span>{studio.isEnglish ? 'Choose Model to Download' : 'اختيار نموذج للتحميل'}</span>
        </button>
      </div>
    {/if}

    <!-- Hero Drop Zone & Quick Actions -->
    <div
      class="relative rounded-2xl border-2 border-dashed p-8 sm:p-10 transition-all text-center space-y-6 {studio.dragOver
        ? 'border-brand-500 bg-brand-500/8 scale-[1.005]'
        : 'border-slate-300 dark:border-studio-border-strong bg-white dark:bg-studio-panel/80 hover:border-brand-500/50'}"
    >
      <div class="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-emerald-500/10 border border-emerald-500/20 text-emerald-600 dark:text-emerald-400 text-xs font-bold">
        <ShieldCheck class="w-3.5 h-3.5" />
        <span>
          {studio.isEnglish
            ? '100% Local Native Rust Engine · Zero Uploads'
            : 'محرك Rust محلي 100% · صفر رفع للإنترنت'}
        </span>
      </div>

      <div class="space-y-2 max-w-xl mx-auto">
        <h1 class="text-2xl sm:text-3xl font-bold tracking-tight text-slate-900 dark:text-white">
          {studio.isEnglish ? 'SubCraft Desktop Studio' : 'استوديو ساب كرافت للترجمة'}
        </h1>
        <p class="text-sm text-slate-500 dark:text-slate-400 leading-relaxed">
          {studio.isEnglish
            ? 'Drop a video or audio file to open, drop multiple files to queue a batch run, or drop an .SRT file to edit with waveform precision.'
            : 'اسحب ملف فيديو أو صوت للفتح الفوري، أو اسحب عدة ملفات معاً لإضافتها لقائمة التفريغ بالدفعة، أو اسحب ملف .SRT لتعديله مع الموجة الصوتية.'}
        </p>
      </div>

      <div class="flex flex-wrap items-center justify-center gap-2.5 pt-1">
        <button
          type="button"
          onclick={() => void studio.pickAndOpenMedia()}
          class="px-5 py-2.5 rounded-xl bg-brand-600 hover:bg-brand-500 text-white font-bold text-sm shadow-md shadow-brand-600/20 flex items-center gap-2 transition"
        >
          <FolderOpen class="w-4 h-4" />
          <span>{studio.isEnglish ? 'Open Video / Audio' : 'فتح فيديو أو صوت'}</span>
        </button>

        <button
          type="button"
          onclick={() => void studio.pickAndEnqueueBatch()}
          class="px-4 py-2.5 rounded-xl bg-slate-100 dark:bg-studio-elevated hover:bg-slate-200 dark:hover:bg-dark-700 text-slate-800 dark:text-slate-100 border border-slate-200 dark:border-studio-border-strong font-bold text-sm flex items-center gap-2 transition"
        >
          <Layers class="w-4 h-4 text-brand-500" />
          <span>{studio.isEnglish ? 'Batch Queue Files' : 'إضافة ملفات للدفعة'}</span>
        </button>

        <button
          type="button"
          onclick={() => void studio.pickAndImportSrt()}
          class="px-4 py-2.5 rounded-xl bg-slate-100 dark:bg-studio-elevated hover:bg-slate-200 dark:hover:bg-dark-700 text-slate-800 dark:text-slate-100 border border-slate-200 dark:border-studio-border-strong font-bold text-sm flex items-center gap-2 transition"
        >
          <Upload class="w-4 h-4 text-emerald-500" />
          <span>{studio.isEnglish ? 'Import .SRT' : 'استيراد .SRT'}</span>
        </button>

        <button
          type="button"
          onclick={() => void studio.createBlankProject()}
          class="px-4 py-2.5 rounded-xl bg-transparent hover:bg-slate-100 dark:hover:bg-studio-elevated text-slate-600 dark:text-slate-300 border border-slate-200 dark:border-studio-border font-bold text-sm flex items-center gap-2 transition"
        >
          <FilePlus2 class="w-4 h-4" />
          <span>{studio.isEnglish ? 'Blank Project' : 'مشروع فارغ'}</span>
        </button>
      </div>
    </div>

    <!-- Recent Projects Grid -->
    <section class="space-y-3">
      <div class="flex items-center justify-between">
        <div class="flex items-center gap-2">
          <Clock class="w-4 h-4 text-slate-400" />
          <h2 class="text-sm font-bold text-slate-800 dark:text-slate-100">
            {studio.isEnglish ? 'Recent Projects' : 'المشاريع الأخيرة'}
          </h2>
          {#if studio.projects.length > 0}
            <span dir="ltr" class="text-xs font-mono px-1.5 py-0.5 rounded bg-slate-200/80 dark:bg-studio-elevated text-slate-600 dark:text-slate-300">
              {studio.projects.length}
            </span>
          {/if}
        </div>
        <button
          type="button"
          onclick={() => (studio.showModelManager = true)}
          class="text-xs font-bold text-brand-600 dark:text-brand-400 hover:underline flex items-center gap-1"
        >
          <Download class="w-3.5 h-3.5" />
          <span>{studio.isEnglish ? 'Manage Whisper Models' : 'إدارة نماذج Whisper'}</span>
        </button>
      </div>

      {#if studio.projects.length === 0}
        <div class="rounded-2xl border border-slate-200 dark:border-studio-border bg-white/60 dark:bg-studio-panel/40 py-10 text-center text-xs text-slate-400">
          {studio.isEnglish
            ? 'Your recent subtitle projects will be saved automatically in local SQLite.'
            : 'ستظهر هنا مشاريع الترجمة الأخيرة المحفوظة تلقائياً في قاعدة البيانات المحلية.'}
        </div>
      {:else}
        <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
          {#each studio.projects as prj (prj.id)}
            <div
              role="button"
              tabindex="0"
              onclick={() => void studio.openProject(prj.id)}
              onkeydown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault();
                  void studio.openProject(prj.id);
                }
              }}
              class="group rounded-xl border border-slate-200 dark:border-studio-border bg-white dark:bg-studio-panel hover:border-brand-500/60 dark:hover:border-brand-500/60 p-3.5 text-start transition cursor-pointer flex flex-col justify-between gap-3"
            >
              <div class="flex items-start justify-between gap-2">
                <div class="flex items-center gap-2.5 min-w-0">
                  <div class="w-9 h-9 rounded-lg shrink-0 flex items-center justify-center {prj.hasVideo ? 'bg-brand-500/12 text-brand-500' : prj.mediaPath ? 'bg-emerald-500/12 text-emerald-500' : 'bg-slate-100 dark:bg-studio-elevated text-slate-400'}">
                    {#if prj.hasVideo}
                      <Film class="w-4 h-4" />
                    {:else if prj.mediaPath}
                      <FileAudio class="w-4 h-4" />
                    {:else}
                      <FileText class="w-4 h-4" />
                    {/if}
                  </div>
                  <div class="min-w-0">
                    <div class="font-bold text-sm text-slate-800 dark:text-slate-100 truncate" dir="auto">
                      {prj.title}
                    </div>
                    <div class="text-[11px] text-slate-400 truncate" dir="auto">
                      {prj.mediaFilename || 'subtitles.srt'}
                    </div>
                  </div>
                </div>
                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    void studio.deleteProjectById(prj.id);
                  }}
                  class="opacity-0 group-hover:opacity-100 p-1 rounded-md text-slate-400 hover:text-red-500 hover:bg-red-500/10 transition"
                  title={studio.isEnglish ? 'Delete project' : 'حذف المشروع'}
                  aria-label="Delete project"
                >
                  <Trash2 class="w-3.5 h-3.5" />
                </button>
              </div>

              <div class="flex items-center justify-between text-[11px] text-slate-500 dark:text-slate-400 pt-2 border-t border-slate-100 dark:border-studio-border/70">
                <div class="flex items-center gap-2">
                  <span>{dialectFlag(prj.dialectId)}</span>
                  <span dir="ltr" class="font-mono font-bold text-slate-700 dark:text-slate-300">
                    {prj.cueCount} {studio.isEnglish ? 'cues' : 'سطر'}
                  </span>
                  {#if prj.mediaDuration > 0}
                    <span>·</span>
                    <span dir="ltr" class="font-mono">{formatPlayerTime(prj.mediaDuration)}</span>
                  {/if}
                </div>
                <span class="truncate max-w-[110px]">{formatDateShort(prj.updatedAt)}</span>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  </div>
</div>
