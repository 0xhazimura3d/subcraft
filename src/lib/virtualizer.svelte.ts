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

/**
 * Minimal Svelte 5 runes wrapper around @tanstack/virtual-core.
 * Zero Svelte 4 store/compatibility overhead; updates only when virtual range or total size changes.
 */
export function createVirtualList(config: SvelteVirtualizerConfig) {
  let virtualItems = $state.raw<VirtualItem[]>([]);
  let totalSize = $state(0);
  let cleanup: (() => void) | undefined;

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
      virtualItems = inst.getVirtualItems();
      totalSize = inst.getTotalSize();
    },
  });

  const instance = new Virtualizer<HTMLElement, HTMLElement>(baseOptions());

  function syncOptions() {
    instance.setOptions(baseOptions());
    instance._willUpdate();
    virtualItems = instance.getVirtualItems();
    totalSize = instance.getTotalSize();
  }

  function mount() {
    cleanup?.();
    syncOptions();
    cleanup = instance._didMount();
    instance._willUpdate();
    virtualItems = instance.getVirtualItems();
    totalSize = instance.getTotalSize();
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
