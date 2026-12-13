<script lang="ts">
  import {
    CheckCircle2,
    Cpu,
    Download,
    ExternalLink,
    HardDrive,
    Loader2,
    Shield,
    Trash2,
    X,
    Zap,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { formatBytes } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';
  import { revealInFileManager } from '../../lib/tauri';

  let showF16 = $state(false);

  const visibleModels = $derived.by(() => {
    const all = studio.modelsCatalog?.models ?? [];
    if (showF16) return all;
    return all.filter((m) => m.quantized);
  });

  function formatSpeed(bps: number): string {
    if (!bps || bps <= 0) return '';
    return `${formatBytes(bps)}/s`;
  }

  function formatEta(secs: number | null): string {
    if (secs === null || !Number.isFinite(secs) || secs <= 0) return '';
    if (secs < 60) return `${Math.ceil(secs)}s`;
    return `${Math.floor(secs / 60)}m ${Math.ceil(secs % 60)}s`;
  }
</script>

{#if studio.showModelManager}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/65 backdrop-blur-xs">
    <div
      use:clickOutside={() => (studio.showModelManager = false)}
      class="w-full max-w-3xl max-h-[85vh] rounded-2xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl flex flex-col overflow-hidden"
    >
      <!-- Header -->
      <div class="px-5 py-4 border-b border-slate-200 dark:border-studio-border flex items-center justify-between gap-3">
        <div class="flex items-center gap-2.5">
          <div class="w-9 h-9 rounded-xl bg-brand-500/12 text-brand-500 flex items-center justify-center">
            <Cpu class="w-5 h-5" />
          </div>
          <div>
            <h2 class="text-base font-bold text-slate-900 dark:text-white">
              {studio.isEnglish ? 'Whisper GGML Model Manager' : 'مدير نماذج Whisper المحلية (GGML)'}
            </h2>
            <p class="text-xs text-slate-400">
              {studio.isEnglish
                ? 'Choose which models to download. Quantized Q5 models cut RAM usage by ~65%.'
                : 'اختر النماذج التي تريد تنزيلها. نماذج Q5 المضغوطة توفر ~65% من استهلاك الذاكرة.'}
            </p>
          </div>
        </div>
        <button
          type="button"
          onclick={() => (studio.showModelManager = false)}
          class="p-1.5 rounded-lg text-slate-400 hover:text-slate-900 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-studio-elevated"
          aria-label="Close"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <!-- Filter & Directory Bar -->
      <div class="px-5 py-2.5 border-b border-slate-100 dark:border-studio-border bg-slate-50/70 dark:bg-studio-bg/50 flex flex-wrap items-center justify-between gap-2 text-xs">
        <div class="inline-flex rounded-lg border border-slate-200 dark:border-studio-border bg-white dark:bg-studio-panel p-0.5">
          <button
            type="button"
            onclick={() => (showF16 = false)}
            class="px-3 py-1 rounded-md font-bold transition {!showF16
              ? 'bg-brand-600 text-white'
              : 'text-slate-500 dark:text-slate-400'}"
          >
            {studio.isEnglish ? 'Quantized Q5 (Recommended)' : 'مضغوط Q5 (موصى به)'}
          </button>
          <button
            type="button"
            onclick={() => (showF16 = true)}
            class="px-3 py-1 rounded-md font-bold transition {showF16
              ? 'bg-brand-600 text-white'
              : 'text-slate-500 dark:text-slate-400'}"
          >
            {studio.isEnglish ? 'All (incl. F16)' : 'الكل (شامل F16)'}
          </button>
        </div>

        <div class="flex items-center gap-2">
          {#if studio.telemetry.loaded_model_id}
            <button
              type="button"
              onclick={() => void studio.unloadModelFromRam()}
              class="px-2.5 py-1 rounded-lg bg-amber-500/12 text-amber-500 hover:bg-amber-500 hover:text-slate-950 font-bold flex items-center gap-1 transition"
            >
              <Zap class="w-3.5 h-3.5" />
              <span>{studio.isEnglish ? 'Unload RAM' : 'تفريغ الرام'}</span>
            </button>
          {/if}
          {#if studio.modelsCatalog?.modelsDir}
            <button
              type="button"
              onclick={() => studio.modelsCatalog && void revealInFileManager(studio.modelsCatalog.modelsDir)}
              class="px-2.5 py-1 rounded-lg border border-slate-200 dark:border-studio-border text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-studio-elevated flex items-center gap-1 transition"
            >
              <ExternalLink class="w-3.5 h-3.5" />
              <span>{studio.isEnglish ? 'Models Folder' : 'مجلد النماذج'}</span>
            </button>
          {/if}
        </div>
      </div>

      <!-- Models List -->
      <div class="flex-1 overflow-y-auto p-5 space-y-2.5">
        <!-- Native Silero VAD Card -->
        {#if studio.modelsCatalog?.vadModel}
          {@const vad = studio.modelsCatalog.vadModel}
          {@const dl = studio.downloadProgress[vad.id]}
          <div class="rounded-xl border border-emerald-500/30 bg-emerald-500/[0.04] p-3.5 flex flex-col gap-2">
            <div class="flex items-center justify-between gap-3">
              <div class="flex items-center gap-2.5 min-w-0">
                <div class="w-8 h-8 rounded-lg bg-emerald-500/15 text-emerald-500 flex items-center justify-center shrink-0">
                  <Shield class="w-4 h-4" />
                </div>
                <div class="min-w-0">
                  <div class="text-xs font-bold text-slate-800 dark:text-slate-100">
                    {studio.isEnglish ? vad.nameEn : vad.nameAr}
                  </div>
                  <div class="text-[11px] text-slate-400">
                    {studio.isEnglish
                      ? 'Optional 1.8 MB Silero VAD model — skips silence and prevents Arabic Whisper hallucinations.'
                      : 'ملف خفيف (1.8 MB) لتخطي الصمت ومنع هلوسة Whisper في المقاطع الصامتة.'}
                  </div>
                </div>
              </div>

              <div class="flex items-center gap-2 shrink-0">
                {#if vad.downloaded}
                  <span class="px-2 py-1 rounded-lg bg-emerald-500/15 text-emerald-500 text-xs font-bold flex items-center gap-1">
                    <CheckCircle2 class="w-3.5 h-3.5" />
                    <span>{formatBytes(vad.sizeBytes)}</span>
                  </span>
                  <button
                    type="button"
                    onclick={() => void studio.deleteModel(vad.id)}
                    class="p-1.5 rounded-lg text-slate-400 hover:text-red-500 hover:bg-red-500/10"
                    aria-label="Delete VAD"
                  >
                    <Trash2 class="w-3.5 h-3.5" />
                  </button>
                {:else if dl}
                  {@const isCancelling = Boolean(studio.cancellingModels[vad.id])}
                  <button
                    type="button"
                    disabled={isCancelling}
                    onclick={() => void studio.cancelModelDownload(vad.id)}
                    class="px-2.5 py-1 rounded-lg text-xs font-bold flex items-center gap-1.5 transition {isCancelling
                      ? 'bg-amber-500/15 text-amber-500 cursor-wait'
                      : 'bg-red-500/15 hover:bg-red-500 text-red-500 hover:text-white'}"
                  >
                    {#if isCancelling}
                      <Loader2 class="w-3.5 h-3.5 animate-spin" />
                      <span>{studio.isEnglish ? 'Stopping...' : 'جاري الإيقاف...'}</span>
                    {:else}
                      <span>{studio.isEnglish ? 'Cancel' : 'إلغاء'}</span>
                    {/if}
                  </button>
                {:else}
                  <button
                    type="button"
                    onclick={() => void studio.downloadModel(vad.id)}
                    class="px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-bold flex items-center gap-1.5 transition"
                  >
                    <Download class="w-3.5 h-3.5" />
                    <span>~2 MB</span>
                  </button>
                {/if}
              </div>
            </div>
            {#if dl}
              <div class="w-full h-1.5 bg-slate-200 dark:bg-studio-bg rounded-full overflow-hidden">
                <div class="h-full bg-emerald-500 transition-all" style="width: {dl.percent}%"></div>
              </div>
            {/if}
          </div>
        {/if}

        <!-- Whisper Models -->
        {#each visibleModels as m (m.id)}
          {@const dl = studio.downloadProgress[m.id]}
          <div class="rounded-xl border p-3.5 flex flex-col gap-2 transition {studio.modelId === m.id
            ? 'border-brand-500/60 bg-brand-500/[0.04]'
            : 'border-slate-200 dark:border-studio-border bg-slate-50/60 dark:bg-studio-bg/60'}">
            <div class="flex items-center justify-between gap-3">
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-2 flex-wrap">
                  <span class="text-xs font-bold text-slate-900 dark:text-slate-100">
                    {studio.isEnglish ? m.nameEn : m.nameAr}
                  </span>
                  {#if m.recommended}
                    <span class="text-[10px] font-bold px-1.5 py-0.5 rounded bg-brand-500/15 text-brand-500">
                      {studio.isEnglish ? 'Recommended' : 'موصى به'}
                    </span>
                  {/if}
                  {#if m.loadedInRam}
                    <span class="text-[10px] font-bold px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-500">
                      {studio.isEnglish ? 'Loaded in RAM' : 'محمّل بالرام'}
                    </span>
                  {/if}
                </div>
                <div dir="ltr" class="text-[11px] font-mono text-slate-400 flex items-center gap-2.5 mt-1">
                  <span class="flex items-center gap-1">
                    <HardDrive class="w-3 h-3" />
                    {m.downloaded ? formatBytes(m.sizeBytes) : `~${m.estimatedMb} MB`}
                  </span>
                  <span>· RAM {m.ramEstimate}</span>
                  <span>· Speed {m.speedLabel}</span>
                </div>
              </div>

              <div class="flex items-center gap-1.5 shrink-0">
                {#if m.downloaded}
                  <button
                    type="button"
                    onclick={() => {
                      studio.modelId = m.id;
                      studio.persistConfig();
                    }}
                    class="px-3 py-1.5 rounded-lg text-xs font-bold transition {studio.modelId === m.id
                      ? 'bg-brand-600 text-white'
                      : 'bg-white dark:bg-studio-elevated border border-slate-200 dark:border-studio-border-strong text-slate-700 dark:text-slate-200 hover:border-brand-500'}"
                  >
                    {studio.modelId === m.id
                      ? studio.isEnglish
                        ? 'Active'
                        : 'مفعّل'
                      : studio.isEnglish
                        ? 'Use Model'
                        : 'اختيار'}
                  </button>
                  <button
                    type="button"
                    onclick={() => void studio.deleteModel(m.id)}
                    class="p-1.5 rounded-lg text-slate-400 hover:text-red-500 hover:bg-red-500/10 transition"
                    title={studio.isEnglish ? 'Delete from disk' : 'حذف من القرص'}
                  >
                    <Trash2 class="w-4 h-4" />
                  </button>
                {:else if dl}
                  {@const isCancelling = Boolean(studio.cancellingModels[m.id])}
                  <button
                    type="button"
                    disabled={isCancelling}
                    onclick={() => void studio.cancelModelDownload(m.id)}
                    class="px-3 py-1.5 rounded-lg text-xs font-bold flex items-center gap-1.5 transition {isCancelling
                      ? 'bg-amber-500/15 text-amber-500 cursor-wait'
                      : 'bg-red-500/15 hover:bg-red-500 text-red-500 hover:text-white'}"
                  >
                    {#if isCancelling}
                      <Loader2 class="w-3.5 h-3.5 animate-spin" />
                      <span>{studio.isEnglish ? 'Stopping...' : 'جاري الإيقاف...'}</span>
                    {:else}
                      <span>{studio.isEnglish ? 'Cancel' : 'إيقاف'}</span>
                    {/if}
                  </button>
                {:else}
                  <button
                    type="button"
                    onclick={() => void studio.downloadModel(m.id)}
                    class="px-3 py-1.5 rounded-lg bg-brand-600 hover:bg-brand-500 text-white text-xs font-bold flex items-center gap-1.5 transition"
                  >
                    <Download class="w-3.5 h-3.5" />
                    <span>{studio.isEnglish ? 'Download' : 'تحميل'}</span>
                  </button>
                {/if}
              </div>
            </div>

            {#if dl}
              <div class="space-y-1">
                <div class="w-full h-1.5 bg-slate-200 dark:bg-studio-elevated rounded-full overflow-hidden">
                  <div class="h-full bg-brand-500 transition-all duration-200" style="width: {Math.max(2, dl.percent)}%"></div>
                </div>
                <div dir="ltr" class="flex items-center justify-between text-[11px] font-mono text-slate-400">
                  <span>{formatBytes(dl.downloadedBytes)} / {formatBytes(dl.totalBytes)} ({dl.percent.toFixed(1)}%)</span>
                  <span>
                    {formatSpeed(dl.speedBps)}
                    {#if formatEta(dl.etaSecs)} · ETA {formatEta(dl.etaSecs)}{/if}
                  </span>
                </div>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  </div>
{/if}
