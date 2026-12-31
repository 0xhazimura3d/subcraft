<script lang="ts">
  interface Props {
    id?: string;
    value: number;
    min: number;
    max: number;
    step?: number;
    disabled?: boolean;
    size?: 'sm' | 'md';
    ariaLabel?: string;
    class?: string;
    onchange?: (value: number) => void;
    oninput?: (value: number) => void;
  }

  let {
    id,
    value = $bindable(),
    min,
    max,
    step = 1,
    disabled = false,
    size = 'md',
    ariaLabel,
    class: className = 'w-full',
    onchange,
    oninput,
  }: Props = $props();

  let trackEl: HTMLDivElement | null = $state(null);
  let dragging = $state(false);

  const thumbPx = $derived(size === 'sm' ? 14 : 16);

  const stepDecimals = $derived.by(() => {
    const s = String(step);
    const dot = s.indexOf('.');
    return dot === -1 ? 0 : s.length - dot - 1;
  });

  const clampedValue = $derived.by(() => {
    if (!Number.isFinite(value)) return min;
    return Math.max(min, Math.min(max, value));
  });

  const pct = $derived.by(() => {
    const span = max - min;
    if (span <= 0) return 0;
    return Math.max(0, Math.min(1, (clampedValue - min) / span));
  });

  function snapValue(raw: number): number {
    const safeStep = step > 0 ? step : 1;
    const snapped = min + Math.round((raw - min) / safeStep) * safeStep;
    const clamped = Math.max(min, Math.min(max, snapped));
    return stepDecimals > 0 ? Number(clamped.toFixed(stepDecimals)) : Math.round(clamped);
  }

  function emit(next: number) {
    if (next === value) return;
    value = next;
    oninput?.(next);
    onchange?.(next);
  }

  function updateFromClientX(clientX: number) {
    if (!trackEl || disabled) return;
    const rect = trackEl.getBoundingClientRect();
    if (rect.width <= 0) return;
    const isRtl = getComputedStyle(trackEl).direction === 'rtl';
    const rawX = isRtl ? rect.right - clientX : clientX - rect.left;
    const usable = Math.max(1, rect.width - thumbPx);
    const ratio = Math.max(0, Math.min(1, (rawX - thumbPx / 2) / usable));
    emit(snapValue(min + ratio * (max - min)));
  }

  function handlePointerDown(e: PointerEvent) {
    if (disabled || e.button !== 0 || !trackEl) return;
    e.preventDefault();
    dragging = true;
    trackEl.focus();
    trackEl.setPointerCapture(e.pointerId);
    updateFromClientX(e.clientX);
  }

  function handlePointerMove(e: PointerEvent) {
    if (!dragging || disabled) return;
    updateFromClientX(e.clientX);
  }

  function handlePointerUp(e: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    if (trackEl && trackEl.hasPointerCapture(e.pointerId)) {
      trackEl.releasePointerCapture(e.pointerId);
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (disabled) return;
    const isRtl = trackEl ? getComputedStyle(trackEl).direction === 'rtl' : false;
    const safeStep = step > 0 ? step : 1;
    const bigStep = safeStep * 5;
    let next: number | null = null;

    if (e.key === 'ArrowRight') {
      next = clampedValue + (isRtl ? -safeStep : safeStep);
    } else if (e.key === 'ArrowLeft') {
      next = clampedValue + (isRtl ? safeStep : -safeStep);
    } else if (e.key === 'ArrowUp') {
      next = clampedValue + safeStep;
    } else if (e.key === 'ArrowDown') {
      next = clampedValue - safeStep;
    } else if (e.key === 'PageUp') {
      next = clampedValue + bigStep;
    } else if (e.key === 'PageDown') {
      next = clampedValue - bigStep;
    } else if (e.key === 'Home') {
      next = min;
    } else if (e.key === 'End') {
      next = max;
    }

    if (next !== null) {
      e.preventDefault();
      emit(snapValue(next));
    }
  }
</script>

<div
  bind:this={trackEl}
  {id}
  role="slider"
  tabindex={disabled ? -1 : 0}
  aria-label={ariaLabel}
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={clampedValue}
  aria-disabled={disabled}
  onpointerdown={handlePointerDown}
  onpointermove={handlePointerMove}
  onpointerup={handlePointerUp}
  onpointercancel={handlePointerUp}
  onkeydown={handleKeyDown}
  class="relative flex items-center select-none touch-none rounded-full {size === 'sm' ? 'h-4' : 'h-5'} {disabled
    ? 'opacity-45 cursor-not-allowed'
    : 'cursor-pointer'} {className}"
>
  <!-- Background Track -->
  <div
    class="relative w-full {size === 'sm' ? 'h-1' : 'h-1.5'} rounded-full bg-studio-light-border-strong dark:bg-studio-hover overflow-hidden pointer-events-none"
  >
    <!-- Active Emerald Fill -->
    <div
      class="absolute inset-y-0 start-0 rounded-full bg-brand-600 dark:bg-brand-500"
      style="width: {pct * 100}%"
    ></div>
  </div>

  <!-- Edge-to-Edge Flush Thumb (reaches exact 0% and 100% in LTR & RTL) -->
  <div
    class="absolute top-1/2 -translate-y-1/2 rounded-full bg-brand-600 dark:bg-brand-500 ring-2 ring-studio-light-chrome dark:ring-studio-panel shadow-sm pointer-events-none transition-transform duration-100 {dragging
      ? 'scale-110'
      : 'hover:scale-105'}"
    style="width: {thumbPx}px; height: {thumbPx}px; inset-inline-start: calc({pct * 100}% - {pct * thumbPx}px);"
  ></div>
</div>
