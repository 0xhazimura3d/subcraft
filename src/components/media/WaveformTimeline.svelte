<script lang="ts">
  import {
    Check,
    ChevronUp,
    FastForward,
    Link2,
    Loader2,
    Pause,
    Play,
    Repeat,
    Rewind,
    Scissors,
    ScrollText,
    Target,
    Trash2,
    Volume2,
    VolumeX,
    ZoomIn,
    ZoomOut,
  } from 'lucide-svelte';
  import { onMount } from 'svelte';
  import { clickOutside } from '../../lib/actions';
  import { findFirstVisibleCueIndex, formatPlayerTime, roundMs } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';
  import RangeSlider from '../ui/RangeSlider.svelte';
  import type { Cue } from '../../lib/types';

  let containerEl: HTMLDivElement | null = $state(null);
  let canvasEl: HTMLCanvasElement | null = $state(null);
  let scrollLeft = 0;
  let viewportWidth = 800;
  let canvasHeight = 120;

  let staticCanvas: HTMLCanvasElement | null = null;
  let playedCanvas: HTMLCanvasElement | null = null;
  let hasDrawnPeaks = false;
  let staticDirty = true;
  let pendingRaf = 0;

  type DragMode =
    | null
    | { kind: 'scrub'; rectLeft: number }
    | {
        kind: 'edge';
        rectLeft: number;
        uid: string;
        edge: 'start' | 'end';
        origStart: number;
        origEnd: number;
        minBound: number;
        maxBound: number;
      };

  let dragMode: DragMode = null;
  let hoverCursor = $state<'default' | 'ew-resize' | 'pointer'>('default');

  let ctxMenu = $state<{ x: number; y: number; cue: Cue; clickTime: number } | null>(null);
  let speedMenuOpen = $state(false);
  const SPEED_OPTIONS = [0.5, 0.75, 1, 1.25, 1.5, 2];

  const RULER_H = 20;
  const EDGE_HIT_PX = 7;

  const effectiveDuration = $derived.by(() => {
    const mediaDur = studio.duration || studio.waveformPeaks?.duration || 0;
    const lastCueEnd = studio.cues.length > 0 ? studio.cues[studio.cues.length - 1].end + 5 : 0;
    return Math.max(mediaDur, lastCueEnd, 10);
  });

  function totalWidthPx(): number {
    return Math.max(viewportWidth, Math.ceil(effectiveDuration * studio.waveformZoom));
  }

  function timeToX(t: number): number {
    return t * studio.waveformZoom - scrollLeft;
  }

  function xToTime(x: number): number {
    return Math.max(0, (x + scrollLeft) / studio.waveformZoom);
  }

  function clampScroll(next: number): number {
    const maxScroll = Math.max(0, totalWidthPx() - viewportWidth);
    return Math.max(0, Math.min(maxScroll, next));
  }

  function scheduleRender(invalidateStatic = false): void {
    if (invalidateStatic) {
      staticDirty = true;
    }
    if (pendingRaf === 0 && canvasEl) {
      pendingRaf = requestAnimationFrame(renderNow);
    }
  }

  function renderNow(): void {
    pendingRaf = 0;
    drawFrame();
  }

  function hitTestEdgeAtX(x: number): {
    cue: Cue;
    index: number;
    edge: 'start' | 'end';
  } | null {
    const cues = studio.cues;
    if (cues.length === 0) return null;
    const zoom = studio.waveformZoom;
    const marginSec = (EDGE_HIT_PX + 2) / zoom;
    const t = xToTime(x);
    const startIdx = findFirstVisibleCueIndex(cues, Math.max(0, t - marginSec));
    for (let i = startIdx; i < cues.length; i++) {
      const c = cues[i];
      if (c.start > t + marginSec) break;
      const sx = timeToX(c.start);
      const ex = timeToX(c.end);
      if (Math.abs(x - sx) <= EDGE_HIT_PX) return { cue: c, index: i, edge: 'start' };
      if (Math.abs(x - ex) <= EDGE_HIT_PX) return { cue: c, index: i, edge: 'end' };
    }
    return null;
  }

  function findCueAtX(x: number): { cue: Cue; index: number } | null {
    const cues = studio.cues;
    if (cues.length === 0) return null;
    const t = xToTime(x);
    const startIdx = findFirstVisibleCueIndex(cues, t);
    for (let i = startIdx; i < cues.length; i++) {
      const c = cues[i];
      if (c.start > t) break;
      if (t >= c.start && t <= c.end) {
        return { cue: c, index: i };
      }
    }
    return null;
  }

  function onPointerDown(e: PointerEvent) {
    if (e.button !== 0 || !canvasEl) return;
    ctxMenu = null;
    const rect = canvasEl.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;

    if (y > RULER_H) {
      const edgeHit = hitTestEdgeAtX(x);
      if (edgeHit) {
        const prev = studio.cues[edgeHit.index - 1];
        const next = studio.cues[edgeHit.index + 1];
        dragMode = {
          kind: 'edge',
          rectLeft: rect.left,
          uid: edgeHit.cue.uid,
          edge: edgeHit.edge,
          origStart: edgeHit.cue.start,
          origEnd: edgeHit.cue.end,
          minBound: prev ? roundMs(prev.end + 0.01) : 0,
          maxBound: next ? roundMs(next.start - 0.01) : effectiveDuration,
        };
        studio.selectCue(edgeHit.cue.uid);
        canvasEl.setPointerCapture(e.pointerId);
        return;
      }

      const cueHit = findCueAtX(x);
      if (cueHit) {
        studio.selectCue(cueHit.cue.uid);
      }
    }

    dragMode = { kind: 'scrub', rectLeft: rect.left };
    studio.scrubTo(xToTime(x));
    canvasEl.setPointerCapture(e.pointerId);
  }

  function onPointerMove(e: PointerEvent) {
    if (!canvasEl) return;

    if (!dragMode) {
      const nextCursor =
        e.offsetY > RULER_H && hitTestEdgeAtX(e.offsetX) ? 'ew-resize' : 'pointer';
      if (nextCursor !== hoverCursor) {
        hoverCursor = nextCursor;
      }
      return;
    }

    const x = e.clientX - dragMode.rectLeft;
    const t = roundMs(xToTime(x));
    if (dragMode.kind === 'scrub') {
      studio.scrubTo(t);
    } else if (dragMode.kind === 'edge') {
      if (dragMode.edge === 'start') {
        const clampedStart = Math.max(dragMode.minBound, Math.min(dragMode.origEnd - 0.15, t));
        studio.previewCueTimeDrag(dragMode.uid, clampedStart, dragMode.origEnd);
      } else {
        const clampedEnd = Math.min(dragMode.maxBound, Math.max(dragMode.origStart + 0.15, t));
        studio.previewCueTimeDrag(dragMode.uid, dragMode.origStart, clampedEnd);
      }
    }
  }

  function onPointerUp(e: PointerEvent) {
    if (!dragMode || !canvasEl) return;
    if (dragMode.kind === 'scrub') {
      studio.finishScrub();
    } else if (dragMode.kind === 'edge') {
      const idx = studio.findCueIndexByUid(dragMode.uid);
      if (idx !== -1) {
        const cur = studio.cues[idx];
        studio.commitCueTimeEdit(
          dragMode.uid,
          dragMode.origStart,
          dragMode.origEnd,
          cur.start,
          cur.end
        );
      }
    }
    dragMode = null;
    try {
      canvasEl.releasePointerCapture(e.pointerId);
    } catch {
      // ignore
    }
  }

  function onDoubleClick(e: MouseEvent) {
    if (!canvasEl) return;
    const x = e.offsetX;
    const t = roundMs(xToTime(x));
    const existing = findCueAtX(x);
    if (existing) {
      studio.playCueSegment(existing.cue);
      return;
    }

    let prevEnd = 0;
    let nextStart = effectiveDuration;
    const cues = studio.cues;
    const probeIdx = findFirstVisibleCueIndex(cues, t);
    if (probeIdx > 0 && cues[probeIdx - 1].end <= t) {
      prevEnd = Math.max(prevEnd, cues[probeIdx - 1].end + 0.02);
    }
    for (let i = probeIdx; i < cues.length; i++) {
      const c = cues[i];
      if (c.end <= t) prevEnd = Math.max(prevEnd, c.end + 0.02);
      if (c.start >= t) {
        nextStart = Math.min(nextStart, c.start - 0.02);
        break;
      }
    }
    const start = roundMs(Math.max(prevEnd, t - 0.1));
    const end = roundMs(Math.min(nextStart, start + 2.5));
    if (end - start >= 0.25) {
      studio.insertCueAtTime(start, end);
    }
  }

  function onContextMenu(e: MouseEvent) {
    e.preventDefault();
    if (!canvasEl) return;
    const x = e.offsetX;
    const hit = findCueAtX(x);
    if (!hit) {
      ctxMenu = null;
      return;
    }
    studio.selectCue(hit.cue.uid);
    ctxMenu = {
      x: Math.min(e.clientX, window.innerWidth - 196),
      y: Math.min(e.clientY, window.innerHeight - 168),
      cue: hit.cue,
      clickTime: roundMs(xToTime(x)),
    };
  }

  function onWheel(e: WheelEvent) {
    if (!canvasEl) return;
    e.preventDefault();
    if (e.ctrlKey || e.metaKey) {
      const cursorX = e.offsetX;
      const anchorTime = xToTime(cursorX);
      const factor = e.deltaY < 0 ? 1.18 : 0.84;
      const nextZoom = Math.round(Math.max(10, Math.min(260, studio.waveformZoom * factor)));
      studio.waveformZoom = nextZoom;
      scrollLeft = clampScroll(anchorTime * nextZoom - cursorX);
      scheduleRender(true);
    } else {
      const delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
      const nextScroll = clampScroll(scrollLeft + delta);
      if (nextScroll !== scrollLeft) {
        scrollLeft = nextScroll;
        scheduleRender(true);
      }
    }
  }

  function ensureOffscreenCanvases(targetW: number, targetH: number): void {
    if (!staticCanvas) staticCanvas = document.createElement('canvas');
    if (!playedCanvas) playedCanvas = document.createElement('canvas');
    if (staticCanvas.width !== targetW || staticCanvas.height !== targetH) {
      staticCanvas.width = targetW;
      staticCanvas.height = targetH;
    }
    if (playedCanvas.width !== targetW || playedCanvas.height !== targetH) {
      playedCanvas.width = targetW;
      playedCanvas.height = targetH;
    }
  }

  function rebuildStaticLayer(w: number, h: number, dpr: number): void {
    const targetW = Math.floor(w * dpr);
    const targetH = Math.floor(h * dpr);
    ensureOffscreenCanvases(targetW, targetH);
    const sCtx = staticCanvas!.getContext('2d');
    const pCtx = playedCanvas!.getContext('2d');
    if (!sCtx || !pCtx) return;

    sCtx.setTransform(dpr, 0, 0, dpr, 0, 0);
    pCtx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const isDark = studio.isDark;
    const zoom = studio.waveformZoom;

    // 1. Jade-Graphite Mastering Surface
    sCtx.fillStyle = isDark ? '#0d100f' : '#edf3f0';
    sCtx.fillRect(0, 0, w, h);

    // Ruler strip
    sCtx.fillStyle = isDark ? '#121514' : '#f6f9f7';
    sCtx.fillRect(0, 0, w, RULER_H);
    sCtx.strokeStyle = isDark ? 'rgba(232, 242, 238, 0.08)' : 'rgba(16, 30, 24, 0.09)';
    sCtx.lineWidth = 1;
    sCtx.beginPath();
    sCtx.moveTo(0, RULER_H + 0.5);
    sCtx.lineTo(w, RULER_H + 0.5);
    sCtx.stroke();

    // 2. Time Ruler Ticks
    const tickStep =
      zoom >= 140 ? 1 : zoom >= 70 ? 2 : zoom >= 35 ? 5 : zoom >= 18 ? 10 : 30;
    const startSec = Math.floor(scrollLeft / zoom / tickStep) * tickStep;
    const endSec = Math.ceil((scrollLeft + w) / zoom);

    sCtx.strokeStyle = isDark ? 'rgba(232, 242, 238, 0.06)' : 'rgba(16, 30, 24, 0.08)';
    sCtx.beginPath();
    for (let s = Math.max(0, startSec); s <= endSec; s += tickStep) {
      const x = Math.round(s * zoom - scrollLeft) + 0.5;
      sCtx.moveTo(x, RULER_H - 6);
      sCtx.lineTo(x, h);
    }
    sCtx.stroke();

    sCtx.font = '500 10px "JetBrains Mono", monospace';
    sCtx.fillStyle = isDark ? '#76857f' : '#667770';
    sCtx.textBaseline = 'middle';
    for (let s = Math.max(0, startSec); s <= endSec; s += tickStep) {
      const x = Math.round(s * zoom - scrollLeft) + 0.5;
      sCtx.fillText(formatPlayerTime(s), x + 4, RULER_H / 2 + 0.5);
    }

    // 3. Subtitle Cue Regions
    const cues = studio.cues;
    const waveTop = RULER_H + 2;
    const waveH = h - waveTop - 2;
    const viewStartSec = Math.max(0, scrollLeft / zoom);
    const viewEndSec = (scrollLeft + w) / zoom;
    const firstCueIdx = findFirstVisibleCueIndex(cues, viewStartSec);

    sCtx.font = '700 11px "Amiri", "IBM Plex Sans", sans-serif';
    sCtx.textBaseline = 'top';

    for (let i = firstCueIdx; i < cues.length; i++) {
      const c = cues[i];
      if (c.start > viewEndSec) break;
      const x1 = c.start * zoom - scrollLeft;
      const x2 = c.end * zoom - scrollLeft;
      if (x2 < 0 || x1 > w) continue;

      const next = cues[i + 1];
      const hasOverlap = Boolean(next && c.end > next.start + 0.001);
      const isSelected = studio.selectedUid === c.uid;
      const isActive = studio.activeUid === c.uid;

      const drawX = Math.max(0, x1);
      const drawW = Math.max(2, Math.min(w, x2) - drawX);

      sCtx.fillStyle = hasOverlap
        ? 'rgba(240, 101, 101, 0.22)'
        : isSelected
          ? 'rgba(16, 185, 129, 0.22)'
          : isActive
            ? 'rgba(45, 212, 191, 0.18)'
            : isDark
              ? 'rgba(16, 185, 129, 0.08)'
              : 'rgba(5, 150, 105, 0.08)';
      sCtx.fillRect(drawX, waveTop, drawW, waveH);

      // Edge handles
      sCtx.fillStyle = hasOverlap
        ? '#f06565'
        : isSelected
          ? '#34d399'
          : isActive
            ? '#2dd4bf'
            : isDark
              ? 'rgba(52, 211, 153, 0.35)'
              : 'rgba(5, 150, 105, 0.38)';
      if (x1 >= 0 && x1 <= w) sCtx.fillRect(x1, waveTop, 2, waveH);
      if (x2 >= 0 && x2 <= w) sCtx.fillRect(x2 - 2, waveTop, 2, waveH);

      // Cue label when wide enough
      if (drawW > 40) {
        sCtx.save();
        sCtx.beginPath();
        sCtx.rect(drawX + 4, waveTop + 2, drawW - 8, 18);
        sCtx.clip();
        sCtx.fillStyle = isDark ? '#edf3f0' : '#121a17';
        const snippet = `#${c.id} ${c.text.slice(0, 32)}`;
        sCtx.fillText(snippet, drawX + 5, waveTop + 3);
        sCtx.restore();
      }
    }

    // 4. Waveform Min/Max Amplitude Bars
    const peaks = studio.waveformPeaks;
    const midY = waveTop + waveH * 0.56;
    const maxAmp = waveH * 0.36;

    sCtx.strokeStyle = isDark ? 'rgba(232, 242, 238, 0.08)' : 'rgba(16, 30, 24, 0.1)';
    sCtx.beginPath();
    sCtx.moveTo(0, midY);
    sCtx.lineTo(w, midY);
    sCtx.stroke();

    pCtx.clearRect(0, 0, w, h);
    hasDrawnPeaks = Boolean(peaks && peaks.bucketCount > 0);

    if (peaks && peaks.bucketCount > 0) {
      const pps = peaks.peaksPerSec;
      const barStep = 2;
      const wavePath = new Path2D();

      for (let px = 0; px < w; px += barStep) {
        const t0 = (px + scrollLeft) / zoom;
        const t1 = (px + barStep + scrollLeft) / zoom;
        const b0 = Math.max(0, Math.floor(t0 * pps));
        const b1 = Math.min(peaks.bucketCount - 1, Math.max(b0, Math.ceil(t1 * pps)));
        if (b0 >= peaks.bucketCount) break;

        let mn = 0;
        let mx = 0;
        for (let b = b0; b <= b1; b++) {
          const lo = peaks.data[b * 2];
          const hi = peaks.data[b * 2 + 1];
          if (lo < mn) mn = lo;
          if (hi > mx) mx = hi;
        }

        const yTop = midY - (mx / 127) * maxAmp;
        const yBot = midY - (mn / 127) * maxAmp;
        const barH = Math.max(1.5, yBot - yTop);
        wavePath.rect(px, yTop, 1.5, barH);
      }

      sCtx.fillStyle = isDark ? 'rgba(155, 168, 163, 0.38)' : 'rgba(68, 84, 78, 0.38)';
      sCtx.fill(wavePath);

      pCtx.fillStyle = isDark ? '#10b981' : '#059669';
      pCtx.fill(wavePath);
    }
  }

  function drawFrame(): void {
    const canvas = canvasEl;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const w = viewportWidth;
    const h = canvasHeight;
    const targetW = Math.floor(w * dpr);
    const targetH = Math.floor(h * dpr);

    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW;
      canvas.height = targetH;
      staticDirty = true;
    }

    const zoom = studio.waveformZoom;
    const curTime = studio.currentTime;

    if (studio.isPlaying && studio.waveformAutoScroll && !dragMode) {
      const playX = curTime * zoom - scrollLeft;
      if (playX > w * 0.8 || playX < 0) {
        const nextScroll = clampScroll(curTime * zoom - w * 0.25);
        if (nextScroll !== scrollLeft) {
          scrollLeft = nextScroll;
          staticDirty = true;
        }
      }
    }

    if (staticDirty || !staticCanvas || !playedCanvas) {
      rebuildStaticLayer(w, h, dpr);
      staticDirty = false;
    }

    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.drawImage(staticCanvas!, 0, 0);

    const playheadX = curTime * zoom - scrollLeft;
    if (hasDrawnPeaks && playheadX > 0) {
      const clipW = Math.min(targetW, Math.round(playheadX * dpr));
      if (clipW > 0) {
        ctx.drawImage(playedCanvas!, 0, 0, clipW, targetH, 0, 0, clipW, targetH);
      }
    }

    // Warm Amber Playhead Needle (contrasts crisply against emerald waveform)
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    if (playheadX >= -2 && playheadX <= w + 2) {
      const accent = studio.isDark ? '#f59e0b' : '#b45309';
      ctx.strokeStyle = accent;
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(playheadX, 0);
      ctx.lineTo(playheadX, h);
      ctx.stroke();

      ctx.fillStyle = accent;
      ctx.beginPath();
      ctx.moveTo(playheadX - 5, 0);
      ctx.lineTo(playheadX + 5, 0);
      ctx.lineTo(playheadX, 7);
      ctx.closePath();
      ctx.fill();
    }
  }

  $effect(() => {
    void canvasEl;
    void studio.isDark;
    void studio.waveformZoom;
    void studio.waveformPeaks;
    void studio.cues;
    void studio.cuesContentRev;
    void studio.activeCueTextRev;
    void studio.selectedUid;
    void studio.activeUid;
    void studio.duration;
    scrollLeft = clampScroll(scrollLeft);
    scheduleRender(true);
  });

  onMount(() => {
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const nextW = Math.max(200, Math.floor(entry.contentRect.width));
        const nextH = Math.max(88, Math.floor(entry.contentRect.height));
        if (nextW !== viewportWidth || nextH !== canvasHeight) {
          viewportWidth = nextW;
          canvasHeight = nextH;
          scrollLeft = clampScroll(scrollLeft);
          scheduleRender(true);
        }
      }
    });
    if (containerEl) ro.observe(containerEl);

    const unsubFrame = studio.onPlaybackFrame((_time, invalidateStatic) => {
      scheduleRender(Boolean(invalidateStatic));
    });

    scheduleRender(true);

    return () => {
      unsubFrame();
      if (pendingRaf !== 0) {
        cancelAnimationFrame(pendingRaf);
        pendingRaf = 0;
      }
      ro.disconnect();
    };
  });
