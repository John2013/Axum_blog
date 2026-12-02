import { button, el } from '../utils/dom';

export interface ConfirmOptions {
  title: string;
  message: string;
  confirmLabel?: string;
  cancelLabel?: string;
  danger?: boolean;
}

let dialogCounter = 0;

export function confirmAction(options: ConfirmOptions): Promise<boolean> {
  return new Promise((resolve) => {
    const titleId = `confirm-title-${dialogCounter}`;
    const textId = `confirm-text-${dialogCounter}`;
    dialogCounter += 1;

    const confirmButton = button(
      options.confirmLabel ?? 'Подтвердить',
      `button ${options.danger === false ? 'button--primary' : 'button--danger'}`,
    );
    const cancelButton = button(options.cancelLabel ?? 'Отмена', 'button button--ghost');

    const dialog = el('dialog', {
      className: 'dialog',
      attrs: {
        'aria-labelledby': titleId,
        'aria-describedby': textId,
      },
      children: [
        el('div', {
          className: 'dialog__body',
          children: [
            el('h2', { className: 'dialog__title', text: options.title, attrs: { id: titleId } }),
            el('p', { className: 'dialog__text', text: options.message, attrs: { id: textId } }),
            el('div', {
              className: 'dialog__actions',
              children: [cancelButton, confirmButton],
            }),
          ],
        }),
      ],
    });

    const previousFocus =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;

    function close(value: boolean): void {
      if (dialog.open) {
        dialog.close(value ? 'confirm' : 'cancel');
      }
    }

    confirmButton.addEventListener('click', () => close(true));
    cancelButton.addEventListener('click', () => close(false));
    dialog.addEventListener('cancel', (event) => {
      event.preventDefault();
      close(false);
    });
    dialog.addEventListener('close', () => {
      const confirmed = dialog.returnValue === 'confirm';
      dialog.remove();
      previousFocus?.focus();
      resolve(confirmed);
    });

    document.body.append(dialog);
    dialog.showModal();
    confirmButton.focus();
  });
}
