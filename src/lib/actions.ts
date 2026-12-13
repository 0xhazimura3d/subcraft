import type { Action } from 'svelte/action';

export const clickOutside: Action<HTMLElement, () => void> = (node, callback) => {
  let currentCallback = callback;

  function handlePointerDown(event: MouseEvent) {
    const target = event.target as Node | null;
    if (target && !node.contains(target)) {
      currentCallback();
    }
  }

  document.addEventListener('mousedown', handlePointerDown, true);

  return {
    update(newCallback) {
      currentCallback = newCallback;
    },
    destroy() {
      document.removeEventListener('mousedown', handlePointerDown, true);
    },
  };
};
