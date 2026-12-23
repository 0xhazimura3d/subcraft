import {
  Virtualizer,
  elementScroll,
  observeElementOffset,
  observeElementRect,
  type VirtualItem,
  type VirtualizerOptions,
} from '@tanstack/virtual-core';

export interface SvelteVirtualizerConfig {
  getCount: () => number;
  getScrollElement: () => HTMLElement | null;
  estimateSize: (index: number) => number;
  getItemKey?: (index: number) => string | number;
  overscan?: number;
  gap?: number;
}

function virtualItemsEqual(a: readonly VirtualItem[], b: readonly VirtualItem[]): boolean {
  if (a === b) return true;
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) {
    if (a[i].key !== b[i].key || a[i].index !== b[i].index || a[i].start !== b[i].start) {
      return false;
    }
  }
  return true;
}

/**
 * Minimal Svelte 5 runes wrapper around @tanstack/virtual-core.
 * Zero Svelte 4 store/compatibility overhead; updates only when virtual range or total size changes.
 */
export function createVirtualList(config: SvelteVirtualizerConfig) {
  let virtualItems = $state.raw<VirtualItem[]>([]);
  let totalSize = $state(0);
  let cleanup: (() => void) | undefined;

  function applyUpdate(inst: Virtualizer<HTMLElement, HTMLElement>) {
    const nextItems = inst.getVirtualItems();
    if (!virtualItemsEqual(virtualItems, nextItems)) {
      virtualItems = nextItems;
    }
    const nextTotal = inst.getTotalSize();
    if (nextTotal !== totalSize) {
      totalSize = nextTotal;
    }
  }

  const baseOptions = (): VirtualizerOptions<HTMLElement, HTMLElement> => ({
    count: config.getCount(),
    getScrollElement: config.getScrollElement,
    estimateSize: config.estimateSize,
    getItemKey: config.getItemKey,
    overscan: config.overscan ?? 8,
    gap: config.gap ?? 10,
    scrollToFn: elementScroll,
    observeElementRect,
    observeElementOffset,
    onChange: (inst) => {
      applyUpdate(inst);
    },
  });

  const instance = new Virtualizer<HTMLElement, HTMLElement>(baseOptions());

  function syncOptions() {
    instance.setOptions(baseOptions());
    instance._willUpdate();
    applyUpdate(instance);
  }

  function mount() {
    cleanup?.();
    syncOptions();
    cleanup = instance._didMount();
    instance._willUpdate();
    applyUpdate(instance);
    return () => {
      cleanup?.();
      cleanup = undefined;
    };
  }

  function measureElement(node: HTMLElement | null) {
    if (node) {
      instance.measureElement(node);
    }
  }

  function scrollToIndex(
    index: number,
    options?: { align?: 'auto' | 'start' | 'center' | 'end'; behavior?: 'auto' | 'smooth' }
  ) {
    if (index < 0 || index >= config.getCount()) return;
    instance.scrollToIndex(index, {
      align: options?.align ?? 'auto',
      behavior: options?.behavior ?? 'auto',
    });
  }

  return {
    get items() {
      return virtualItems;
    },
    get totalSize() {
      return totalSize;
    },
    instance,
    syncOptions,
    mount,
    measureElement,
    scrollToIndex,
  };
}
