<script lang="ts">
  import { ArrowUpCircle, Check, ChevronDown, Cpu, Monitor, RefreshCw, Sliders, X } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { studio } from '../../lib/studio.svelte';
  import RangeSlider from '../ui/RangeSlider.svelte';

  let activeTab = $state<'dialect' | 'performance' | 'desktop'>('dialect');
  let unloadMenuOpen = $state(false);

  const unloadOptions = [
    { value: 0, en: 'Never (keep in RAM)', ar: 'أبداً (إبقاء في الذاكرة)' },
    { value: 2, en: 'After 2 minutes idle', ar: 'بعد دقيقتين من الخمول' },
    { value: 5, en: 'After 5 minutes idle (recommended)', ar: 'بعد 5 دقائق (موصى به)' },
    { value: 15, en: 'After 15 minutes idle', ar: 'بعد 15 دقيقة' },
  ];

  const activeUnloadLabel = $derived.by(() => {
    const found = unloadOptions.find((o) => o.value === studio.autoUnloadMinutes) ?? unloadOptions[2];
    return studio.isEnglish ? found.en : found.ar;
  });
</script>

{#if studio.showSettingsModal}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60">
    <div
      use:clickOutside={() => (studio.showSettingsModal = false)}
      class="studio-modal rounded-2xl max-w-xl w-full overflow-hidden flex flex-col"
    >
      <!-- Header -->
      <div class="px-5 py-4 border-b border-studio-light-border dark:border-studio-border flex items-center justify-between">
        <h2 class="font-medium text-sm text-ink-light dark:text-ink">
          {studio.isEnglish ? 'Studio settings' : 'إعدادات الاستوديو'}
        </h2>
        <button
          type="button"
          onclick={() => (studio.showSettingsModal = false)}
          class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated transition-colors duration-150"
          aria-label="Close settings"
        >
          <X class="w-4 h-4" strokeWidth={1.5} />
        </button>
      </div>

      <!-- Tabs -->
      <div class="px-5 pt-2 border-b border-studio-light-border dark:border-studio-border flex items-center gap-2 text-[13px]">
        <button
          type="button"
          onclick={() => (activeTab = 'dialect')}
          class="px-3 py-2.5 font-medium border-b-2 flex items-center gap-2 transition-colors duration-150 {activeTab === 'dialect'
            ? 'border-brand-600 dark:border-brand-500 text-ink-light dark:text-ink'
            : 'border-transparent text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
        >
          <Sliders class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Dialect & export' : 'اللهجة والتصدير'}</span>
        </button>

        <button
          type="button"
          onclick={() => (activeTab = 'performance')}
          class="px-3 py-2.5 font-medium border-b-2 flex items-center gap-2 transition-colors duration-150 {activeTab === 'performance'
            ? 'border-brand-600 dark:border-brand-500 text-ink-light dark:text-ink'
            : 'border-transparent text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
        >
          <Cpu class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Performance & RAM' : 'الأداء والذاكرة'}</span>
        </button>

        <button
          type="button"
          onclick={() => (activeTab = 'desktop')}
          class="px-3 py-2.5 font-medium border-b-2 flex items-center gap-2 transition-colors duration-150 {activeTab === 'desktop'
            ? 'border-brand-600 dark:border-brand-500 text-ink-light dark:text-ink'
            : 'border-transparent text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink'}"
        >
          <Monitor class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Desktop & updates' : 'سطح المكتب'}</span>
        </button>
      </div>

      <!-- Tab Content -->
      <div class="p-5 space-y-5 max-h-[65vh] overflow-y-auto text-[13px]">
        {#if activeTab === 'dialect'}
          <div class="space-y-2">
            <div class="flex items-center justify-between">
              <label for="s-prompt" class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Whisper dialect initial prompt' : 'النص التحضيري للهجة'}
              </label>
              <button
                type="button"
                onclick={() => studio.resetPromptToDialectDefault()}
                class="text-xs font-medium text-ink-light-secondary dark:text-ink-secondary hover:text-ink-light dark:hover:text-ink transition-colors duration-150"
              >
                {studio.isEnglish ? 'Reset default' : 'استعادة الافتراضي'}
              </button>
            </div>
            <textarea
              id="s-prompt"
              value={studio.customPrompt}
              oninput={(e) => studio.setCustomPrompt(e.currentTarget.value)}
              rows="3"
              dir="auto"
              class="w-full rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border p-3 text-[13px] leading-[1.7] text-ink-light dark:text-ink focus:outline-none focus:border-brand-500 select-text"
            ></textarea>
          </div>

          <div class="grid grid-cols-2 gap-4">
            <div class="space-y-2">
              <label for="s-maxchars" class="block font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Max chars per line' : 'أقصى حروف للسطر'}
              </label>
              <input
                id="s-maxchars"
                type="number"
                min="20"
                max="100"
                value={studio.maxChars}
                oninput={(e) => {
                  const n = Number(e.currentTarget.value);
                  if (Number.isFinite(n)) {
                    studio.maxChars = n;
                    studio.persistConfig();
                  }
                }}
                class="w-full h-9 rounded-lg bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border px-3 font-mono text-xs tabular-nums text-ink-light dark:text-ink select-text"
              />
            </div>
            <div class="space-y-2">
              <label for="s-maxdur" class="block font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Max cue duration (s)' : 'أقصى مدة للسطر (ث)'}
              </label>
              <input
                id="s-maxdur"
                type="number"
                min="2"
                max="15"
                step="0.5"
                value={studio.maxDuration}
                oninput={(e) => {
                  const n = Number(e.currentTarget.value);
                  if (Number.isFinite(n)) {
                    studio.maxDuration = n;
                    studio.persistConfig();
                  }
                }}
                class="w-full h-9 rounded-lg bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border px-3 font-mono text-xs tabular-nums text-ink-light dark:text-ink select-text"
              />
            </div>
          </div>

          <label class="flex items-start gap-3 p-4 rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border cursor-pointer">
            <input
              type="checkbox"
              checked={studio.useRtlMark}
              onchange={(e) => {
                studio.useRtlMark = e.currentTarget.checked;
                studio.persistConfig();
              }}
              class="mt-1 rounded"
            />
            <div class="space-y-0.5">
              <div class="font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Embed Unicode RLM (U+200F) on export' : 'تضمين علامة اتجاه اليمين (RLM) عند التصدير'}
              </div>
              <div class="text-xs text-ink-light-muted dark:text-ink-muted leading-[1.6]">
                {studio.isEnglish
                  ? 'Keeps punctuation and mixed Latin words aligned in YouTube players'
                  : 'يحافظ على استقامة علامات الترقيم والكلمات اللاتينية في مشغل يوتيوب'}
              </div>
            </div>
          </label>
        {:else if activeTab === 'performance'}
          <div class="space-y-4">
            <div class="space-y-2">
              <div class="flex items-center justify-between">
                <label for="s-threads" class="font-medium text-ink-light dark:text-ink">
                  {studio.isEnglish ? 'Whisper CPU threads' : 'عدد خيوط المعالج'}
                </label>
                <bdi dir="ltr" class="font-mono text-xs tabular-nums font-medium text-brand-700 dark:text-brand-400">
                  {studio.cpuThreads} / {studio.telemetry.logical_cores}
                </bdi>
              </div>
              <RangeSlider
                id="s-threads"
                min={1}
                max={Math.max(4, studio.telemetry.logical_cores)}
                step={1}
                value={studio.cpuThreads}
                oninput={(v) => {
                  studio.cpuThreads = v;
                  studio.persistConfig();
                }}
              />
              <p class="text-xs text-ink-light-muted dark:text-ink-muted">
                {studio.isEnglish
                  ? `Recommended: ${studio.telemetry.physical_cores} physical cores for steady throughput without UI lag`
                  : `الموصى به: ${studio.telemetry.physical_cores} أنوية فعلية لأفضل سرعة دون تجميد الواجهة`}
              </p>
            </div>

            <div class="relative space-y-2" use:clickOutside={() => (unloadMenuOpen = false)}>
              <span class="block font-medium text-ink-light dark:text-ink">
                {studio.isEnglish ? 'Auto-unload Whisper model from RAM' : 'تفريغ النموذج تلقائياً عند الخمول'}
              </span>
              <button
                type="button"
                onclick={() => (unloadMenuOpen = !unloadMenuOpen)}
                class="w-full h-10 rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border hover:border-studio-light-border-strong dark:hover:border-studio-border-strong px-3 font-medium text-ink-light dark:text-ink flex items-center justify-between text-start transition-colors duration-150"
              >
                <span>{activeUnloadLabel}</span>
                <ChevronDown class="w-4 h-4 text-ink-light-muted dark:text-ink-muted shrink-0 transition-transform duration-150 {unloadMenuOpen ? 'rotate-180' : ''}" strokeWidth={1.5} />
              </button>

              {#if unloadMenuOpen}
                <div class="studio-popover absolute inset-x-0 mt-2 rounded-xl p-1.5 space-y-0.5 z-50">
                  {#each unloadOptions as opt (opt.value)}
                    <button
                      type="button"
                      onclick={() => {
                        studio.setAutoUnload(opt.value);
                        unloadMenuOpen = false;
                      }}
                      class="w-full px-2.5 py-2 rounded-lg text-start text-[13px] flex items-center justify-between transition-colors duration-150 {studio.autoUnloadMinutes === opt.value
                        ? 'bg-brand-500/14 text-ink-light dark:text-ink font-medium'
                        : 'text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
                    >
                      <span>{studio.isEnglish ? opt.en : opt.ar}</span>
                      {#if studio.autoUnloadMinutes === opt.value}
                        <Check class="w-4 h-4 text-brand-600 dark:text-brand-400 shrink-0" strokeWidth={1.75} />
                      {/if}
                    </button>
                  {/each}
                </div>
              {/if}
            </div>

            <label class="flex items-start gap-3 p-4 rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border cursor-pointer">
              <input
                type="checkbox"
                checked={studio.useVad}
                onchange={(e) => {
                  studio.useVad = e.currentTarget.checked;
                  studio.persistConfig();
                }}
                class="mt-1 rounded"
              />
              <div class="space-y-0.5">
                <div class="font-medium text-ink-light dark:text-ink">
                  {studio.isEnglish ? 'Silero VAD silence filter' : 'مرشح الصمت Silero VAD'}
                </div>
                <div class="text-xs text-ink-light-muted dark:text-ink-muted leading-[1.6]">
                  {studio.isEnglish
                    ? 'Skips silent passages automatically (requires the 1.8 MB VAD file in Model Manager)'
                    : 'يتخطى الصمت تلقائياً ويمنع الهلوسة (يتطلب ملف Silero VAD بحجم 1.8 MB)'}
                </div>
              </div>
            </label>
          </div>
        {:else}
          <div class="space-y-3">
            <label class="flex items-start gap-3 p-4 rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border cursor-pointer">
              <input
                type="checkbox"
                checked={studio.minimizeToTray}
                onchange={(e) => studio.setMinimizeToTraySetting(e.currentTarget.checked)}
                class="mt-1 rounded"
              />
              <div class="space-y-0.5">
                <div class="font-medium text-ink-light dark:text-ink">
                  {studio.isEnglish ? 'Minimize to system tray while transcribing' : 'التصغير إلى شريط النظام أثناء التفريغ'}
                </div>
                <div class="text-xs text-ink-light-muted dark:text-ink-muted leading-[1.6]">
                  {studio.isEnglish
                    ? 'Closing the window during an active job hides it to the tray instead of aborting'
                    : 'عند إغلاق النافذة أثناء العمل، تُخفى في شريط النظام بدلاً من الإيقاف'}
                </div>
              </div>
            </label>

            <label class="flex items-start gap-3 p-4 rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border cursor-pointer">
              <input
                type="checkbox"
                checked={studio.notifyOnComplete}
                onchange={(e) => {
                  studio.notifyOnComplete = e.currentTarget.checked;
                  studio.persistConfig();
                }}
                class="mt-1 rounded"
              />
              <div class="space-y-0.5">
                <div class="font-medium text-ink-light dark:text-ink">
                  {studio.isEnglish ? 'Desktop notifications on completion' : 'إشعارات سطح المكتب عند الاكتمال'}
                </div>
                <div class="text-xs text-ink-light-muted dark:text-ink-muted leading-[1.6]">
                  {studio.isEnglish
                    ? 'Show an OS notification when a transcription or batch queue finishes'
                    : 'إظهار إشعار نظام عند انتهاء التفريغ أو قائمة الدفعة'}
                </div>
              </div>
            </label>

            <!-- Software Updates Section -->
            <div class="rounded-xl bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border p-4 space-y-3">
              <div class="flex items-center justify-between gap-3 flex-wrap">
                <div class="space-y-0.5">
                  <div class="font-medium text-ink-light dark:text-ink flex items-center gap-2">
                    <span>{studio.isEnglish ? 'App updates' : 'تحديثات التطبيق'}</span>
                    <bdi dir="ltr" class="studio-kbd">v{studio.appVersion}</bdi>
                  </div>
                  <div class="text-xs text-ink-light-muted dark:text-ink-muted">
                    {#if studio.availableUpdate}
                      <span class="text-ok dark:text-ok-dark font-medium">
                        {studio.isEnglish ? 'Version' : 'الإصدار'}
                        <bdi dir="ltr" class="font-mono">v{studio.availableUpdate.version}</bdi>
                        {studio.isEnglish ? 'ready to install' : 'جاهز للتثبيت'}
                      </span>
                    {:else if studio.updatePhase === 'checking'}
                      {studio.isEnglish ? 'Checking for updates' : 'جارٍ التحقق من التحديثات'}
                    {:else if studio.updatePhase === 'up-to-date'}
                      {studio.isEnglish ? 'Up to date' : 'أنت تستخدم أحدث إصدار'}
                    {:else if studio.updatePhase === 'error' && studio.updateError}
                      <span class="text-err dark:text-err-dark">{studio.updateError}</span>
                    {:else}
                      {studio.isEnglish
                        ? 'Check GitHub Releases for signed SubCraft updates'
                        : 'التحقق من الإصدارات الموقّعة على GitHub'}
                    {/if}
                  </div>
                </div>

                {#if studio.availableUpdate}
                  <button
                    type="button"
                    onclick={() => {
                      studio.showSettingsModal = false;
                      studio.showUpdateModal = true;
                    }}
                    class="btn-primary h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-2 shrink-0"
                  >
                    <ArrowUpCircle class="w-4 h-4" strokeWidth={1.5} />
                    <span>
                      {studio.isEnglish ? 'Update' : 'تحديث'}
                      <bdi dir="ltr" class="font-mono">v{studio.availableUpdate.version}</bdi>
                    </span>
                  </button>
                {:else}
                  <button
                    type="button"
                    onclick={() => void studio.checkForUpdates({ silent: false })}
                    disabled={studio.updatePhase === 'checking' || studio.isUpdateBusy}
                    class="btn-secondary h-8 px-3 rounded-lg text-xs font-medium flex items-center gap-2 disabled:opacity-40 shrink-0"
                  >
                    <RefreshCw class="w-4 h-4 text-ink-light-muted dark:text-ink-muted {studio.updatePhase === 'checking' ? 'animate-spin' : ''}" strokeWidth={1.5} />
                    <span>{studio.isEnglish ? 'Check for updates' : 'التحقق من التحديثات'}</span>
                  </button>
                {/if}
              </div>

              <label class="flex items-start gap-3 pt-3 border-t border-studio-light-border dark:border-studio-border cursor-pointer">
                <input
                  type="checkbox"
                  checked={studio.autoCheckUpdates}
                  onchange={(e) => {
                    studio.autoCheckUpdates = e.currentTarget.checked;
                    studio.persistConfig();
                  }}
                  class="mt-1 rounded"
                />
                <div class="space-y-0.5">
                  <div class="font-medium text-ink-light dark:text-ink">
                    {studio.isEnglish
                      ? 'Check for updates on launch'
                      : 'التحقق من التحديثات عند فتح التطبيق'}
                  </div>
                  <div class="text-xs text-ink-light-muted dark:text-ink-muted leading-[1.6]">
                    {studio.isEnglish
                      ? 'Checks in the background and never downloads without your approval'
                      : 'يتحقق في الخلفية ولا ينزّل أي تحديث دون موافقتك'}
                  </div>
                </div>
              </label>
            </div>
          </div>
        {/if}
      </div>

      <!-- Footer -->
      <div class="px-5 py-3 border-t border-studio-light-border dark:border-studio-border bg-studio-light-bg dark:bg-studio-bg flex items-center justify-between text-[13px]">
        <button
          type="button"
          onclick={() => studio.resetConfigToDefaults()}
          class="h-8 px-3 rounded-lg font-medium text-err dark:text-err-dark hover:bg-err/10 transition-colors duration-150"
        >
          {studio.isEnglish ? 'Reset defaults' : 'استعادة الافتراضي'}
        </button>
        <button
          type="button"
          onclick={() => (studio.showSettingsModal = false)}
          class="btn-primary h-8 px-4 rounded-lg font-medium"
        >
          {studio.isEnglish ? 'Done' : 'تم'}
        </button>
      </div>
    </div>
  </div>
{/if}
