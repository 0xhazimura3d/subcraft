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
  import type { Cue } from '../../lib/types';

  let containerEl: HTMLDivElement | null = $state(null);
  let canvasEl: HTMLCanvasElement | null = $state(null);
  // Non-reactive canvas viewport state to avoid Svelte churn during scroll/playback
  let scrollLeft = 0;
  let viewportWidth = 800;
  let canvasHeight = 112;

  // Two-layer offscreen caches: static (ruler + cues + unplayed bars) & played bars
  let staticCanvas: HTMLCanvasElement | null = null;
  let playedCanvas: HTMLCanvasElement | null = null;
  let hasDrawnPeaks = false;
  let staticDirty = true;
  let pendingRaf = 0;

  // Drag state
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

  // Right-click context menu on a cue block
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

    // Clicking inside top ruler always scrubs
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
      // offsetX/offsetY avoid forcing layout reflow via getBoundingClientRect() on hover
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

    // Insert a new cue in the clicked gap, bounded by neighbors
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
      x: Math.min(e.clientX, window.innerWidth - 190),
      y: Math.min(e.clientY, window.innerHeight - 160),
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

    // 1. Background
    sCtx.fillStyle = isDark ? '#0c0f16' : '#f1f5f9';
    sCtx.fillRect(0, 0, w, h);

    // Ruler strip
    sCtx.fillStyle = isDark ? '#121622' : '#e2e8f0';
    sCtx.fillRect(0, 0, w, RULER_H);
    sCtx.strokeStyle = isDark ? '#252c3d' : '#cbd5e1';
    sCtx.lineWidth = 1;
    sCtx.beginPath();
    sCtx.moveTo(0, RULER_H + 0.5);
    sCtx.lineTo(w, RULER_H + 0.5);
    sCtx.stroke();

    // 2. Time Ruler Ticks (batched grid lines)
    const tickStep =
      zoom >= 140 ? 1 : zoom >= 70 ? 2 : zoom >= 35 ? 5 : zoom >= 18 ? 10 : 30;
    const startSec = Math.floor(scrollLeft / zoom / tickStep) * tickStep;
    const endSec = Math.ceil((scrollLeft + w) / zoom);

    sCtx.strokeStyle = isDark ? 'rgba(148,163,184,0.16)' : 'rgba(15,23,42,0.12)';
    sCtx.beginPath();
    for (let s = Math.max(0, startSec); s <= endSec; s += tickStep) {
      const x = Math.round(s * zoom - scrollLeft) + 0.5;
      sCtx.moveTo(x, RULER_H - 6);
      sCtx.lineTo(x, h);
    }
    sCtx.stroke();

    sCtx.font = '600 10px "JetBrains Mono", monospace';
    sCtx.fillStyle = isDark ? '#64748b' : '#475569';
    sCtx.textBaseline = 'middle';
    for (let s = Math.max(0, startSec); s <= endSec; s += tickStep) {
      const x = Math.round(s * zoom - scrollLeft) + 0.5;
      sCtx.fillText(formatPlayerTime(s), x + 4, RULER_H / 2 + 0.5);
    }

    // 3. Subtitle Cue Regions (O(log N) start + visible window break)
    const cues = studio.cues;
    const waveTop = RULER_H + 2;
    const waveH = h - waveTop - 2;
    const viewStartSec = Math.max(0, scrollLeft / zoom);
    const viewEndSec = (scrollLeft + w) / zoom;
    const firstCueIdx = findFirstVisibleCueIndex(cues, viewStartSec);

    sCtx.font = '700 10px "Amiri", "Noto Sans Arabic", sans-serif';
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
        ? 'rgba(239, 68, 68, 0.22)'
        : isSelected
          ? 'rgba(59, 130, 246, 0.25)'
          : isActive
            ? 'rgba(16, 185, 129, 0.22)'
            : isDark
              ? 'rgba(59, 130, 246, 0.11)'
              : 'rgba(37, 99, 235, 0.12)';
      sCtx.fillRect(drawX, waveTop, drawW, waveH);

      // Edge handles
      sCtx.fillStyle = hasOverlap
        ? '#ef4444'
        : isSelected
          ? '#60a5fa'
          : isDark
            ? 'rgba(96, 165, 250, 0.55)'
            : 'rgba(37, 99, 235, 0.55)';
      if (x1 >= 0 && x1 <= w) sCtx.fillRect(x1, waveTop, 2, waveH);
      if (x2 >= 0 && x2 <= w) sCtx.fillRect(x2 - 2, waveTop, 2, waveH);

      // Cue label when wide enough
      if (drawW > 36) {
        sCtx.save();
        sCtx.beginPath();
        sCtx.rect(drawX + 4, waveTop + 2, drawW - 8, 18);
        sCtx.clip();
        sCtx.fillStyle = isDark ? '#e2e8f0' : '#0f172a';
        const snippet = `#${c.id} ${c.text.slice(0, 32)}`;
        sCtx.fillText(snippet, drawX + 5, waveTop + 3);
        sCtx.restore();
      }
    }

    // 4. Waveform Min/Max Amplitude Bars (single batched Path2D for unplayed & played layers)
    const peaks = studio.waveformPeaks;
    const midY = waveTop + waveH * 0.56;
    const maxAmp = waveH * 0.36;

    // Center baseline
    sCtx.strokeStyle = isDark ? 'rgba(148,163,184,0.18)' : 'rgba(15,23,42,0.14)';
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

      sCtx.fillStyle = isDark ? 'rgba(148, 163, 184, 0.45)' : 'rgba(71, 85, 105, 0.45)';
      sCtx.fill(wavePath);

      pCtx.fillStyle = '#3b82f6';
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

    // Auto-follow playhead while playing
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

    // 1. Blit cached static layer (device-pixel 1:1)
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.drawImage(staticCanvas!, 0, 0);

    // 2. Overlay blue played waveform slice up to playhead
    const playheadX = curTime * zoom - scrollLeft;
    if (hasDrawnPeaks && playheadX > 0) {
      const clipW = Math.min(targetW, Math.round(playheadX * dpr));
      if (clipW > 0) {
        ctx.drawImage(playedCanvas!, 0, 0, clipW, targetH, 0, 0, clipW, targetH);
      }
    }

    // 3. Playhead Needle
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    if (playheadX >= -2 && playheadX <= w + 2) {
      ctx.strokeStyle = '#ef4444';
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(playheadX, 0);
      ctx.lineTo(playheadX, h);
      ctx.stroke();

      ctx.fillStyle = '#ef4444';
      ctx.beginPath();
      ctx.moveTo(playheadX - 5, 0);
      ctx.lineTo(playheadX + 5, 0);
      ctx.lineTo(playheadX, 8);
      ctx.closePath();
      ctx.fill();
    }
  }

  // Re-render static layer only when visual inputs actually change (zero idle rAF loop)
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
        class="p-1.5 rounded-lg text-slate-500 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-studio-elevated hover:text-slate-900 dark:hover:text-white disabled:opacity-30 transition"
        title="-5s"
      >
        <Rewind class="w-3.5 h-3.5" />
      </button>

      <button
        type="button"
        onclick={() => studio.togglePlay()}
        disabled={!studio.mediaUrl}
        class="w-7 h-7 rounded-lg bg-brand-600 hover:bg-brand-500 disabled:opacity-35 text-white flex items-center justify-center shadow-xs transition"
        title="Play / Pause (Space)"
      >
        {#if studio.isPlaying}
          <Pause class="w-3.5 h-3.5" />
        {:else}
          <Play class="w-3.5 h-3.5 translate-x-0.5" />
        {/if}
      </button>

      <button
        type="button"
        onclick={() => studio.seekRelative(5)}
        disabled={!studio.mediaUrl}
        class="p-1.5 rounded-lg text-slate-500 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-studio-elevated hover:text-slate-900 dark:hover:text-white disabled:opacity-30 transition"
        title="+5s"
      >
        <FastForward class="w-3.5 h-3.5" />
      </button>

      <button
        type="button"
        onclick={() => studio.playCueSegment(studio.getSelectedOrFirstCue())}
        disabled={!studio.mediaUrl || studio.cues.length === 0}
        class="px-2 py-1 rounded-lg bg-brand-500/10 hover:bg-brand-500/20 text-brand-600 dark:text-brand-400 font-bold flex items-center gap-1 disabled:opacity-30 transition"
        title="Play selected cue (Enter)"
      >
        <Target class="w-3.5 h-3.5" />
        <span class="hidden md:inline">Cue</span>
      </button>

      <button
        type="button"
        onclick={() => (studio.loopSelectedCue = !studio.loopSelectedCue)}
        class="p-1.5 rounded-lg transition {studio.loopSelectedCue
          ? 'bg-brand-500/15 text-brand-500'
          : 'text-slate-400 hover:text-slate-700 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
        title="Loop selected cue"
      >
        <Repeat class="w-3.5 h-3.5" />
      </button>

      <span class="font-mono text-xs font-bold text-slate-700 dark:text-slate-200 ms-1.5">
        {formatPlayerTime(studio.displayTime)}
        <span class="text-slate-400 font-normal">/ {formatPlayerTime(effectiveDuration)}</span>
      </span>
    </div>

    <!-- Center: Live Caption Monitor (when video pane is hidden) -->
    <div class="hidden lg:flex items-center justify-center flex-1 min-w-0 px-2">
      {#if studio.activeCueDisplayText}
        <div class="px-3 py-0.5 rounded-md bg-slate-900/90 dark:bg-black/80 border border-slate-700/60 text-white text-xs font-bold truncate max-w-xl" dir="auto">
          {studio.activeCueDisplayText}
        </div>
      {:else if studio.waveformLoading}
        <span class="text-[11px] text-brand-500 flex items-center gap-1.5 font-bold">
          <Loader2 class="w-3.5 h-3.5 animate-spin" />
          <span>{studio.isEnglish ? 'Extracting Rust waveform...' : 'جاري استخراج الموجة الصوتية...'}</span>
        </span>
      {/if}
    </div>

    <!-- Right: Volume, Speed, Waveform Zoom, Logs Drawer Toggle -->
    <div class="flex items-center gap-2 shrink-0">
      <div class="hidden sm:flex items-center gap-1">
        <button
          type="button"
          onclick={() => studio.toggleMute()}
          class="p-1 rounded text-slate-400 hover:text-slate-800 dark:hover:text-white"
          aria-label="Toggle mute"
        >
          {#if studio.isMuted || studio.volume === 0}
            <VolumeX class="w-3.5 h-3.5 text-red-400" />
          {:else}
            <Volume2 class="w-3.5 h-3.5" />
          {/if}
        </button>
        <input
          type="range"
          min="0"
          max="1"
          step="0.05"
          value={studio.isMuted ? 0 : studio.volume}
          oninput={(e) => studio.setVolume(parseFloat(e.currentTarget.value))}
          class="w-14 accent-brand-500 cursor-pointer"
          aria-label="Volume"
        />
      </div>

      <!-- Custom Dark/Light Playback Speed Popover -->
      <div class="relative" use:clickOutside={() => (speedMenuOpen = false)}>
        <button
          type="button"
          onclick={() => (speedMenuOpen = !speedMenuOpen)}
          class="bg-slate-100 dark:bg-studio-panel border border-slate-200 dark:border-studio-border hover:border-brand-500/60 rounded-md px-2 py-0.5 font-mono text-[11px] font-bold text-slate-700 dark:text-slate-200 flex items-center gap-1 transition cursor-pointer"
          aria-label="Playback speed"
          title={studio.isEnglish ? 'Playback speed' : 'سرعة التشغيل'}
        >
          <span>{studio.playbackSpeed.toFixed(studio.playbackSpeed % 1 === 0 ? 1 : 2).replace(/0$/, '')}x</span>
          <ChevronUp class="w-3 h-3 text-slate-400 transition-transform {speedMenuOpen ? 'rotate-180' : ''}" />
        </button>

        {#if speedMenuOpen}
          <div class="absolute bottom-full mb-1.5 right-0 w-24 rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl py-1 z-50">
            {#each SPEED_OPTIONS as rate (rate)}
              <button
                type="button"
                onclick={() => {
                  studio.setSpeed(rate);
                  speedMenuOpen = false;
                }}
                class="w-full px-2.5 py-1.5 font-mono text-xs flex items-center justify-between transition {studio.playbackSpeed === rate
                  ? 'bg-brand-500/15 text-brand-600 dark:text-brand-400 font-bold'
                  : 'text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
              >
                <span>{rate.toFixed(rate % 1 === 0 ? 1 : 2).replace(/0$/, '')}x</span>
                {#if studio.playbackSpeed === rate}
                  <Check class="w-3 h-3 text-brand-500" />
                {/if}
              </button>
            {/each}
          </div>
        {/if}
      </div>

      <div class="h-4 w-px bg-slate-200 dark:bg-studio-border"></div>

      <!-- Waveform Zoom Controls -->
      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={() => (studio.waveformZoom = Math.max(10, Math.round(studio.waveformZoom * 0.78)))}
          class="p-1 rounded text-slate-400 hover:text-slate-800 dark:hover:text-white"
          title="Zoom out"
        >
          <ZoomOut class="w-3.5 h-3.5" />
        </button>
        <input
          type="range"
          min="10"
          max="260"
          step="5"
          bind:value={studio.waveformZoom}
          class="w-16 accent-brand-500 cursor-pointer"
          aria-label="Waveform zoom"
        />
        <button
          type="button"
          onclick={() => (studio.waveformZoom = Math.min(260, Math.round(studio.waveformZoom * 1.28)))}
          class="p-1 rounded text-slate-400 hover:text-slate-800 dark:hover:text-white"
          title="Zoom in (Ctrl+Wheel)"
        >
          <ZoomIn class="w-3.5 h-3.5" />
        </button>
      </div>

      <!-- Logs & Telemetry Drawer Button -->
      <button
        type="button"
        onclick={() => (studio.logsDrawerOpen = !studio.logsDrawerOpen)}
        class="px-2 py-1 rounded-lg border text-[11px] font-bold flex items-center gap-1 transition {studio.logsDrawerOpen
          ? 'bg-brand-600 border-brand-600 text-white'
          : 'border-slate-200 dark:border-studio-border text-slate-500 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-studio-elevated'}"
        title="Toggle Logs & Performance Telemetry"
      >
        <ScrollText class="w-3.5 h-3.5" />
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
        class="fixed z-50 w-44 rounded-xl bg-white dark:bg-studio-panel border border-slate-200 dark:border-studio-border-strong shadow-2xl py-1 text-xs"
      >
        <button
          type="button"
          onclick={() => {
            studio.playCueSegment(targetCue);
            ctxMenu = null;
          }}
          class="w-full px-3 py-1.5 text-start hover:bg-slate-100 dark:hover:bg-studio-elevated flex items-center gap-2 text-slate-700 dark:text-slate-200"
        >
          <Play class="w-3.5 h-3.5 text-brand-500" />
          <span>{studio.isEnglish ? `Play Cue #${targetCue.id}` : `تشغيل السطر #${targetCue.id}`}</span>
        </button>
        <button
          type="button"
          onclick={() => {
            studio.splitCueByUid(targetCue.uid, clickTime);
            ctxMenu = null;
          }}
          class="w-full px-3 py-1.5 text-start hover:bg-slate-100 dark:hover:bg-studio-elevated flex items-center gap-2 text-slate-700 dark:text-slate-200"
        >
          <Scissors class="w-3.5 h-3.5 text-amber-500" />
          <span>{studio.isEnglish ? 'Split Here' : 'تقسيم هنا'}</span>
        </button>
        <button
          type="button"
          onclick={() => {
            studio.mergeWithNextByUid(targetCue.uid);
            ctxMenu = null;
          }}
          class="w-full px-3 py-1.5 text-start hover:bg-slate-100 dark:hover:bg-studio-elevated flex items-center gap-2 text-slate-700 dark:text-slate-200"
        >
          <Link2 class="w-3.5 h-3.5 text-slate-400" />
          <span>{studio.isEnglish ? 'Merge with Next' : 'دمج مع التالي'}</span>
        </button>
        <div class="my-1 border-t border-slate-100 dark:border-studio-border"></div>
        <button
          type="button"
          onclick={() => {
            studio.deleteCueByUid(targetCue.uid);
            ctxMenu = null;
          }}
          class="w-full px-3 py-1.5 text-start hover:bg-red-500/10 text-red-500 flex items-center gap-2 font-bold"
        >
          <Trash2 class="w-3.5 h-3.5" />
          <span>{studio.isEnglish ? 'Delete Cue' : 'حذف السطر'}</span>
        </button>
      </div>
    {/if}
  </div>
</section>
