<script lang="ts">
  import {
    AlertTriangle,
    ArrowRight,
    ArrowUpCircle,
    CheckCircle2,
    Download,
    ExternalLink,
    Loader2,
    RefreshCw,
    RotateCw,
    ShieldCheck,
    X,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { studio } from '../../lib/studio.svelte';
  import { formatReleaseDate, formatUpdateBytes } from '../../lib/updater';

  const releaseDateLabel = $derived.by(() =>
    formatReleaseDate(studio.availableUpdate?.date ?? null, studio.isEnglish)
  );

  const isWorkActive = $derived(studio.isTranscribing || studio.batchRunning);
</script>

{#if studio.showUpdateModal}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/65 backdrop-blur-xs">
    <div
      use:clickOutside={() => studio.closeUpdateModal()}
      class="bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong rounded-2xl max-w-lg w-full overflow-hidden shadow-2xl flex flex-col"
    >
      <!-- Header -->
      <div class="px-5 py-3.5 border-b border-slate-200 dark:border-studio-border flex items-center justify-between gap-3">
        <div class="flex items-center gap-2.5 min-w-0">
          <div class="w-8 h-8 rounded-xl bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 flex items-center justify-center shrink-0">
            <ArrowUpCircle class="w-4.5 h-4.5" />
          </div>
          <div class="min-w-0">
            <h2 class="font-bold text-sm text-slate-900 dark:text-white truncate">
              {#if studio.updatePhase === 'ready-to-restart'}
                {studio.isEnglish ? 'Update Installed' : 'تم تثبيت التحديث'}
              {:else if studio.availableUpdate}
                {studio.isEnglish ? 'New Version Available' : 'يتوفر إصدار جديد'}
              {:else}
                {studio.isEnglish ? 'Software Update' : 'تحديث التطبيق'}
              {/if}
            </h2>
            <p class="text-[11px] text-slate-500 dark:text-slate-400">
              {studio.isEnglish
                ? 'Signed official SubCraft release'
                : 'إصدار رسمي موقّع رقمياً من ساب كرافت'}
            </p>
          </div>
        </div>

        <button
          type="button"
          onclick={() => studio.closeUpdateModal()}
          disabled={studio.isUpdateBusy}
          class="p-1 rounded-lg text-slate-400 hover:text-slate-900 dark:hover:text-white disabled:opacity-30 transition"
          aria-label="Close update modal"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <!-- Content -->
      <div class="p-5 space-y-4 text-xs">
        {#if studio.availableUpdate}
          <!-- Version comparison card -->
          <div class="rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border p-3.5 flex items-center justify-between gap-3 flex-wrap">
            <div dir="ltr" class="flex items-center gap-2 font-mono">
              <span class="px-2 py-0.5 rounded-md bg-slate-200/80 dark:bg-studio-elevated text-slate-600 dark:text-slate-300 font-bold">
                v{studio.availableUpdate.currentVersion}
              </span>
              <ArrowRight class="w-3.5 h-3.5 text-slate-400" />
              <span class="px-2 py-0.5 rounded-md bg-emerald-500/15 border border-emerald-500/30 text-emerald-700 dark:text-emerald-400 font-bold">
                v{studio.availableUpdate.version}
              </span>
            </div>

            {#if releaseDateLabel}
              <span class="text-[11px] text-slate-500 dark:text-slate-400">
                {releaseDateLabel}
              </span>
            {/if}
          </div>

          <!-- Release notes -->
          <div class="space-y-1.5">
            <div class="flex items-center justify-between">
              <span class="font-bold text-slate-700 dark:text-slate-200">
                {studio.isEnglish ? "What's New" : 'ما الجديد في هذا الإصدار'}
              </span>
              <button
                type="button"
                onclick={() => void studio.openUpdateReleasePage()}
                class="text-[11px] font-bold text-brand-600 dark:text-brand-400 hover:underline flex items-center gap-1"
              >
                <span>{studio.isEnglish ? 'Release Notes on GitHub' : 'عرض على GitHub'}</span>
                <ExternalLink class="w-3 h-3" />
              </button>
            </div>

            <div
              dir="auto"
              class="max-h-44 overflow-y-auto rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border p-3 text-slate-700 dark:text-slate-300 whitespace-pre-wrap leading-relaxed select-text"
            >
              {studio.availableUpdate.body ??
                (studio.isEnglish
                  ? 'Bug fixes, stability improvements, and performance enhancements.'
                  : 'إصلاحات للأخطاء وتحسينات في الأداء والاستقرار.')}
            </div>
          </div>
        {:else if studio.updatePhase === 'checking'}
          <div class="py-6 flex flex-col items-center justify-center gap-2 text-slate-500 dark:text-slate-400">
            <Loader2 class="w-6 h-6 animate-spin text-brand-500" />
            <span class="font-bold">
              {studio.isEnglish ? 'Checking for updates...' : 'جارٍ التحقق من التحديثات...'}
            </span>
          </div>
        {:else if studio.updatePhase === 'up-to-date'}
          <div class="py-5 flex flex-col items-center justify-center gap-2 text-center">
            <CheckCircle2 class="w-7 h-7 text-emerald-500" />
            <div class="font-bold text-slate-900 dark:text-white">
              {studio.isEnglish
                ? `SubCraft v${studio.appVersion} is up to date`
                : `أنت تستخدم أحدث إصدار من ساب كرافت (v${studio.appVersion})`}
            </div>
          </div>
        {/if}

        <!-- Active work safety warning -->
        {#if isWorkActive && studio.availableUpdate && !studio.isUpdateBusy}
          <div class="rounded-xl bg-amber-500/10 border border-amber-500/30 p-3 flex items-start gap-2 text-amber-700 dark:text-amber-300">
            <AlertTriangle class="w-4 h-4 shrink-0 mt-0.5" />
            <div class="leading-snug">
              {studio.isEnglish
                ? 'A transcription or batch job is currently running. Please let it finish before installing the update.'
                : 'يوجد تفريغ أو قائمة دفعة قيد التشغيل حالياً. يرجى انتظار انتهائها قبل تثبيت التحديث.'}
            </div>
          </div>
        {/if}

        <!-- Download Progress -->
        {#if studio.updatePhase === 'downloading'}
          <div class="rounded-xl bg-brand-500/5 border border-brand-500/25 p-3.5 space-y-2">
            <div class="flex items-center justify-between font-bold text-slate-800 dark:text-slate-100">
              <span class="flex items-center gap-1.5">
                <Loader2 class="w-3.5 h-3.5 animate-spin text-brand-500" />
                {studio.isEnglish ? 'Downloading update...' : 'جارٍ تنزيل التحديث...'}
              </span>
              <span dir="ltr" class="font-mono text-brand-600 dark:text-brand-400">
                {#if studio.updateProgress.percent !== null}
                  {studio.updateProgress.percent}%
                {:else}
                  {formatUpdateBytes(studio.updateProgress.downloadedBytes)}
                {/if}
              </span>
            </div>
            <div class="h-2 rounded-full bg-slate-200 dark:bg-studio-elevated overflow-hidden">
              <div
                class="h-full bg-brand-500 transition-all duration-150"
                style="width: {studio.updateProgress.percent ?? 35}%"
              ></div>
            </div>
            <div dir="ltr" class="flex items-center justify-between text-[11px] font-mono text-slate-500 dark:text-slate-400">
              <span>{formatUpdateBytes(studio.updateProgress.downloadedBytes)}</span>
              <span>
                {studio.updateProgress.totalBytes
                  ? formatUpdateBytes(studio.updateProgress.totalBytes)
                  : '...'}
              </span>
            </div>
          </div>
        {:else if studio.updatePhase === 'installing'}
          <div class="rounded-xl bg-emerald-500/10 border border-emerald-500/30 p-3.5 flex items-start gap-2.5 text-emerald-700 dark:text-emerald-300">
            <Loader2 class="w-4 h-4 animate-spin shrink-0 mt-0.5" />
            <div class="space-y-0.5">
              <div class="font-bold">
                {studio.isEnglish
                  ? 'Verifying signature & installing update...'
                  : 'جارٍ التحقق من التوقيع وتثبيت التحديث...'}
              </div>
              <div class="text-[11px] opacity-85">
                {studio.isEnglish
                  ? 'Your projects are saved automatically. SubCraft will restart once installation completes.'
                  : 'تم حفظ مشاريعك تلقائياً. سيتم إعادة تشغيل التطبيق فور اكتمال التثبيت.'}
              </div>
            </div>
          </div>
        {:else if studio.updatePhase === 'ready-to-restart'}
          <div class="rounded-xl bg-emerald-500/10 border border-emerald-500/30 p-3.5 flex items-start gap-2.5 text-emerald-700 dark:text-emerald-300">
            <CheckCircle2 class="w-4 h-4 shrink-0 mt-0.5" />
            <div class="space-y-0.5">
              <div class="font-bold">
                {studio.isEnglish ? 'Update installed successfully!' : 'تم تثبيت التحديث بنجاح!'}
              </div>
              <div class="text-[11px] opacity-85">
                {studio.updateError ??
                  (studio.isEnglish
                    ? 'Restart SubCraft to start using the new version.'
                    : 'أعد تشغيل ساب كرافت لبدء استخدام النسخة الجديدة.')}
              </div>
            </div>
          </div>
        {:else if studio.updatePhase === 'error' && studio.updateError}
          <div class="rounded-xl bg-red-500/10 border border-red-500/30 p-3.5 flex items-start gap-2.5 text-red-600 dark:text-red-400">
            <AlertTriangle class="w-4 h-4 shrink-0 mt-0.5" />
            <div class="space-y-1 min-w-0">
              <div class="font-bold">
                {studio.isEnglish ? 'Update could not be completed' : 'تعذر إكمال التحديث'}
              </div>
              <div class="text-[11px] break-words leading-snug opacity-90">{studio.updateError}</div>
            </div>
          </div>
        {/if}

        <!-- Security note -->
        {#if studio.availableUpdate && studio.updatePhase === 'available'}
          <div class="flex items-center gap-1.5 text-[11px] text-slate-400">
            <ShieldCheck class="w-3.5 h-3.5 text-emerald-500 shrink-0" />
            <span>
              {studio.isEnglish
                ? 'Updates are cryptographically verified before installation. Your local projects & models stay untouched.'
                : 'يتم التحقق من التوقيع الرقمي للتحديث قبل التثبيت. تبقى مشاريعك ونماذجك المحلية كما هي.'}
            </span>
          </div>
        {/if}
      </div>

      <!-- Footer -->
      <div class="px-5 py-3 border-t border-slate-200 dark:border-studio-border bg-slate-50/60 dark:bg-studio-bg/60 flex items-center justify-between gap-2 text-xs">
        <button
          type="button"
          onclick={() => studio.closeUpdateModal()}
          disabled={studio.isUpdateBusy}
          class="px-3 py-1.5 rounded-lg font-bold text-slate-600 dark:text-slate-300 hover:bg-slate-200/70 dark:hover:bg-studio-elevated disabled:opacity-40 transition"
        >
          {studio.isEnglish ? 'Later' : 'لاحقاً'}
        </button>

        <div class="flex items-center gap-2">
          {#if studio.updatePhase === 'error'}
            <button
              type="button"
              onclick={() => void studio.openUpdateReleasePage()}
              class="px-3 py-1.5 rounded-xl font-bold border border-slate-200 dark:border-studio-border text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-studio-elevated flex items-center gap-1.5 transition"
            >
              <ExternalLink class="w-3.5 h-3.5" />
              <span>{studio.isEnglish ? 'Download Manually' : 'تنزيل يدوي'}</span>
            </button>
            <button
              type="button"
              onclick={() =>
                studio.availableUpdate
                  ? void studio.installAvailableUpdate()
                  : void studio.checkForUpdates({ silent: false })}
              class="px-4 py-1.5 rounded-xl font-bold bg-brand-600 hover:bg-brand-500 text-white flex items-center gap-1.5 transition"
            >
              <RefreshCw class="w-3.5 h-3.5" />
              <span>{studio.isEnglish ? 'Retry' : 'إعادة المحاولة'}</span>
            </button>
          {:else if studio.updatePhase === 'ready-to-restart'}
            <button
              type="button"
              onclick={() => void studio.restartAfterUpdate()}
              class="px-4 py-1.5 rounded-xl font-bold bg-emerald-600 hover:bg-emerald-500 text-white flex items-center gap-1.5 transition"
            >
              <RotateCw class="w-3.5 h-3.5" />
              <span>{studio.isEnglish ? 'Restart Now' : 'إعادة التشغيل الآن'}</span>
            </button>
          {:else if studio.availableUpdate}
            <button
              type="button"
              onclick={() => void studio.installAvailableUpdate()}
              disabled={studio.isUpdateBusy || isWorkActive}
              class="px-4 py-1.5 rounded-xl font-bold bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white flex items-center gap-1.5 transition"
            >
              {#if studio.isUpdateBusy}
                <Loader2 class="w-3.5 h-3.5 animate-spin" />
                <span>
                  {studio.updatePhase === 'installing'
                    ? studio.isEnglish
                      ? 'Installing...'
                      : 'جارٍ التثبيت...'
                    : studio.isEnglish
                      ? 'Downloading...'
                      : 'جارٍ التنزيل...'}
                </span>
              {:else}
                <Download class="w-3.5 h-3.5" />
                <span>{studio.isEnglish ? 'Update & Restart' : 'تحديث وإعادة التشغيل'}</span>
              {/if}
            </button>
          {:else}
            <button
              type="button"
              onclick={() => void studio.checkForUpdates({ silent: false })}
              disabled={studio.updatePhase === 'checking'}
              class="px-4 py-1.5 rounded-xl font-bold bg-brand-600 hover:bg-brand-500 disabled:opacity-40 text-white flex items-center gap-1.5 transition"
            >
              <RefreshCw class="w-3.5 h-3.5 {studio.updatePhase === 'checking' ? 'animate-spin' : ''}" />
              <span>{studio.isEnglish ? 'Check Again' : 'إعادة التحقق'}</span>
            </button>
          {/if}
        </div>
      </div>
    </div>
  </div>
{/if}
