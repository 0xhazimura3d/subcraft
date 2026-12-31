<script lang="ts">
  import { Minimize2, PictureInPicture2, Play, Pause, X } from 'lucide-svelte';
  import { studio } from '../../lib/studio.svelte';

  let mediaEl: HTMLVideoElement | null = $state(null);

  let pipRight = $state(24);
  let pipBottom = $state(184);
  let draggingPip = $state(false);
  let dragStartX = 0;
  let dragStartY = 0;
  let origRight = 24;
  let origBottom = 184;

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
  playback, waveform scrubbing, and caption sync stay locked to one clock.
-->
<div
  class={isPip
    ? 'studio-modal fixed z-40 w-[352px] rounded-xl overflow-hidden bg-black flex flex-col [contain:layout_paint]'
    : isDocked
      ? 'shrink-0 border-s border-studio-light-border dark:border-studio-border bg-black flex flex-col [contain:layout_paint]'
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
      class="h-10 px-3 bg-studio-chrome border-b border-studio-border flex items-center justify-between text-xs text-ink-secondary {isPip ? 'cursor-move' : ''}"
    >
      <span class="font-medium truncate">
        {studio.isEnglish ? 'Caption preview' : 'معاينة الترجمة على الفيديو'}
      </span>
      <div class="flex items-center gap-1">
        <button
          type="button"
          onclick={() => (studio.videoPreviewMode = isPip ? 'docked' : 'pip')}
          class="h-7 w-7 rounded-md flex items-center justify-center hover:bg-studio-elevated text-ink-muted hover:text-ink transition-colors duration-150"
          title={isPip
            ? studio.isEnglish
              ? 'Dock pane'
              : 'تثبيت اللوحة'
            : studio.isEnglish
              ? 'Pop out PiP'
              : 'نافذة عائمة'}
          aria-label="Toggle picture-in-picture"
        >
          {#if isPip}
            <Minimize2 class="w-4 h-4" strokeWidth={1.5} />
          {:else}
            <PictureInPicture2 class="w-4 h-4" strokeWidth={1.5} />
          {/if}
        </button>
        <button
          type="button"
          onclick={() => (studio.videoPreviewMode = 'hidden')}
          class="h-7 w-7 rounded-md flex items-center justify-center hover:bg-studio-elevated text-ink-muted hover:text-ink transition-colors duration-150"
          title={studio.isEnglish ? 'Hide video' : 'إخفاء الفيديو'}
          aria-label="Hide video"
        >
          <X class="w-4 h-4" strokeWidth={1.5} />
        </button>
      </div>
    </div>
  {/if}

  <!-- Video Surface + Synchronized Arabic RTL Caption Overlay -->
  <div class="relative flex-1 flex items-center justify-center bg-black overflow-hidden min-h-[192px]">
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
          class="px-3 py-1.5 rounded-md bg-black/82 text-white text-center text-sm font-medium leading-[1.7] max-w-[92%] whitespace-pre-wrap"
        >
          {studio.activeCueDisplayText}
        </div>
      </div>
    {/if}

    {#if showVisibleVideo}
      <button
        type="button"
        onclick={() => studio.togglePlay()}
        class="opacity-0 hover:opacity-100 focus:opacity-100 absolute top-2 end-2 w-8 h-8 rounded-lg bg-black/70 text-white flex items-center justify-center transition-opacity duration-150"
        aria-label="Play or pause video"
      >
        {#if studio.isPlaying}
          <Pause class="w-4 h-4" strokeWidth={1.5} />
        {:else}
          <Play class="w-4 h-4" strokeWidth={1.5} />
        {/if}
      </button>
    {/if}
  </div>
</div>
