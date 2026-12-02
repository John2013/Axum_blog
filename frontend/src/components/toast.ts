import { el } from '../utils/dom';

export type ToastKind = 'success' | 'error' | 'info';

let container: HTMLElement | null = null;

function getContainer(): HTMLElement {
  if (container && container.isConnected) {
    return container;
  }

  container = el('div', {
    className: 'toast-stack',
    attrs: { 'aria-live': 'polite', 'aria-atomic': 'false' },
  });
  document.body.append(container);
  return container;
}

export function showToast(message: string, kind: ToastKind = 'success'): void {
  const toast = el('div', {
    className: `toast toast--${kind}`,
    text: message,
    attrs: { role: kind === 'error' ? 'alert' : 'status' },
  });

  getContainer().append(toast);

  window.setTimeout(() => {
    toast.classList.add('toast--leaving');
    window.setTimeout(() => {
      toast.remove();
    }, 220);
  }, 4_200);
}
