<script lang="ts">
  import {
    AlertTriangle,
    Check,
    Clock,
    Filter,
    Plus,
    Redo2,
    Replace,
    Save,
    Search,
    Sparkles,
    Undo2,
    Wrench,
    X,
  } from 'lucide-svelte';
  import { clickOutside } from '../../lib/actions';
  import { formatSeconds } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';

  let toolsOpen = $state(false);
  let findInput: HTMLInputElement | null = $state(null);

  $effect(() => {
    studio.findReplaceInputRef = findInput;
  });
</script>

<!-- MAIN EDITOR TOOLBAR WITH QC STRIP -->
<div class="h-11 shrink-0 border-b border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-chrome px-3 flex items-center justify-between gap-2 z-20">
  <!-- Start: Search + QC Pills + Auto-save -->
  <div class="flex items-center gap-2 min-w-0 flex-1">
    <div class="relative w-44 sm:w-56 shrink-0">
      <Search class="w-3.5 h-3.5 text-slate-400 absolute start-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
      <input
        type="text"
        value={studio.searchQuery}
        oninput={(e) => studio.setSearchQuery(e.currentTarget.value)}
        placeholder={studio.isEnglish ? 'Filter cues...' : 'بحث في الأسطر...'}
        class="w-full bg-slate-100 dark:bg-studio-panel border border-slate-200 dark:border-studio-border rounded-lg py-1 ps-8 pe-6 text-xs text-slate-800 dark:text-slate-100 focus:outline-none focus:border-brand-500 select-text"
      />
      {#if studio.searchQuery}
        <button
          type="button"
          onclick={() => studio.setSearchQuery('')}
          class="absolute end-1.5 top-1/2 -translate-y-1/2 text-slate-400 hover:text-slate-700 dark:hover:text-white p-0.5"
          aria-label="Clear search"
        >
          <X class="w-3.5 h-3.5" />
        </button>
      {/if}
    </div>

    <!-- Subtitle QC Status Strip -->
    {#if studio.cues.length > 0}
      <div class="hidden md:flex items-center gap-1.5">
        <button
          type="button"
          onclick={() => (studio.qcFilterOnly = !studio.qcFilterOnly)}
          class="px-2 py-1 rounded-lg text-[11px] font-bold border flex items-center gap-1.5 transition {studio.qcFilterOnly
            ? 'bg-amber-500 text-slate-950 border-amber-500'
            : studio.qcSummary.totalIssues > 0
              ? 'bg-amber-500/10 border-amber-500/30 text-amber-600 dark:text-amber-400 hover:bg-amber-500/20'
              : 'bg-emerald-500/10 border-emerald-500/25 text-emerald-600 dark:text-emerald-400'}"
          title={studio.isEnglish ? 'Toggle filter: show cues with QC warnings only' : 'تصفية: إظهار الأسطر التي بها ملاحظات جودة فقط'}
        >
          {#if studio.qcSummary.totalIssues > 0}
            <Filter class="w-3 h-3" />
            <span>
              {studio.isEnglish
                ? `${studio.qcSummary.totalIssues} QC Issue${studio.qcSummary.totalIssues === 1 ? '' : 's'}`
                : `${studio.qcSummary.totalIssues} ملاحظة جودة`}
            </span>
          {:else}
            <Check class="w-3 h-3" />
            <span>{studio.isEnglish ? 'QC Clean' : 'الجودة ممتازة'}</span>
          {/if}
        </button>

        {#if studio.qcSummary.overlapCount > 0}
          <button
            type="button"
            onclick={() => studio.autoFixOverlaps()}
            class="px-2 py-1 rounded-lg text-[11px] font-bold bg-red-500/10 hover:bg-red-500 text-red-500 hover:text-white border border-red-500/30 flex items-center gap-1 transition"
            title={studio.isEnglish ? 'Automatically resolve all overlapping timestamps' : 'إصلاح جميع التداخلات الزمنية بنقرة واحدة'}
          >
            <Wrench class="w-3 h-3" />
            <span>
              {studio.isEnglish
                ? `Fix ${studio.qcSummary.overlapCount} Overlap${studio.qcSummary.overlapCount === 1 ? '' : 's'}`
                : `إصلاح ${studio.qcSummary.overlapCount} تداخل`}
            </span>
          </button>
        {/if}

        {#if studio.qcSummary.tooFastCount > 0}
          <span
            dir="ltr"
            class="hidden xl:inline-flex items-center gap-1 px-1.5 py-0.5 rounded-md bg-slate-100 dark:bg-studio-panel border border-slate-200 dark:border-studio-border text-[10px] font-mono text-amber-500"
            title={studio.isEnglish ? 'Cues faster than 20 chars/sec' : 'أسطر أسرع من 20 حرف/ثانية'}
          >
            <AlertTriangle class="w-3 h-3" />
            {studio.qcSummary.tooFastCount} CPS
          </span>
        {/if}
      </div>
    {/if}

    <!-- Live Auto-Save Status -->
    <div class="hidden xl:flex items-center gap-1 text-[11px] shrink-0">
      {#if studio.autoSaveFlash}
        <span class="text-brand-500 font-bold flex items-center gap-1">
          <Save class="w-3 h-3" />
          <span>{studio.isEnglish ? 'Saving' : 'حفظ...'}</span>
        </span>
      {:else if studio.activeProject}
        <span class="text-emerald-500/90 font-bold flex items-center gap-1">
          <Sparkles class="w-3 h-3" />
          <span>{studio.isEnglish ? 'SQLite synced' : 'محفوظ تلقائياً'}</span>
        </span>
      {/if}
    </div>
  </div>

  <!-- End: Undo/Redo, Timing Tools, Find & Replace, Add Cue -->
  <div class="flex items-center gap-1.5 shrink-0">
    <div class="inline-flex rounded-lg border border-slate-200 dark:border-studio-border bg-slate-100 dark:bg-studio-bg p-0.5">
      <button
        type="button"
        onclick={() => studio.undo()}
        disabled={!studio.canUndo}
        class="p-1 rounded-md text-slate-600 dark:text-slate-300 hover:bg-white dark:hover:bg-studio-elevated disabled:opacity-30 transition"
        title={studio.isEnglish ? 'Undo (Ctrl+Z)' : 'تراجع (Ctrl+Z)'}
        aria-label="Undo"
      >
        <Undo2 class="w-3.5 h-3.5" />
      </button>
      <button
        type="button"
        onclick={() => studio.redo()}
        disabled={!studio.canRedo}
        class="p-1 rounded-md text-slate-600 dark:text-slate-300 hover:bg-white dark:hover:bg-studio-elevated disabled:opacity-30 transition"
        title={studio.isEnglish ? 'Redo (Ctrl+Y)' : 'إعادة (Ctrl+Y)'}
        aria-label="Redo"
      >
        <Redo2 class="w-3.5 h-3.5" />
      </button>
    </div>

    <!-- Timing Tools Popover -->
    <div class="relative" use:clickOutside={() => (toolsOpen = false)}>
      <button
        type="button"
        onclick={() => (toolsOpen = !toolsOpen)}
        class="px-2.5 py-1 rounded-lg text-xs font-bold border border-slate-200 dark:border-studio-border bg-slate-100 dark:bg-studio-panel hover:bg-slate-200 dark:hover:bg-studio-elevated text-slate-700 dark:text-slate-200 flex items-center gap-1.5 transition"
      >
        <Clock class="w-3.5 h-3.5 text-brand-500" />
        <span class="hidden sm:inline">{studio.isEnglish ? 'Timing' : 'التوقيت'}</span>
      </button>

      {#if toolsOpen}
        <div class="absolute end-0 mt-1.5 w-72 rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl p-2.5 z-50 text-xs space-y-2.5">
          <div>
            <div class="text-[11px] font-bold text-slate-400 uppercase mb-1.5">
              {studio.isEnglish ? 'Shift All Cues' : 'إزاحة جميع الأسطر'}
            </div>
            <div dir="ltr" class="grid grid-cols-4 gap-1">
              {#each [-0.5, -0.1, 0.1, 0.5] as d (d)}
                <button
                  type="button"
                  onclick={() => studio.shiftAllCues(d)}
                  class="py-1 rounded-lg bg-slate-100 dark:bg-studio-elevated hover:bg-brand-600 hover:text-white font-mono text-xs transition"
                >
                  {d > 0 ? `+${d}s` : `${d}s`}
                </button>
              {/each}
            </div>
          </div>

          <div class="border-t border-slate-200 dark:border-studio-border pt-2 space-y-2">
            <div class="text-[11px] font-bold text-slate-400 uppercase">
              {studio.isEnglish ? 'Shift Range (#from → #to)' : 'إزاحة نطاق محدد (من ← إلى)'}
            </div>
            <div dir="ltr" class="flex items-center gap-1">
              <input
                type="number"
                min="1"
                bind:value={studio.rangeFrom}
                placeholder="from"
                class="w-16 px-1.5 py-1 rounded-lg bg-slate-100 dark:bg-studio-bg border border-slate-200 dark:border-studio-border font-mono text-xs text-center focus:outline-none focus:border-brand-500 select-text"
              />
              <button
                type="button"
                onclick={() => studio.fillRangeFromSelection('from')}
                class="px-1.5 py-1 rounded-lg bg-slate-100 dark:bg-studio-elevated hover:bg-brand-600 hover:text-white font-mono text-xs"
                title="Use selected cue"
              >
                ⇤
              </button>
              <span class="text-slate-400">→</span>
              <button
                type="button"
                onclick={() => studio.fillRangeFromSelection('to')}
                class="px-1.5 py-1 rounded-lg bg-slate-100 dark:bg-studio-elevated hover:bg-brand-600 hover:text-white font-mono text-xs"
                title="Use selected cue"
              >
                ⇥
              </button>
              <input
                type="number"
                min="1"
                bind:value={studio.rangeTo}
                placeholder="to"
                class="w-16 px-1.5 py-1 rounded-lg bg-slate-100 dark:bg-studio-bg border border-slate-200 dark:border-studio-border font-mono text-xs text-center focus:outline-none focus:border-brand-500 select-text"
              />
            </div>

            <input
              type="text"
              dir="ltr"
              bind:value={studio.rangeDelta}
              placeholder="e.g. 500ms or -0.5s"
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  studio.applyRangeShift();
                }
              }}
              class="w-full px-2 py-1 rounded-lg bg-slate-100 dark:bg-studio-bg border border-slate-200 dark:border-studio-border font-mono text-xs text-center focus:outline-none focus:border-brand-500 select-text"
            />

            <div dir="ltr" class="grid grid-cols-4 gap-1">
              {#each ['-0.5', '0.5', '-100ms', '100ms'] as preset (preset)}
                <button
                  type="button"
                  onclick={() => (studio.rangeDelta = preset)}
                  class="py-1 rounded-md bg-slate-100 dark:bg-studio-elevated hover:bg-brand-600 hover:text-white font-mono text-[11px] transition"
                >
                  {preset.endsWith('ms') ? preset : (preset.startsWith('-') ? preset : '+' + preset) + 's'}
                </button>
              {/each}
            </div>

            {#if studio.rangeShiftMsg}
              <div class="text-[11px] font-bold text-emerald-500">{studio.rangeShiftMsg}</div>
            {:else if studio.rangeShiftPreview.ready}
              {@const p = studio.rangeShiftPreview}
              <div class="text-[11px] space-y-0.5 text-slate-400">
                <div dir="ltr" class="font-mono text-slate-300">
                  #{p.bounds.from}–#{p.bounds.to} ({p.delta > 0 ? '+' : ''}{p.delta.toFixed(3)}s)
                </div>
                <div dir="ltr" class="font-mono">
                  {formatSeconds(p.before)} → {formatSeconds(p.after)}
                </div>
                {#if p.overlap}
                  <div class="text-amber-500 font-bold">
                    {studio.isEnglish ? 'May overlap neighbor cues' : 'قد يتداخل مع الأسطر المجاورة'}
                  </div>
                {/if}
              </div>
            {/if}

            <button
              type="button"
              onclick={() => studio.applyRangeShift()}
              disabled={!studio.rangeShiftPreview.ready}
              class="w-full py-1.5 rounded-lg bg-brand-600 hover:bg-brand-500 disabled:opacity-40 text-white font-bold text-xs transition"
            >
              {studio.isEnglish ? 'Apply Range Shift' : 'تطبيق على النطاق'}
            </button>
          </div>
        </div>
      {/if}
    </div>

    <!-- Find & Replace Toggle -->
    <button
      type="button"
      onclick={() => studio.toggleFindReplace()}
      class="px-2.5 py-1 rounded-lg text-xs font-bold border flex items-center gap-1.5 transition {studio.findReplaceOpen
        ? 'bg-brand-600 border-brand-600 text-white'
        : 'bg-slate-100 dark:bg-studio-panel hover:bg-slate-200 dark:hover:bg-studio-elevated text-slate-700 dark:text-slate-200 border-slate-200 dark:border-studio-border'}"
      title={studio.isEnglish ? 'Find & Replace (Ctrl+F)' : 'بحث واستبدال (Ctrl+F)'}
    >
      <Replace class="w-3.5 h-3.5" />
      <span class="hidden sm:inline">{studio.isEnglish ? 'Replace' : 'استبدال'}</span>
    </button>

    <!-- Add New Cue -->
    <button
      type="button"
      onclick={() => studio.addNewCueAtEnd()}
      class="px-2.5 py-1 rounded-lg text-xs font-bold bg-brand-500/12 hover:bg-brand-500/20 text-brand-600 dark:text-brand-400 border border-brand-500/25 flex items-center gap-1 transition"
    >
      <Plus class="w-3.5 h-3.5" />
      <span>{studio.isEnglish ? 'Cue' : 'سطر'}</span>
    </button>
  </div>
</div>

<!-- FIND & REPLACE INLINE BAR -->
{#if studio.findReplaceOpen}
  <div class="shrink-0 border-b border-studio-light-border dark:border-studio-border bg-slate-50/90 dark:bg-studio-panel px-3 py-2 z-10">
    <div class="max-w-5xl mx-auto flex flex-wrap items-center gap-2 text-xs">
      <input
        bind:this={findInput}
        type="text"
        value={studio.findText}
        oninput={(e) => studio.setFindText(e.currentTarget.value)}
        dir="auto"
        placeholder={studio.isEnglish ? 'Find...' : 'البحث عن...'}
        class="w-44 bg-white dark:bg-studio-bg border border-slate-200 dark:border-studio-border rounded-lg px-2.5 py-1 text-xs focus:outline-none focus:border-brand-500 select-text"
      />
      <input
        type="text"
        bind:value={studio.replaceText}
        dir="auto"
        placeholder={studio.isEnglish ? 'Replace with...' : 'استبدال بـ...'}
        class="w-44 bg-white dark:bg-studio-bg border border-slate-200 dark:border-studio-border rounded-lg px-2.5 py-1 text-xs focus:outline-none focus:border-brand-500 select-text"
      />

      <label class="flex items-center gap-1 text-slate-600 dark:text-slate-300 cursor-pointer">
        <input type="checkbox" bind:checked={studio.findCaseSensitive} class="rounded text-brand-600" />
        <span dir="ltr" class="font-mono font-bold">Aa</span>
      </label>

      <label class="flex items-center gap-1 text-slate-600 dark:text-slate-300 cursor-pointer">
        <input type="checkbox" bind:checked={studio.findWholeWord} class="rounded text-brand-600" />
        <span>{studio.isEnglish ? 'Whole word' : 'كلمة كاملة'}</span>
      </label>

      {#if studio.findText}
        <span class="px-2 py-0.5 rounded-md font-bold {studio.findReplaceStats.matches > 0 ? 'bg-brand-500/15 text-brand-500' : 'text-slate-400'}">
          {studio.findReplaceStats.label}
        </span>
      {/if}

      <div class="flex items-center gap-1.5 ms-auto">
        <button
          type="button"
          onclick={() => studio.showFindMatches()}
          disabled={!studio.findText}
          class="px-2.5 py-1 rounded-lg font-bold bg-white dark:bg-studio-elevated border border-slate-200 dark:border-studio-border-strong disabled:opacity-40 transition"
        >
          {studio.isEnglish ? 'Filter' : 'تصفية'}
        </button>
        <button
          type="button"
          onclick={() => studio.replaceAllMatches()}
          disabled={studio.findReplaceStats.matches === 0}
          class="px-2.5 py-1 rounded-lg font-bold bg-brand-600 hover:bg-brand-500 text-white disabled:opacity-40 transition"
        >
          {studio.isEnglish ? 'Replace All' : 'استبدال الكل'}
        </button>
        <button
          type="button"
          onclick={() => studio.closeFindReplace()}
          class="p-1 rounded-lg text-slate-400 hover:text-red-500 transition"
          aria-label="Close find and replace"
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      {#if studio.replaceFlashMsg}
        <span class="w-full text-[11px] font-bold text-emerald-500">{studio.replaceFlashMsg}</span>
      {/if}
    </div>
  </div>
{/if}
