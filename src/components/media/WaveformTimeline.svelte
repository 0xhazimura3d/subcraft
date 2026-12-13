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
  import { formatPlayerTime, roundMs } from '../../lib/srt';
  import { studio } from '../../lib/studio.svelte';
  import type { Cue } from '../../lib/types';

  let containerEl: HTMLDivElement | null = $state(null);
  let canvasEl: HTMLCanvasElement | null = $state(null);
  let scrollLeft = $state(0);
  let viewportWidth = $state(800);
  let canvasHeight = $state(112);

  // Drag state
  type DragMode =
    | null
    | { kind: 'scrub' }
    | {
        kind: 'edge';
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

  const totalWidthPx = $derived(Math.max(viewportWidth, Math.ceil(effectiveDuration * studio.waveformZoom)));

  function timeToX(t: number): number {
    return t * studio.waveformZoom - scrollLeft;
  }

  function xToTime(x: number): number {
    return Math.max(0, (x + scrollLeft) / studio.waveformZoom);
  }

  function clampScroll(next: number): number {
    const maxScroll = Math.max(0, totalWidthPx - viewportWidth);
    return Math.max(0, Math.min(maxScroll, next));
  }

  function hitTestEdge(clientX: number): {
    cue: Cue;
    index: number;
    edge: 'start' | 'end';
  } | null {
    if (!canvasEl) return null;
    const rect = canvasEl.getBoundingClientRect();
    const x = clientX - rect.left;
    const cues = studio.cues;
    for (let i = 0; i < cues.length; i++) {
      const c = cues[i];
      const sx = timeToX(c.start);
      const ex = timeToX(c.end);
      if (ex < -20 || sx > viewportWidth + 20) continue;
      if (Math.abs(x - sx) <= EDGE_HIT_PX) return { cue: c, index: i, edge: 'start' };
      if (Math.abs(x - ex) <= EDGE_HIT_PX) return { cue: c, index: i, edge: 'end' };
    }
    return null;
  }

  function findCueAtX(x: number): { cue: Cue; index: number } | null {
    const t = xToTime(x);
    const cues = studio.cues;
    for (let i = 0; i < cues.length; i++) {
      if (t >= cues[i].start && t <= cues[i].end) {
        return { cue: cues[i], index: i };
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
      const edgeHit = hitTestEdge(e.clientX);
      if (edgeHit) {
        const prev = studio.cues[edgeHit.index - 1];
        const next = studio.cues[edgeHit.index + 1];
        dragMode = {
          kind: 'edge',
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

    dragMode = { kind: 'scrub' };
    studio.seekTo(xToTime(x));
    canvasEl.setPointerCapture(e.pointerId);
  }

  function onPointerMove(e: PointerEvent) {
    if (!canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;

    if (!dragMode) {
      if (y > RULER_H && hitTestEdge(e.clientX)) {
        hoverCursor = 'ew-resize';
      } else {
        hoverCursor = 'pointer';
      }
      return;
    }

    const t = roundMs(xToTime(x));
    if (dragMode.kind === 'scrub') {
      studio.seekTo(t);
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
    if (dragMode.kind === 'edge') {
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
    const rect = canvasEl.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const t = roundMs(xToTime(x));
    const existing = findCueAtX(x);
    if (existing) {
      studio.playCueSegment(existing.cue);
      return;
    }

    // Insert a new cue in the clicked gap, bounded by neighbors
    let prevEnd = 0;
    let nextStart = effectiveDuration;
    for (const c of studio.cues) {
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
    const rect = canvasEl.getBoundingClientRect();
    const x = e.clientX - rect.left;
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
      const rect = canvasEl.getBoundingClientRect();
      const cursorX = e.clientX - rect.left;
      const anchorTime = xToTime(cursorX);
      const factor = e.deltaY < 0 ? 1.18 : 0.84;
      const nextZoom = Math.round(Math.max(10, Math.min(260, studio.waveformZoom * factor)));
      studio.waveformZoom = nextZoom;
      scrollLeft = clampScroll(anchorTime * nextZoom - cursorX);
    } else {
      const delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
      scrollLeft = clampScroll(scrollLeft + delta);
    }
  }

  function drawFrame() {
    const canvas = canvasEl;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const w = viewportWidth;
    const h = canvasHeight;
    if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
      canvas.width = Math.floor(w * dpr);
      canvas.height = Math.floor(h * dpr);
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const isDark = studio.isDark;
    const zoom = studio.waveformZoom;
    const curTime = studio.mediaElement ? studio.mediaElement.currentTime : studio.currentTime;

    // Auto-follow playhead while playing
    if (studio.isPlaying && studio.waveformAutoScroll && !dragMode) {
      const playX = curTime * zoom - scrollLeft;
      if (playX > w * 0.8 || playX < 0) {
        scrollLeft = clampScroll(curTime * zoom - w * 0.25);
      }
    }

    // 1. Background
    ctx.fillStyle = isDark ? '#0c0f16' : '#f1f5f9';
    ctx.fillRect(0, 0, w, h);

    // Ruler strip
    ctx.fillStyle = isDark ? '#121622' : '#e2e8f0';
    ctx.fillRect(0, 0, w, RULER_H);
    ctx.strokeStyle = isDark ? '#252c3d' : '#cbd5e1';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, RULER_H + 0.5);
    ctx.lineTo(w, RULER_H + 0.5);
    ctx.stroke();

    // 2. Time Ruler Ticks
    const tickStep =
      zoom >= 140 ? 1 : zoom >= 70 ? 2 : zoom >= 35 ? 5 : zoom >= 18 ? 10 : 30;
    const startSec = Math.floor(scrollLeft / zoom / tickStep) * tickStep;
    const endSec = Math.ceil((scrollLeft + w) / zoom);

    ctx.font = '600 10px "JetBrains Mono", monospace';
    ctx.fillStyle = isDark ? '#64748b' : '#475569';
    ctx.textBaseline = 'middle';

    for (let s = Math.max(0, startSec); s <= endSec; s += tickStep) {
      const x = Math.round(s * zoom - scrollLeft) + 0.5;
      ctx.strokeStyle = isDark ? 'rgba(148,163,184,0.16)' : 'rgba(15,23,42,0.12)';
      ctx.beginPath();
      ctx.moveTo(x, RULER_H - 6);
      ctx.lineTo(x, h);
      ctx.stroke();
      ctx.fillText(formatPlayerTime(s), x + 4, RULER_H / 2 + 0.5);
    }

    // 3. Subtitle Cue Regions
    const cues = studio.cues;
    const waveTop = RULER_H + 2;
    const waveH = h - waveTop - 2;

    for (let i = 0; i < cues.length; i++) {
      const c = cues[i];
      const x1 = c.start * zoom - scrollLeft;
      const x2 = c.end * zoom - scrollLeft;
      if (x2 < 0 || x1 > w) continue;

      const next = cues[i + 1];
      const hasOverlap = Boolean(next && c.end > next.start + 0.001);
      const isSelected = studio.selectedUid === c.uid;
      const isActive = studio.activeUid === c.uid;

      const drawX = Math.max(0, x1);
      const drawW = Math.max(2, Math.min(w, x2) - drawX);

      ctx.fillStyle = hasOverlap
        ? 'rgba(239, 68, 68, 0.22)'
        : isSelected
          ? 'rgba(59, 130, 246, 0.25)'
          : isActive
            ? 'rgba(16, 185, 129, 0.22)'
            : isDark
              ? 'rgba(59, 130, 246, 0.11)'
              : 'rgba(37, 99, 235, 0.12)';
      ctx.fillRect(drawX, waveTop, drawW, waveH);

      // Edge handles
      ctx.fillStyle = hasOverlap
        ? '#ef4444'
        : isSelected
          ? '#60a5fa'
          : isDark
            ? 'rgba(96, 165, 250, 0.55)'
            : 'rgba(37, 99, 235, 0.55)';
      if (x1 >= 0 && x1 <= w) ctx.fillRect(x1, waveTop, 2, waveH);
      if (x2 >= 0 && x2 <= w) ctx.fillRect(x2 - 2, waveTop, 2, waveH);

      // Cue label when wide enough
      if (drawW > 36) {
        ctx.save();
        ctx.beginPath();
        ctx.rect(drawX + 4, waveTop + 2, drawW - 8, 18);
        ctx.clip();
        ctx.font = '700 10px "Cairo", sans-serif';
        ctx.fillStyle = isDark ? '#e2e8f0' : '#0f172a';
        ctx.textBaseline = 'top';
        const snippet = `#${c.id} ${c.text.slice(0, 32)}`;
        ctx.fillText(snippet, drawX + 5, waveTop + 3);
        ctx.restore();
      }
    }

    // 4. Waveform Min/Max Amplitude Bars
    const peaks = studio.waveformPeaks;
    const midY = waveTop + waveH * 0.56;
    const maxAmp = waveH * 0.36;

    // Center baseline
    ctx.strokeStyle = isDark ? 'rgba(148,163,184,0.18)' : 'rgba(15,23,42,0.14)';
    ctx.beginPath();
    ctx.moveTo(0, midY);
    ctx.lineTo(w, midY);
    ctx.stroke();

    if (peaks && peaks.bucketCount > 0) {
      const pps = peaks.peaksPerSec;
      const playX = curTime * zoom - scrollLeft;
      const barStep = 2;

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

        ctx.fillStyle =
          px <= playX
            ? '#3b82f6'
            : isDark
              ? 'rgba(148, 163, 184, 0.45)'
              : 'rgba(71, 85, 105, 0.45)';
        ctx.fillRect(px, yTop, 1.5, barH);
      }
    }

    // 5. Playhead Needle
    const playheadX = curTime * zoom - scrollLeft;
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

  onMount(() => {
    let raf = 0;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        viewportWidth = Math.max(200, Math.floor(entry.contentRect.width));
        canvasHeight = Math.max(88, Math.floor(entry.contentRect.height));
      }
    });
    if (containerEl) ro.observe(containerEl);

    const loop = () => {
      drawFrame();
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);

    return () => {
      cancelAnimationFrame(raf);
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
        {formatPlayerTime(studio.currentTime)}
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
