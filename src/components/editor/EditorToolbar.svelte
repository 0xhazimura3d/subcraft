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
<div class="h-12 shrink-0 border-b border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-chrome px-4 flex items-center justify-between gap-3 z-20">
  <!-- Start: Search + QC + Sync Status -->
  <div class="flex items-center gap-2 min-w-0 flex-1">
    <div class="relative w-44 sm:w-56 shrink-0">
      <Search class="w-4 h-4 text-ink-light-muted dark:text-ink-muted absolute start-3 top-1/2 -translate-y-1/2 pointer-events-none" strokeWidth={1.5} />
      <input
        type="text"
        value={studio.searchQuery}
        oninput={(e) => studio.setSearchQuery(e.currentTarget.value)}
        placeholder={studio.isEnglish ? 'Filter cues' : 'تصفية الأسطر'}
        class="w-full h-8 bg-studio-light-bg dark:bg-studio-panel border border-studio-light-border dark:border-studio-border rounded-lg ps-9 pe-7 text-[13px] text-ink-light dark:text-ink placeholder:text-ink-light-muted dark:placeholder:text-ink-muted focus:outline-none focus:border-brand-500 select-text"
      />
      {#if studio.searchQuery}
        <button
          type="button"
          onclick={() => studio.setSearchQuery('')}
          class="absolute end-1.5 top-1/2 -translate-y-1/2 text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink p-0.5"
          aria-label="Clear search"
        >
          <X class="w-4 h-4" strokeWidth={1.5} />
        </button>
      {/if}
    </div>

    <!-- Subtitle QC Status Strip -->
    {#if studio.cues.length > 0}
      <div class="hidden md:flex items-center gap-2">
        <button
          type="button"
          onclick={() => (studio.qcFilterOnly = !studio.qcFilterOnly)}
          class="h-8 px-2.5 rounded-lg text-xs font-medium border flex items-center gap-1.5 transition-colors duration-150 {studio.qcFilterOnly
            ? 'border-warn dark:border-warn-dark bg-warn/15 dark:bg-warn-dark/15 text-warn dark:text-warn-dark'
            : studio.qcSummary.totalIssues > 0
              ? 'border-warn/35 dark:border-warn-dark/35 bg-warn/8 dark:bg-warn-dark/8 text-warn dark:text-warn-dark hover:bg-warn/15'
              : 'border-brand-600/25 dark:border-brand-500/25 bg-brand-500/8 text-brand-700 dark:text-brand-400 hover:bg-brand-500/14'}"
          title={studio.isEnglish ? 'Show only cues with QC warnings' : 'إظهار الأسطر التي بها ملاحظات جودة فقط'}
        >
          {#if studio.qcSummary.totalIssues > 0}
            <Filter class="w-4 h-4" strokeWidth={1.5} />
            <span class="tabular-nums">
              {studio.isEnglish
                ? `${studio.qcSummary.totalIssues} QC`
                : `${studio.qcSummary.totalIssues} ملاحظة جودة`}
            </span>
          {:else}
            <Check class="w-4 h-4 text-ok dark:text-ok-dark" strokeWidth={1.5} />
            <span>{studio.isEnglish ? 'QC clean' : 'الجودة سليمة'}</span>
          {/if}
        </button>

        {#if studio.qcSummary.overlapCount > 0}
          <button
            type="button"
            onclick={() => studio.autoFixOverlaps()}
            class="h-8 px-2.5 rounded-lg text-xs font-medium bg-err/10 dark:bg-err-dark/15 hover:bg-err dark:hover:bg-err-dark text-err dark:text-err-dark hover:text-white border border-err/30 dark:border-err-dark/30 flex items-center gap-1.5 transition-colors duration-150"
            title={studio.isEnglish ? 'Resolve overlapping timestamps' : 'إصلاح التداخلات الزمنية'}
          >
            <Wrench class="w-4 h-4" strokeWidth={1.5} />
            <span class="tabular-nums">
              {studio.isEnglish
                ? `Fix ${studio.qcSummary.overlapCount} overlaps`
                : `إصلاح ${studio.qcSummary.overlapCount} تداخل`}
            </span>
          </button>
        {/if}

        {#if studio.qcSummary.tooFastCount > 0}
          <bdi
            dir="ltr"
            class="hidden xl:inline-flex items-center gap-1.5 px-2 h-8 rounded-lg bg-warn/8 dark:bg-warn-dark/10 border border-warn/30 dark:border-warn-dark/30 text-xs font-mono tabular-nums text-warn dark:text-warn-dark"
            title={studio.isEnglish ? 'Cues faster than 20 chars/sec' : 'أسطر أسرع من 20 حرفاً في الثانية'}
          >
            <AlertTriangle class="w-4 h-4" strokeWidth={1.5} />
            {studio.qcSummary.tooFastCount} CPS
          </bdi>
        {/if}
      </div>
    {/if}

    <!-- Quiet Sync Status -->
    <div class="hidden xl:flex items-center gap-1.5 text-xs shrink-0 text-ink-light-muted dark:text-ink-muted">
      {#if studio.autoSaveFlash}
        <Save class="w-4 h-4 text-brand-600 dark:text-brand-400" strokeWidth={1.5} />
        <span class="text-brand-700 dark:text-brand-400">{studio.isEnglish ? 'Saving' : 'حفظ'}</span>
      {:else if studio.activeProject}
        <span class="w-1.5 h-1.5 rounded-full bg-ok dark:bg-ok-dark"></span>
        <span>{studio.isEnglish ? 'Saved' : 'محفوظ'}</span>
      {/if}
    </div>
  </div>

  <!-- End: Undo/Redo, Timing Tools, Find & Replace, Add Cue -->
  <div class="flex items-center gap-2 shrink-0">
    <div class="inline-flex rounded-lg border border-studio-light-border dark:border-studio-border bg-studio-light-panel dark:bg-studio-bg p-0.5">
      <button
        type="button"
        onclick={() => studio.undo()}
        disabled={!studio.canUndo}
        class="h-7 w-7 rounded-md flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-chrome dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink disabled:opacity-30 transition-colors duration-150"
        title={studio.isEnglish ? 'Undo (Ctrl+Z)' : 'تراجع (Ctrl+Z)'}
        aria-label="Undo"
      >
        <Undo2 class="w-4 h-4 icon-directional" strokeWidth={1.5} />
      </button>
      <button
        type="button"
        onclick={() => studio.redo()}
        disabled={!studio.canRedo}
        class="h-7 w-7 rounded-md flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-chrome dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink disabled:opacity-30 transition-colors duration-150"
        title={studio.isEnglish ? 'Redo (Ctrl+Y)' : 'إعادة (Ctrl+Y)'}
        aria-label="Redo"
      >
        <Redo2 class="w-4 h-4 icon-directional" strokeWidth={1.5} />
      </button>
    </div>

    <!-- Timing Tools Popover -->
    <div class="relative" use:clickOutside={() => (toolsOpen = false)}>
      <button
        type="button"
        onclick={() => (toolsOpen = !toolsOpen)}
        class="btn-secondary h-8 px-3 rounded-lg text-[13px] font-medium flex items-center gap-2"
      >
        <Clock class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
        <span class="hidden sm:inline">{studio.isEnglish ? 'Timing' : 'التوقيت'}</span>
      </button>

      {#if toolsOpen}
        <div class="studio-popover absolute end-0 mt-2 w-72 rounded-xl p-3 z-50 text-[13px] space-y-3">
          <div class="space-y-2">
            <div class="text-xs font-medium text-ink-light-muted dark:text-ink-muted">
              {studio.isEnglish ? 'Shift all cues' : 'إزاحة جميع الأسطر'}
            </div>
            <div dir="ltr" class="grid grid-cols-4 gap-1">
              {#each [-0.5, -0.1, 0.1, 0.5] as d (d)}
                <button
                  type="button"
                  onclick={() => studio.shiftAllCues(d)}
                  class="btn-secondary h-8 rounded-lg font-mono text-xs tabular-nums"
                >
                  {d > 0 ? `+${d}s` : `${d}s`}
                </button>
              {/each}
            </div>
          </div>

          <div class="border-t border-studio-light-border dark:border-studio-border pt-3 space-y-2">
            <div class="text-xs font-medium text-ink-light-muted dark:text-ink-muted">
              {studio.isEnglish ? 'Shift range' : 'إزاحة نطاق محدد'}
            </div>
            <div dir="ltr" class="flex items-center gap-1">
              <input
                type="number"
                min="1"
                bind:value={studio.rangeFrom}
                placeholder="from"
                class="w-16 h-8 px-2 rounded-lg bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border font-mono text-xs tabular-nums text-center text-ink-light dark:text-ink focus:outline-none focus:border-brand-500 select-text"
              />
              <button
                type="button"
                onclick={() => studio.fillRangeFromSelection('from')}
                class="btn-secondary h-8 px-2 rounded-lg font-mono text-xs"
                title={studio.isEnglish ? 'Use selected cue' : 'استخدام السطر المحدد'}
              >
                In
              </button>
              <span class="text-ink-light-muted dark:text-ink-muted">–</span>
              <button
                type="button"
                onclick={() => studio.fillRangeFromSelection('to')}
                class="btn-secondary h-8 px-2 rounded-lg font-mono text-xs"
                title={studio.isEnglish ? 'Use selected cue' : 'استخدام السطر المحدد'}
              >
                Out
              </button>
              <input
                type="number"
                min="1"
                bind:value={studio.rangeTo}
                placeholder="to"
                class="w-16 h-8 px-2 rounded-lg bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border font-mono text-xs tabular-nums text-center text-ink-light dark:text-ink focus:outline-none focus:border-brand-500 select-text"
              />
            </div>

            <input
              type="text"
              dir="ltr"
              bind:value={studio.rangeDelta}
              placeholder="500ms or -0.5s"
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  studio.applyRangeShift();
                }
              }}
              class="w-full h-8 px-2 rounded-lg bg-studio-light-bg dark:bg-studio-bg border border-studio-light-border dark:border-studio-border font-mono text-xs tabular-nums text-center text-ink-light dark:text-ink focus:outline-none focus:border-brand-500 select-text"
            />

            <div dir="ltr" class="grid grid-cols-4 gap-1">
              {#each ['-0.5', '0.5', '-100ms', '100ms'] as preset (preset)}
                <button
                  type="button"
                  onclick={() => (studio.rangeDelta = preset)}
                  class="btn-secondary h-7 rounded-md font-mono text-xs tabular-nums"
                >
                  {preset.endsWith('ms') ? preset : (preset.startsWith('-') ? preset : '+' + preset) + 's'}
                </button>
              {/each}
            </div>

            {#if studio.rangeShiftMsg}
              <div class="text-xs font-medium text-ok dark:text-ok-dark">{studio.rangeShiftMsg}</div>
            {:else if studio.rangeShiftPreview.ready}
              {@const p = studio.rangeShiftPreview}
              <div class="text-xs space-y-1 text-ink-light-muted dark:text-ink-muted">
                <div dir="ltr" class="font-mono tabular-nums text-ink-light-secondary dark:text-ink-secondary">
                  #{p.bounds.from}–#{p.bounds.to} ({p.delta > 0 ? '+' : ''}{p.delta.toFixed(3)}s)
                </div>
                <div dir="ltr" class="font-mono tabular-nums">
                  {formatSeconds(p.before)} → {formatSeconds(p.after)}
                </div>
                {#if p.overlap}
                  <div class="text-warn dark:text-warn-dark font-medium">
                    {studio.isEnglish ? 'May overlap adjacent cues' : 'قد يتداخل مع الأسطر المجاورة'}
                  </div>
                {/if}
              </div>
            {/if}

            <button
              type="button"
              onclick={() => studio.applyRangeShift()}
              disabled={!studio.rangeShiftPreview.ready}
              class="btn-primary w-full h-8 rounded-lg font-medium text-xs disabled:opacity-40"
            >
              {studio.isEnglish ? 'Apply range shift' : 'تطبيق على النطاق'}
            </button>
          </div>
        </div>
      {/if}
    </div>

    <!-- Find & Replace Toggle -->
    <button
      type="button"
      onclick={() => studio.toggleFindReplace()}
      class="h-8 px-3 rounded-lg text-[13px] font-medium border flex items-center gap-2 transition-colors duration-150 {studio.findReplaceOpen
        ? 'studio-active-surface border-brand-600/50 dark:border-brand-500/50 text-ink-light dark:text-ink'
        : 'border-studio-light-border dark:border-studio-border text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
      title={studio.isEnglish ? 'Find and replace (Ctrl+F)' : 'بحث واستبدال (Ctrl+F)'}
    >
      <Replace class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
      <span class="hidden sm:inline">{studio.isEnglish ? 'Replace' : 'استبدال'}</span>
    </button>

    <!-- Add New Cue -->
    <button
      type="button"
      onclick={() => studio.addNewCueAtEnd()}
      class="btn-secondary h-8 px-3 rounded-lg text-[13px] font-medium flex items-center gap-1.5"
    >
      <Plus class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
      <span>{studio.isEnglish ? 'Cue' : 'سطر'}</span>
    </button>
  </div>
</div>

<!-- FIND & REPLACE INLINE BAR -->
{#if studio.findReplaceOpen}
  <div class="shrink-0 border-b border-studio-light-border dark:border-studio-border bg-studio-light-panel dark:bg-studio-panel px-4 py-2 z-10">
    <div class="max-w-5xl mx-auto flex flex-wrap items-center gap-2 text-[13px]">
      <input
        bind:this={findInput}
        type="text"
        value={studio.findText}
        oninput={(e) => studio.setFindText(e.currentTarget.value)}
        dir={studio.findText.trim() ? 'auto' : studio.isEnglish ? 'ltr' : 'rtl'}
        placeholder={studio.isEnglish ? 'Find' : 'بحث'}
        class="w-44 h-8 bg-studio-light-chrome dark:bg-studio-bg border border-studio-light-border dark:border-studio-border rounded-lg px-3 text-[13px] text-ink-light dark:text-ink focus:outline-none focus:border-brand-500 select-text"
      />
      <input
        type="text"
        bind:value={studio.replaceText}
        dir={studio.replaceText.trim() ? 'auto' : studio.isEnglish ? 'ltr' : 'rtl'}
        placeholder={studio.isEnglish ? 'Replace with' : 'استبدال بـ'}
        class="w-44 h-8 bg-studio-light-chrome dark:bg-studio-bg border border-studio-light-border dark:border-studio-border rounded-lg px-3 text-[13px] text-ink-light dark:text-ink focus:outline-none focus:border-brand-500 select-text"
      />

      <label class="flex items-center gap-1.5 text-xs text-ink-light-secondary dark:text-ink-secondary cursor-pointer">
        <input type="checkbox" bind:checked={studio.findCaseSensitive} class="rounded" />
        <bdi dir="ltr" class="font-mono font-medium">Aa</bdi>
      </label>

      <label class="flex items-center gap-1.5 text-xs text-ink-light-secondary dark:text-ink-secondary cursor-pointer">
        <input type="checkbox" bind:checked={studio.findWholeWord} class="rounded" />
        <span>{studio.isEnglish ? 'Whole word' : 'كلمة كاملة'}</span>
      </label>

      {#if studio.findText}
        <span class="text-xs font-mono tabular-nums {studio.findReplaceStats.matches > 0 ? 'text-brand-700 dark:text-brand-400 font-medium' : 'text-ink-light-muted dark:text-ink-muted'}">
          {studio.findReplaceStats.label}
        </span>
      {/if}

      <div class="flex items-center gap-2 ms-auto">
        <button
          type="button"
          onclick={() => studio.showFindMatches()}
          disabled={!studio.findText}
          class="btn-secondary h-8 px-3 rounded-lg text-xs font-medium disabled:opacity-40"
        >
          {studio.isEnglish ? 'Filter' : 'تصفية'}
        </button>
        <button
          type="button"
          onclick={() => studio.replaceAllMatches()}
          disabled={studio.findReplaceStats.matches === 0}
          class="btn-primary h-8 px-3 rounded-lg text-xs font-medium disabled:opacity-40"
        >
          {studio.isEnglish ? 'Replace all' : 'استبدال الكل'}
        </button>
        <button
          type="button"
          onclick={() => studio.closeFindReplace()}
          class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink transition-colors duration-150"
          aria-label="Close find and replace"
        >
          <X class="w-4 h-4" strokeWidth={1.5} />
        </button>
      </div>

      {#if studio.replaceFlashMsg}
        <span class="w-full text-xs font-medium text-ok dark:text-ok-dark">{studio.replaceFlashMsg}</span>
      {/if}
    </div>
  </div>
{/if}
