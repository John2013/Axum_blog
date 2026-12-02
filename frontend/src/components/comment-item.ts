import { ApiError } from '../api/client';
import type { Comment, User } from '../api/types';
import { confirmAction } from './confirm-dialog';
import { append, button, clear, el, setButtonBusy } from '../utils/dom';
import { getErrorMessage } from '../utils/errors';
import { formatDateTime } from '../utils/format';
import { validateCommentBody } from '../utils/validation';

export interface CommentItemOptions {
  comment: Comment;
  currentUser: User | null;
  postAuthorId: number;
  onEdit: (comment: Comment, body: string) => Promise<Comment>;
  onDelete: (comment: Comment) => Promise<void>;
}

export interface CommentItemHandle {
  element: HTMLElement;
  update: (comment: Comment) => void;
}

export function createCommentItem(options: CommentItemOptions): CommentItemHandle {
  let comment = options.comment;
  let editing = false;
  let busy = false;
  let errorMessage = '';

  const element = el('article', { className: 'comment' });
  const header = el('header', { className: 'comment__header' });
  const body = el('div', { className: 'comment__body' });
  const actions = el('div', { className: 'comment__actions' });
  const error = el('p', {
    className: 'field__error comment__error',
    attrs: { role: 'alert', 'aria-live': 'assertive' },
  });

  append(element, header, body, error, actions);

  function canEdit(): boolean {
    return options.currentUser !== null && options.currentUser.id === comment.author.id;
  }

  function canDelete(): boolean {
    return (
      options.currentUser !== null &&
      (options.currentUser.id === comment.author.id ||
        options.currentUser.id === options.postAuthorId)
    );
  }

  function render(): void {
    clear(header);
    clear(body);
    clear(actions);

    const author = el('strong', { className: 'comment__author', text: comment.author.username });
    const created = el('time', {
      className: 'comment__date',
      text: formatDateTime(comment.created_at),
    });
    created.dateTime = comment.created_at;

    const edited =
      comment.updated_at !== comment.created_at
        ? el('span', { className: 'comment__edited', text: 'изменён' })
        : null;

    append(
      header,
      author,
      el('span', { className: 'comment__dot', text: '·', attrs: { 'aria-hidden': 'true' } }),
      created,
      edited,
    );

    error.textContent = errorMessage;
    error.hidden = errorMessage.length === 0;

    if (editing) {
      renderEditor();
    } else {
      body.textContent = comment.body;
      renderActions();
    }
  }

  function renderActions(): void {
    if (canEdit()) {
      append(
        actions,
        button('Редактировать', 'button button--ghost button--small', () => {
          editing = true;
          errorMessage = '';
          render();
        }),
      );
    }
    if (canDelete()) {
      append(
        actions,
        button('Удалить', 'button button--danger-ghost button--small', () => {
          void deleteComment();
        }),
      );
    }
  }

  function renderEditor(): void {
    const textarea = el('textarea', {
      className: 'textarea comment__textarea',
      attrs: { rows: '4', 'aria-label': 'Текст комментария' },
    });
    textarea.value = comment.body;
    const textareaError = el('p', {
      className: 'field__error',
      attrs: { role: 'alert', 'aria-live': 'assertive' },
    });
    const save = button('Сохранить', 'button button--primary button--small');
    const cancel = button('Отмена', 'button button--ghost button--small');

    const finish = (): void => {
      editing = false;
      errorMessage = '';
      render();
    };

    cancel.addEventListener('click', finish);
    save.addEventListener('click', () => {
      if (busy) {
        return;
      }
      const validationError = validateCommentBody(textarea.value);
      if (validationError) {
        textareaError.textContent = validationError;
        return;
      }

      busy = true;
      setButtonBusy(save, true, 'Сохранение…');
      cancel.disabled = true;
      textarea.disabled = true;
      textareaError.textContent = '';

      void options
        .onEdit(comment, textarea.value)
        .then((updated) => {
          comment = updated;
          finish();
        })
        .catch((requestError: unknown) => {
          textareaError.textContent = commentErrorMessage(requestError);
          textarea.disabled = false;
          cancel.disabled = false;
          setButtonBusy(save, false);
        })
        .finally(() => {
          busy = false;
        });
    });

    append(
      body,
      textarea,
      textareaError,
      el('div', { className: 'comment__editor-actions', children: [cancel, save] }),
    );
  }

  async function deleteComment(): Promise<void> {
    if (busy) {
      return;
    }
    const confirmed = await confirmAction({
      title: 'Удалить комментарий?',
      message: 'Комментарий будет удалён без возможности восстановления.',
      confirmLabel: 'Удалить',
      danger: true,
    });
    if (!confirmed) {
      return;
    }

    busy = true;
    errorMessage = '';
    render();
    try {
      await options.onDelete(comment);
    } catch (requestError) {
      errorMessage = getErrorMessage(requestError);
      render();
    } finally {
      busy = false;
    }
  }

  render();

  return {
    element,
    update(next: Comment) {
      comment = next;
      editing = false;
      errorMessage = '';
      render();
    },
  };
}

function commentErrorMessage(error: unknown): string {
  if (error instanceof ApiError && error.status === 422 && error.details[0]) {
    return 'Комментарий должен быть непустым и не длиннее 5 000 символов.';
  }
  return getErrorMessage(error);
}
