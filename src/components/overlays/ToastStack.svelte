<script lang="ts">
  import { AlertTriangle, CheckCircle2, Info, X, XCircle } from 'lucide-svelte';
  import { studio } from '../../lib/studio.svelte';
</script>

{#if studio.toasts.length > 0}
  <div class="fixed bottom-4 end-4 z-50 flex flex-col gap-2 w-80 max-w-[calc(100vw-2rem)] pointer-events-none">
    {#each studio.toasts as toast (toast.id)}
      <div
        class="studio-popover pointer-events-auto rounded-xl p-3 flex items-start gap-3 text-[13px] {toast.kind === 'error'
          ? 'border-err/40 dark:border-err-dark/40'
          : toast.kind === 'warn'
            ? 'border-warn/40 dark:border-warn-dark/40'
            : toast.kind === 'success'
              ? 'border-ok/40 dark:border-ok-dark/40'
              : 'border-support/35 dark:border-support-dark/35'}"
      >
        <div class="shrink-0 mt-0.5">
          {#if toast.kind === 'error'}
            <XCircle class="w-4 h-4 text-err dark:text-err-dark" strokeWidth={1.5} />
          {:else if toast.kind === 'warn'}
            <AlertTriangle class="w-4 h-4 text-warn dark:text-warn-dark" strokeWidth={1.5} />
          {:else if toast.kind === 'success'}
            <CheckCircle2 class="w-4 h-4 text-ok dark:text-ok-dark" strokeWidth={1.5} />
          {:else}
            <Info class="w-4 h-4 text-support dark:text-support-dark" strokeWidth={1.5} />
          {/if}
        </div>

        <div class="flex-1 min-w-0 space-y-1">
          <div class="font-medium text-ink-light dark:text-ink leading-[1.6]">{toast.title}</div>
          {#if toast.detail}
            <div class="text-xs text-ink-light-secondary dark:text-ink-secondary break-words leading-[1.6]">
              {toast.detail}
            </div>
          {/if}
          {#if toast.actionLabel && toast.onAction}
            <button
              type="button"
              onclick={() => {
                toast.onAction?.();
                studio.dismissToast(toast.id);
              }}
              class="btn-secondary mt-1 h-7 px-2.5 rounded-md font-medium text-xs"
            >
              {toast.actionLabel}
            </button>
          {/if}
        </div>

        <button
          type="button"
          onclick={() => studio.dismissToast(toast.id)}
          class="p-1 rounded text-ink-light-muted dark:text-ink-muted hover:text-ink-light dark:hover:text-ink shrink-0 transition-colors duration-150"
          aria-label="Dismiss notification"
        >
          <X class="w-4 h-4" strokeWidth={1.5} />
        </button>
      </div>
    {/each}
  </div>
{/if}
