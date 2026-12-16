<script lang="ts">
  import { ArrowUpCircle, Check, ChevronDown, Cpu, Monitor, RefreshCw, Sliders, X } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { studio } from '../../lib/studio.svelte';

  let activeTab = $state<'dialect' | 'performance' | 'desktop'>('dialect');
  let unloadMenuOpen = $state(false);

  const unloadOptions = [
    { value: 0, en: 'Never (keep in RAM)', ar: 'أبداً (إبقاء في الرام)' },
    { value: 2, en: 'After 2 minutes idle', ar: 'بعد دقيقتين من الخمول' },
    { value: 5, en: 'After 5 minutes idle (Recommended)', ar: 'بعد 5 دقائق (موصى به)' },
    { value: 15, en: 'After 15 minutes idle', ar: 'بعد 15 دقيقة' },
  ];

  const activeUnloadLabel = $derived.by(() => {
    const found = unloadOptions.find((o) => o.value === studio.autoUnloadMinutes) ?? unloadOptions[2];
    return studio.isEnglish ? found.en : found.ar;
  });
</script>

{#if studio.showSettingsModal}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/65 backdrop-blur-xs">
    <div
      use:clickOutside={() => (studio.showSettingsModal = false)}
      class="bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong rounded-2xl max-w-xl w-full overflow-hidden shadow-2xl flex flex-col"
    >
      <!-- Header -->
      <div class="px-5 py-3.5 border-b border-slate-200 dark:border-studio-border flex items-center justify-between">
        <h2 class="font-bold text-sm text-slate-900 dark:text-white">
          {studio.isEnglish ? 'Studio Settings' : 'إعدادات الاستوديو'}
        </h2>
        <button
          type="button"
          onclick={() => (studio.showSettingsModal = false)}
          class="p-1 rounded-lg text-slate-400 hover:text-slate-900 dark:hover:text-white"
          aria-label="Close settings"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <!-- Tabs -->
      <div class="px-5 pt-3 border-b border-slate-200 dark:border-studio-border flex items-center gap-1 text-xs">
        <button
          type="button"
          onclick={() => (activeTab = 'dialect')}
          class="px-3 py-2 font-bold border-b-2 flex items-center gap-1.5 transition {activeTab === 'dialect'
            ? 'border-brand-500 text-brand-600 dark:text-brand-400'
            : 'border-transparent text-slate-500 hover:text-slate-800 dark:hover:text-slate-200'}"
        >
          <Sliders class="w-3.5 h-3.5" />
          <span>{studio.isEnglish ? 'Dialect & YouTube' : 'اللهجة ويوتيوب'}</span>
        </button>

        <button
          type="button"
          onclick={() => (activeTab = 'performance')}
          class="px-3 py-2 font-bold border-b-2 flex items-center gap-1.5 transition {activeTab === 'performance'
            ? 'border-brand-500 text-brand-600 dark:text-brand-400'
            : 'border-transparent text-slate-500 hover:text-slate-800 dark:hover:text-slate-200'}"
        >
          <Cpu class="w-3.5 h-3.5" />
          <span>{studio.isEnglish ? 'Performance & RAM' : 'الأداء والرام'}</span>
        </button>

        <button
          type="button"
          onclick={() => (activeTab = 'desktop')}
          class="px-3 py-2 font-bold border-b-2 flex items-center gap-1.5 transition {activeTab === 'desktop'
            ? 'border-brand-500 text-brand-600 dark:text-brand-400'
            : 'border-transparent text-slate-500 hover:text-slate-800 dark:hover:text-slate-200'}"
        >
          <Monitor class="w-3.5 h-3.5" />
          <span>{studio.isEnglish ? 'Desktop & Batch' : 'سطح المكتب'}</span>
        </button>
      </div>

      <!-- Tab Content -->
      <div class="p-5 space-y-4 max-h-[65vh] overflow-y-auto text-xs">
        {#if activeTab === 'dialect'}
          <div class="space-y-1.5">
            <div class="flex items-center justify-between">
              <label for="s-prompt" class="font-bold text-slate-700 dark:text-slate-200">
                {studio.isEnglish ? 'Whisper Dialect Initial Prompt' : 'النص التحضيري للهجة (Initial Prompt)'}
              </label>
              <button
                type="button"
                onclick={() => studio.resetPromptToDialectDefault()}
                class="text-brand-500 font-bold hover:underline"
              >
                {studio.isEnglish ? 'Reset Default' : 'استعادة الافتراضي'}
              </button>
            </div>
            <textarea
              id="s-prompt"
              value={studio.customPrompt}
              oninput={(e) => studio.setCustomPrompt(e.currentTarget.value)}
              rows="3"
              class="w-full rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border p-3 text-xs leading-relaxed text-slate-800 dark:text-slate-100 focus:outline-none focus:border-brand-500 select-text"
            ></textarea>
          </div>

          <div class="grid grid-cols-2 gap-3">
            <div>
              <label for="s-maxchars" class="block font-bold mb-1 text-slate-700 dark:text-slate-200">
                {studio.isEnglish ? 'Max Chars / Line (42)' : 'أقصى حروف للسطر (42)'}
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
                class="w-full rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border p-2 font-mono select-text"
              />
            </div>
            <div>
              <label for="s-maxdur" class="block font-bold mb-1 text-slate-700 dark:text-slate-200">
                {studio.isEnglish ? 'Max Cue Duration (5.0s)' : 'أقصى مدة للسطر (5.0 ث)'}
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
                class="w-full rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border p-2 font-mono select-text"
              />
            </div>
          </div>

          <label class="flex items-start gap-2.5 p-3 rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border cursor-pointer">
            <input
              type="checkbox"
              checked={studio.useRtlMark}
              onchange={(e) => {
                studio.useRtlMark = e.currentTarget.checked;
                studio.persistConfig();
              }}
              class="mt-0.5 rounded text-brand-600"
            />
            <div>
              <div class="font-bold text-slate-800 dark:text-slate-100">
                {studio.isEnglish ? 'Embed Unicode RLM (U+200F) on Export' : 'تضمين علامة اتجاه اليمين (RLM) عند التصدير'}
              </div>
              <div class="text-[11px] text-slate-400 mt-0.5">
                {studio.isEnglish
                  ? 'Prevents punctuation and mixed English/French words from jumping to the wrong side on YouTube.'
                  : 'يعالج تداخل الكلمات الفرنسية/الإنجليزية وعلامات الترقيم في مشغل يوتيوب.'}
              </div>
            </div>
          </label>
        {:else if activeTab === 'performance'}
          <div class="space-y-3">
            <div>
              <div class="flex items-center justify-between mb-1">
                <label for="s-threads" class="font-bold text-slate-700 dark:text-slate-200">
                  {studio.isEnglish ? 'Whisper CPU Threads' : 'عدد أنوية المعالج للتفريغ'}
                </label>
                <span dir="ltr" class="font-mono font-bold text-brand-500">
                  {studio.cpuThreads} / {studio.telemetry.logical_cores}
                </span>
              </div>
              <input
                id="s-threads"
                type="range"
                min="1"
                max={Math.max(4, studio.telemetry.logical_cores)}
                value={studio.cpuThreads}
                oninput={(e) => {
                  studio.cpuThreads = Number(e.currentTarget.value);
                  studio.persistConfig();
                }}
                class="w-full accent-brand-500 cursor-pointer"
              />
              <p class="text-[11px] text-slate-400 mt-1">
                {studio.isEnglish
                  ? `Recommended: ${studio.telemetry.physical_cores} physical cores for best AVX2 throughput without UI lag.`
                  : `الموصى به: ${studio.telemetry.physical_cores} أنوية فعلية لأفضل سرعة بدون تجميد الواجهة.`}
              </p>
            </div>

            <div class="relative" use:clickOutside={() => (unloadMenuOpen = false)}>
              <span class="block font-bold mb-1 text-slate-700 dark:text-slate-200">
                {studio.isEnglish ? 'Auto-Unload Whisper Model from RAM' : 'تفريغ النموذج تلقائياً من الرام عند الخمول'}
              </span>
              <button
                type="button"
                onclick={() => (unloadMenuOpen = !unloadMenuOpen)}
                class="w-full rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border hover:border-brand-500/60 px-3 py-2 font-bold text-slate-800 dark:text-slate-100 flex items-center justify-between text-start transition"
              >
                <span>{activeUnloadLabel}</span>
                <ChevronDown class="w-4 h-4 text-slate-400 shrink-0 transition-transform {unloadMenuOpen ? 'rotate-180' : ''}" />
              </button>

              {#if unloadMenuOpen}
                <div class="absolute inset-x-0 mt-1.5 rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl py-1 z-50">
                  {#each unloadOptions as opt (opt.value)}
                    <button
                      type="button"
                      onclick={() => {
                        studio.setAutoUnload(opt.value);
                        unloadMenuOpen = false;
                      }}
                      class="w-full px-3 py-2 text-start text-xs flex items-center justify-between transition {studio.autoUnloadMinutes === opt.value
                        ? 'bg-brand-500/15 text-brand-600 dark:text-brand-400 font-bold'
                        : 'text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
                    >
                      <span>{studio.isEnglish ? opt.en : opt.ar}</span>
                      {#if studio.autoUnloadMinutes === opt.value}
                        <Check class="w-3.5 h-3.5 text-brand-500 shrink-0" />
                      {/if}
                    </button>
                  {/each}
                </div>
              {/if}
            </div>

            <label class="flex items-start gap-2.5 p-3 rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border cursor-pointer">
              <input
                type="checkbox"
                checked={studio.useVad}
                onchange={(e) => {
                  studio.useVad = e.currentTarget.checked;
                  studio.persistConfig();
                }}
                class="mt-0.5 rounded text-brand-600"
              />
              <div>
                <div class="font-bold text-slate-800 dark:text-slate-100">
                  {studio.isEnglish ? 'Enable Native Silero VAD Silence Filter' : 'تفعيل فلتر الصمت Silero VAD'}
                </div>
                <div class="text-[11px] text-slate-400 mt-0.5">
                  {studio.isEnglish
                    ? 'Skips silent passages automatically (requires downloading the 1.8 MB Silero VAD file in Model Manager).'
                    : 'يتخطى الصمت تلقائياً ويمنع الهلوسة (يتطلب تنزيل ملف Silero VAD بحجم 1.8 MB من مدير النماذج).'}
                </div>
              </div>
            </label>
          </div>
        {:else}
          <div class="space-y-3">
            <label class="flex items-start gap-2.5 p-3 rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border cursor-pointer">
              <input
                type="checkbox"
                checked={studio.minimizeToTray}
                onchange={(e) => studio.setMinimizeToTraySetting(e.currentTarget.checked)}
                class="mt-0.5 rounded text-brand-600"
              />
              <div>
                <div class="font-bold text-slate-800 dark:text-slate-100">
                  {studio.isEnglish ? 'Minimize to system tray while transcribing' : 'التصغير إلى شريط النظام أثناء التفريغ'}
                </div>
                <div class="text-[11px] text-slate-400 mt-0.5">
                  {studio.isEnglish
                    ? 'Closing the window during an active transcription or batch queue hides it to the tray instead of aborting.'
                    : 'عند إغلاق النافذة أثناء التفريغ أو قائمة الدفعة، يتم إخفاؤها في شريط النظام بدلاً من إيقاف العمل.'}
                </div>
              </div>
            </label>

            <label class="flex items-start gap-2.5 p-3 rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border cursor-pointer">
              <input
                type="checkbox"
                checked={studio.notifyOnComplete}
                onchange={(e) => {
                  studio.notifyOnComplete = e.currentTarget.checked;
                  studio.persistConfig();
                }}
                class="mt-0.5 rounded text-brand-600"
              />
              <div>
                <div class="font-bold text-slate-800 dark:text-slate-100">
                  {studio.isEnglish ? 'Desktop notifications on completion' : 'إشعارات سطح المكتب عند الاكتمال'}
                </div>
                <div class="text-[11px] text-slate-400 mt-0.5">
                  {studio.isEnglish
                    ? 'Show an OS notification when a transcription or batch queue finishes.'
                    : 'إظهار إشعار نظام عند انتهاء التفريغ أو قائمة الدفعة.'}
                </div>
              </div>
            </label>

            <!-- Software Updates Section -->
            <div class="rounded-xl bg-slate-50 dark:bg-studio-bg border border-slate-200 dark:border-studio-border p-3.5 space-y-3">
              <div class="flex items-center justify-between gap-3 flex-wrap">
                <div>
                  <div class="font-bold text-slate-800 dark:text-slate-100 flex items-center gap-1.5">
                    <span>{studio.isEnglish ? 'App Updates' : 'تحديثات التطبيق'}</span>
                    <span dir="ltr" class="font-mono text-[11px] px-1.5 py-0.5 rounded bg-slate-200/80 dark:bg-studio-elevated text-slate-600 dark:text-slate-300">
                      v{studio.appVersion}
                    </span>
                  </div>
                  <div class="text-[11px] text-slate-400 mt-0.5">
                    {#if studio.availableUpdate}
                      <span class="text-emerald-600 dark:text-emerald-400 font-bold">
                        {studio.isEnglish
                          ? `Version v${studio.availableUpdate.version} is ready to install`
                          : `الإصدار v${studio.availableUpdate.version} جاهز للتثبيت`}
                      </span>
                    {:else if studio.updatePhase === 'checking'}
                      {studio.isEnglish ? 'Checking for updates...' : 'جارٍ التحقق من التحديثات...'}
                    {:else if studio.updatePhase === 'up-to-date'}
                      {studio.isEnglish ? 'You are on the latest version.' : 'أنت تستخدم أحدث إصدار.'}
                    {:else if studio.updatePhase === 'error' && studio.updateError}
                      <span class="text-red-500">{studio.updateError}</span>
                    {:else}
                      {studio.isEnglish
                        ? 'Check GitHub Releases for signed SubCraft updates.'
                        : 'التحقق من وجود إصدارات جديدة موقّعة على GitHub.'}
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
                    class="px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white font-bold flex items-center gap-1.5 transition shrink-0"
                  >
                    <ArrowUpCircle class="w-3.5 h-3.5" />
                    <span>{studio.isEnglish ? `Update to v${studio.availableUpdate.version}` : `التحديث إلى v${studio.availableUpdate.version}`}</span>
                  </button>
                {:else}
                  <button
                    type="button"
                    onclick={() => void studio.checkForUpdates({ silent: false })}
                    disabled={studio.updatePhase === 'checking' || studio.isUpdateBusy}
                    class="px-3 py-1.5 rounded-lg bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border hover:border-brand-500/60 text-slate-700 dark:text-slate-200 font-bold flex items-center gap-1.5 disabled:opacity-40 transition shrink-0"
                  >
                    <RefreshCw class="w-3.5 h-3.5 {studio.updatePhase === 'checking' ? 'animate-spin' : ''}" />
                    <span>{studio.isEnglish ? 'Check for Updates' : 'التحقق من التحديثات'}</span>
                  </button>
                {/if}
              </div>

              <label class="flex items-start gap-2.5 pt-2 border-t border-slate-200/70 dark:border-studio-border cursor-pointer">
                <input
                  type="checkbox"
                  checked={studio.autoCheckUpdates}
                  onchange={(e) => {
                    studio.autoCheckUpdates = e.currentTarget.checked;
                    studio.persistConfig();
                  }}
                  class="mt-0.5 rounded text-brand-600"
                />
                <div>
                  <div class="font-bold text-slate-800 dark:text-slate-100">
                    {studio.isEnglish
                      ? 'Automatically check for updates on launch'
                      : 'التحقق من التحديثات تلقائياً عند فتح التطبيق'}
                  </div>
                  <div class="text-[11px] text-slate-400 mt-0.5">
                    {studio.isEnglish
                      ? 'Silently checks GitHub Releases in the background; never downloads without your approval.'
                      : 'يتحقق بصمت من الإصدارات الجديدة ولا يقوم بتنزيل أي شيء بدون موافقتك.'}
                  </div>
                </div>
              </label>
            </div>
          </div>
        {/if}
      </div>

      <!-- Footer -->
      <div class="px-5 py-3 border-t border-slate-200 dark:border-studio-border bg-slate-50/60 dark:bg-studio-bg/60 flex items-center justify-between text-xs">
        <button
          type="button"
          onclick={() => studio.resetConfigToDefaults()}
          class="px-3 py-1.5 rounded-lg font-bold text-red-500 hover:bg-red-500/10 transition"
        >
          {studio.isEnglish ? 'Reset Defaults' : 'استعادة الافتراضي'}
        </button>
        <button
          type="button"
          onclick={() => (studio.showSettingsModal = false)}
          class="px-4 py-1.5 rounded-xl font-bold bg-brand-600 hover:bg-brand-500 text-white transition"
        >
          {studio.isEnglish ? 'Done' : 'تم'}
        </button>
      </div>
    </div>
  </div>
{/if}