</script>

<section class="shrink-0 border-t border-studio-light-border dark:border-studio-border bg-studio-light-chrome dark:bg-studio-chrome flex flex-col select-none">
  <!-- Transport + Caption Strip + Zoom + Logs Toggle -->
  <div dir="ltr" class="h-10 px-3 border-b border-studio-light-border dark:border-studio-border flex items-center justify-between gap-2 text-xs">
    <!-- Left: Transport Controls -->
    <div class="flex items-center gap-1 shrink-0">
      <button
        type="button"
        onclick={() => studio.seekRelative(-5)}
        disabled={!studio.mediaUrl}
        class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink disabled:opacity-30 transition-colors duration-150"
        title="-5s"
        aria-label="Rewind 5 seconds"
      >
        <Rewind class="w-4 h-4" strokeWidth={1.5} />
      </button>

      <button
        type="button"
        onclick={() => studio.togglePlay()}
        disabled={!studio.mediaUrl}
        class="btn-primary w-8 h-8 rounded-lg disabled:opacity-35 flex items-center justify-center"
        title="Play / Pause (Space)"
        aria-label="Play or pause"
      >
        {#if studio.isPlaying}
          <Pause class="w-4 h-4" strokeWidth={1.5} />
        {:else}
          <Play class="w-4 h-4" strokeWidth={1.5} />
        {/if}
      </button>

      <button
        type="button"
        onclick={() => studio.seekRelative(5)}
        disabled={!studio.mediaUrl}
        class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated hover:text-ink-light dark:hover:text-ink disabled:opacity-30 transition-colors duration-150"
        title="+5s"
        aria-label="Forward 5 seconds"
      >
        <FastForward class="w-4 h-4" strokeWidth={1.5} />
      </button>

      <button
        type="button"
        onclick={() => studio.playCueSegment(studio.getSelectedOrFirstCue())}
        disabled={!studio.mediaUrl || studio.cues.length === 0}
        class="btn-secondary h-8 px-2.5 rounded-lg text-xs font-medium flex items-center gap-1.5 disabled:opacity-30"
        title="Play selected cue (Enter)"
      >
        <Target class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
        <span class="hidden md:inline">Cue</span>
      </button>

      <button
        type="button"
        onclick={() => (studio.loopSelectedCue = !studio.loopSelectedCue)}
        class="h-8 w-8 rounded-lg flex items-center justify-center transition-colors duration-150 {studio.loopSelectedCue
          ? 'bg-brand-500/15 text-brand-700 dark:text-brand-400'
          : 'text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
        title="Loop selected cue"
        aria-label="Loop selected cue"
      >
        <Repeat class="w-4 h-4" strokeWidth={1.5} />
      </button>

      <span class="font-mono text-xs tabular-nums font-medium text-ink-light dark:text-ink ms-2">
        {formatPlayerTime(studio.displayTime)}
        <span class="text-ink-light-muted dark:text-ink-muted font-normal"> / {formatPlayerTime(effectiveDuration)}</span>
      </span>
    </div>

    <!-- Center: Live Caption Monitor -->
    <div class="hidden lg:flex items-center justify-center flex-1 min-w-0 px-2">
      {#if studio.activeCueDisplayText}
        <div class="px-3 py-1 rounded-md bg-studio-light-panel dark:bg-studio-panel border border-studio-light-border dark:border-studio-border text-ink-light dark:text-ink text-[13px] font-medium truncate max-w-xl" dir="auto">
          {studio.activeCueDisplayText}
        </div>
      {:else if studio.waveformLoading}
        <span class="text-xs text-brand-700 dark:text-brand-400 flex items-center gap-2 font-medium">
          <Loader2 class="w-4 h-4 animate-spin" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Extracting waveform' : 'استخراج الموجة الصوتية'}</span>
        </span>
      {/if}
    </div>

    <!-- Right: Volume, Speed, Waveform Zoom, Logs Toggle -->
    <div class="flex items-center gap-2 shrink-0">
      <div class="hidden sm:flex items-center gap-1.5">
        <button
          type="button"
          onclick={() => studio.toggleMute()}
          class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink"
          aria-label="Toggle mute"
        >
          {#if studio.isMuted || studio.volume === 0}
            <VolumeX class="w-4 h-4 text-err dark:text-err-dark" strokeWidth={1.5} />
          {:else}
            <Volume2 class="w-4 h-4" strokeWidth={1.5} />
          {/if}
        </button>
        <RangeSlider
          min={0}
          max={1}
          step={0.05}
          size="sm"
          value={studio.isMuted ? 0 : studio.volume}
          oninput={(v) => studio.setVolume(v)}
          class="w-16"
          ariaLabel="Volume"
        />
      </div>

      <!-- Playback Speed Popover -->
      <div class="relative" use:clickOutside={() => (speedMenuOpen = false)}>
        <button
          type="button"
          onclick={() => (speedMenuOpen = !speedMenuOpen)}
          class="btn-secondary h-8 px-2.5 rounded-lg font-mono text-xs tabular-nums font-medium flex items-center gap-1 cursor-pointer"
          aria-label="Playback speed"
          title={studio.isEnglish ? 'Playback speed' : 'سرعة التشغيل'}
        >
          <span>{studio.playbackSpeed.toFixed(studio.playbackSpeed % 1 === 0 ? 1 : 2).replace(/0$/, '')}x</span>
          <ChevronUp class="w-4 h-4 text-ink-light-muted dark:text-ink-muted transition-transform duration-150 {speedMenuOpen ? 'rotate-180' : ''}" strokeWidth={1.5} />
        </button>

        {#if speedMenuOpen}
          <div class="studio-popover absolute bottom-full mb-2 right-0 w-24 rounded-xl py-1 z-50">
            {#each SPEED_OPTIONS as rate (rate)}
              <button
                type="button"
                onclick={() => {
                  studio.setSpeed(rate);
                  speedMenuOpen = false;
                }}
                class="w-full px-3 py-1.5 font-mono text-xs tabular-nums flex items-center justify-between transition-colors duration-150 {studio.playbackSpeed === rate
                  ? 'bg-brand-500/10 text-ink-light dark:text-ink font-medium'
                  : 'text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
              >
                <span>{rate.toFixed(rate % 1 === 0 ? 1 : 2).replace(/0$/, '')}x</span>
                {#if studio.playbackSpeed === rate}
                  <Check class="w-4 h-4 text-brand-600 dark:text-brand-400" strokeWidth={1.5} />
                {/if}
              </button>
            {/each}
          </div>
        {/if}
      </div>

      <div class="h-4 w-px bg-studio-light-border dark:bg-studio-border"></div>

      <!-- Waveform Zoom Controls -->
      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={() => (studio.waveformZoom = Math.max(10, Math.round(studio.waveformZoom * 0.78)))}
          class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink"
          title="Zoom out"
          aria-label="Zoom out"
        >
          <ZoomOut class="w-4 h-4" strokeWidth={1.5} />
        </button>
        <RangeSlider
          min={10}
          max={260}
          step={5}
          size="sm"
          bind:value={studio.waveformZoom}
          class="w-16"
          ariaLabel="Waveform zoom"
        />
        <button
          type="button"
          onclick={() => (studio.waveformZoom = Math.min(260, Math.round(studio.waveformZoom * 1.28)))}
          class="h-8 w-8 rounded-lg flex items-center justify-center text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink"
          title="Zoom in (Ctrl+Wheel)"
          aria-label="Zoom in"
        >
          <ZoomIn class="w-4 h-4" strokeWidth={1.5} />
        </button>
      </div>

      <!-- Logs Drawer Toggle -->
      <button
        type="button"
        onclick={() => (studio.logsDrawerOpen = !studio.logsDrawerOpen)}
        class="h-8 px-2.5 rounded-lg border text-xs font-medium flex items-center gap-1.5 transition-colors duration-150 {studio.logsDrawerOpen
          ? 'studio-active-surface border-brand-600/50 dark:border-brand-500/50 text-ink-light dark:text-ink'
          : 'border-studio-light-border dark:border-studio-border text-ink-light-secondary dark:text-ink-secondary hover:bg-studio-light-panel dark:hover:bg-studio-elevated'}"
        title="Toggle logs drawer"
      >
        <ScrollText class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
        <span class="hidden md:inline">Logs</span>
      </button>
    </div>
  </div>

  <!-- Interactive High-DPI Canvas Waveform Viewport -->
  <div
    bind:this={containerEl}
    style="height: {studio.waveformHeight - 40}px"
    class="relative w-full overflow-hidden"
  >
    <canvas
      bind:this={canvasEl}
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      ondblclick={onDoubleClick}
      oncontextmenu={onContextMenu}
      onwheel={onWheel}
      style="cursor: {hoverCursor}"
      class="w-full h-full block"
    ></canvas>

    <!-- Floating Context Menu for Cue Blocks -->
    {#if ctxMenu}
      {@const targetCue = ctxMenu.cue}
      {@const clickTime = ctxMenu.clickTime}
      <div
        use:clickOutside={() => (ctxMenu = null)}
        style="left: {ctxMenu.x}px; top: {ctxMenu.y}px;"
        class="studio-popover fixed z-50 w-48 rounded-xl py-1 text-[13px]"
      >
        <button
          type="button"
          onclick={() => {
            studio.playCueSegment(targetCue);
            ctxMenu = null;
          }}
          class="w-full px-3 py-2 text-start hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center gap-2 text-ink-light dark:text-ink transition-colors duration-150"
        >
          <Play class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span>{studio.isEnglish ? `Play cue #${targetCue.id}` : `تشغيل السطر #${targetCue.id}`}</span>
        </button>
        <button
          type="button"
          onclick={() => {
            studio.splitCueByUid(targetCue.uid, clickTime);
            ctxMenu = null;
          }}
          class="w-full px-3 py-2 text-start hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center gap-2 text-ink-light dark:text-ink transition-colors duration-150"
        >
          <Scissors class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Split here' : 'تقسيم هنا'}</span>
        </button>
        <button
          type="button"
          onclick={() => {
            studio.mergeWithNextByUid(targetCue.uid);
            ctxMenu = null;
          }}
          class="w-full px-3 py-2 text-start hover:bg-studio-light-panel dark:hover:bg-studio-elevated flex items-center gap-2 text-ink-light dark:text-ink transition-colors duration-150"
        >
          <Link2 class="w-4 h-4 text-ink-light-muted dark:text-ink-muted" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Merge with next' : 'دمج مع التالي'}</span>
        </button>
        <div class="my-1 border-t border-studio-light-border dark:border-studio-border"></div>
        <button
          type="button"
          onclick={() => {
            studio.deleteCueByUid(targetCue.uid);
            ctxMenu = null;
          }}
          class="w-full px-3 py-2 text-start hover:bg-err/10 text-err dark:text-err-dark flex items-center gap-2 font-medium transition-colors duration-150"
        >
          <Trash2 class="w-4 h-4" strokeWidth={1.5} />
          <span>{studio.isEnglish ? 'Delete cue' : 'حذف السطر'}</span>
        </button>
      </div>
    {/if}
  </div>
</section>
