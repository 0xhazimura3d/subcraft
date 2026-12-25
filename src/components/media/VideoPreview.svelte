<script lang="ts">
  import { Minimize2, PictureInPicture2, Play, Pause, X } from 'lucide-svelte';
  import { studio } from '../../lib/studio.svelte';

  let mediaEl: HTMLVideoElement | null = $state(null);

  // Draggable PiP offset
  let pipRight = $state(24);
  let pipBottom = $state(180);
  let draggingPip = $state(false);
  let dragStartX = 0;
  let dragStartY = 0;
  let origRight = 24;
  let origBottom = 180;

  $effect(() => {
    studio.bindMediaElement(mediaEl);
  });

  function startPipDrag(e: PointerEvent) {
    draggingPip = true;
    dragStartX = e.clientX;
    dragStartY = e.clientY;
    origRight = pipRight;
    origBottom = pipBottom;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function movePipDrag(e: PointerEvent) {
    if (!draggingPip) return;
    pipRight = Math.max(12, origRight - (e.clientX - dragStartX));
    pipBottom = Math.max(12, origBottom - (e.clientY - dragStartY));
  }

  function endPipDrag() {
    draggingPip = false;
  }

  const showVisibleVideo = $derived(
    Boolean(studio.mediaUrl) && studio.hasVideo && studio.videoPreviewMode !== 'hidden'
  );
  const isPip = $derived(showVisibleVideo && studio.videoPreviewMode === 'pip');
  const isDocked = $derived(showVisibleVideo && studio.videoPreviewMode === 'docked');
</script>

<!--
  Single unified HTML5 <video> element for BOTH audio-only and video files so
  playback, waveform scrubbing, and caption sync stay 100% locked to one clock.
-->
<div
  class={isPip
    ? 'fixed z-40 w-[340px] rounded-2xl overflow-hidden shadow-2xl border border-slate-700/80 bg-black flex flex-col [contain:layout_paint]'
    : isDocked
      ? 'shrink-0 border-s border-studio-light-border dark:border-studio-border bg-black/95 flex flex-col [contain:layout_paint]'
      : 'pointer-events-none fixed -left-[9999px] top-0 w-px h-px opacity-0 overflow-hidden'}
  style={isPip
    ? `right: ${pipRight}px; bottom: ${pipBottom}px;`
    : isDocked
      ? `width: ${studio.videoPaneWidth}px;`
      : ''}
>
  {#if showVisibleVideo}
    <!-- Video Header Bar -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      onpointerdown={isPip ? startPipDrag : undefined}
      onpointermove={isPip ? movePipDrag : undefined}
      onpointerup={isPip ? endPipDrag : undefined}
      class="h-8 px-2.5 bg-studio-chrome/95 border-b border-studio-border flex items-center justify-between text-[11px] text-slate-300 {isPip ? 'cursor-move' : ''}"
    >
      <span class="font-bold truncate">
        {studio.isEnglish ? 'YouTube Caption Preview' : 'معاينة الترجمة على الفيديو'}
      </span>
      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={() => (studio.videoPreviewMode = isPip ? 'docked' : 'pip')}
          class="p-1 rounded hover:bg-studio-elevated text-slate-400 hover:text-white transition"
          title={isPip
            ? studio.isEnglish
              ? 'Dock pane'
              : 'تثبيت اللوحة'
            : studio.isEnglish
              ? 'Pop out PiP'
              : 'نافذة عائمة PiP'}
        >
          {#if isPip}
            <Minimize2 class="w-3.5 h-3.5" />
          {:else}
            <PictureInPicture2 class="w-3.5 h-3.5" />
          {/if}
        </button>
        <button
          type="button"
          onclick={() => (studio.videoPreviewMode = 'hidden')}
          class="p-1 rounded hover:bg-studio-elevated text-slate-400 hover:text-white transition"
          title={studio.isEnglish ? 'Hide video' : 'إخفاء الفيديو'}
        >
          <X class="w-3.5 h-3.5" />
        </button>
      </div>
    </div>
  {/if}

  <!-- Video Surface + Synchronized YouTube-Style Arabic RTL Caption Overlay -->
  <div class="relative flex-1 flex items-center justify-center bg-black overflow-hidden min-h-[190px]">
    <!-- svelte-ignore a11y_media_has_caption -->
    <video
      bind:this={mediaEl}
      src={studio.mediaUrl || undefined}
      preload="auto"
      playsinline
      onclick={() => studio.togglePlay()}
      onloadedmetadata={() => studio.onMediaMetadataLoaded()}
      oncanplay={() => studio.onMediaCanPlay()}
      onseeking={() => studio.onMediaSeeking()}
      onseeked={() => studio.onMediaSeeked()}
      onwaiting={() => studio.onMediaWaiting()}
      onstalled={() => studio.onMediaStalled()}
      onplay={() => studio.onMediaPlay()}
      onpause={() => studio.onMediaPause()}
      onended={() => studio.onMediaEnded()}
      onerror={() => studio.onMediaError()}
      class="w-full h-full max-h-[360px] object-contain cursor-pointer"
    ></video>

    {#if showVisibleVideo && studio.activeCueDisplayText}
      <div class="pointer-events-none absolute inset-x-3 bottom-4 flex justify-center">
        <div
          dir="auto"
          class="px-3 py-1.5 rounded-md bg-black/82 text-white text-center text-xs sm:text-sm font-bold leading-[1.7] shadow-lg max-w-[92%] whitespace-pre-wrap"
        >
          {studio.activeCueDisplayText}
        </div>
      </div>
    {/if}

    {#if showVisibleVideo}
      <button
        type="button"
        onclick={() => studio.togglePlay()}
        class="opacity-0 hover:opacity-100 focus:opacity-100 absolute top-2 end-2 w-8 h-8 rounded-full bg-black/65 text-white flex items-center justify-center transition"
        aria-label="Play or pause video"
      >
        {#if studio.isPlaying}
          <Pause class="w-4 h-4" />
        {:else}
          <Play class="w-4 h-4 translate-x-0.5" />
        {/if}
      </button>
    {/if}
  </div>
</div>
