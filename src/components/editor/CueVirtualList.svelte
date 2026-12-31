<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { studio } from '../../lib/studio.svelte';
  import { createVirtualList } from '../../lib/virtualizer.svelte';
  import CueCard from './CueCard.svelte';

  let scrollEl: HTMLDivElement | null = $state(null);
  let lastHandledScrollToken = 0;

  const virtualizer = createVirtualList({
    getCount: () => studio.filteredIndices.length,
    getScrollElement: () => scrollEl,
    estimateSize: () => 124,
    getItemKey: (index) => {
      const cueIdx = studio.filteredIndices[index];
      return studio.cues[cueIdx]?.uid ?? index;
    },
    overscan: 8,
    gap: 8,
  });

  onMount(() => {
    return virtualizer.mount();
  });

  $effect(() => {
    const indices = studio.filteredIndices;
    const _len = indices.length;
    const _first = indices[0];
    const _last = indices[_len - 1];
    void _first;
    void _last;
    untrack(() => {
      const beforeTop = scrollEl?.scrollTop ?? 0;
      virtualizer.syncOptions();
      studio.trace('List', 'syncOptions', {
        count: _len,
        scrollTopBefore: Math.round(beforeTop),
        scrollTopAfter: Math.round(scrollEl?.scrollTop ?? 0),
      });
    });
  });

  $effect(() => {
    const req = studio.scrollRequest;
    if (!req || req.token === lastHandledScrollToken) return;
    lastHandledScrollToken = req.token;
    untrack(() => {
      studio.trace('List', 'scrollToIndex', {
        index: req.index,
        token: req.token,
        scrollTopBefore: Math.round(scrollEl?.scrollTop ?? 0),
      });
      virtualizer.scrollToIndex(req.index, { align: 'auto', behavior: 'auto' });
    });
  });

  function measureRow(node: HTMLElement) {
    virtualizer.measureElement(node);
    return {
      update() {
        virtualizer.measureElement(node);
      },
    };
  }
</script>

<div bind:this={scrollEl} class="flex-1 overflow-y-auto px-4 py-4">
  {#if studio.filteredIndices.length === 0}
    <div class="max-w-4xl mx-auto py-16 text-center text-[13px] text-ink-light-muted dark:text-ink-muted space-y-2">
      <div>
        {studio.qcFilterOnly
          ? studio.isEnglish
            ? 'No cues with QC warnings'
            : 'لا توجد أسطر بها ملاحظات جودة'
          : studio.isEnglish
            ? 'No cues match this filter'
            : 'لا توجد أسطر مطابقة للتصفية'}
      </div>
      {#if studio.qcFilterOnly || studio.searchQuery}
        <button
          type="button"
          onclick={() => {
            studio.qcFilterOnly = false;
            studio.setSearchQuery('');
          }}
          class="text-brand-700 dark:text-brand-400 font-medium hover:underline"
        >
          {studio.isEnglish ? 'Clear filters' : 'إلغاء التصفية'}
        </button>
      {/if}
    </div>
  {:else}
    <div class="max-w-5xl mx-auto relative w-full" style="height: {virtualizer.totalSize}px;">
      {#each virtualizer.items as vItem (vItem.key)}
        {@const cueIdx = studio.filteredIndices[vItem.index]}
        {@const cue = studio.cues[cueIdx]}
        {#if cue}
          <div
            data-index={vItem.index}
            use:measureRow
            class="absolute top-0 start-0 end-0 will-change-transform [contain:layout_style]"
            style="transform: translateY({vItem.start}px);"
          >
            <CueCard
              {cue}
              nextCue={studio.cues[cueIdx + 1]}
              contentRev={studio.cuesContentRev}
              isSelected={studio.selectedUid === cue.uid}
              isActivePlayback={studio.activeUid === cue.uid && studio.isPlaying}
              canSplitAtPlayhead={studio.splitableCueUid === cue.uid}
              isEnglish={studio.isEnglish}
              maxChars={studio.maxChars}
            />
          </div>
        {/if}
      {/each}
    </div>
  {/if}
</div>
