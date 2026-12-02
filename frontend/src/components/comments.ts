import { ApiError, apiUrl, request } from '../api/client';
import type { Author, Comment, CommentDeletedEvent, Page } from '../api/types';
import { authStore } from '../state/store';
import { currentHref } from '../router';
import {
  append,
  clear,
  createEmptyState,
  createErrorState,
  createLoadingState,
  el,
  link,
  setButtonBusy,
} from '../utils/dom';
import { getErrorMessage, isAbortError } from '../utils/errors';
import { commentCountLabel } from '../utils/format';
import { validateCommentBody } from '../utils/validation';
import { createCommentItem } from './comment-item';
import { createLoadMore, type LoadMoreHandle } from './pagination';
import { showToast } from './toast';

const PER_PAGE = 20;

export interface CommentsHandle {
  element: HTMLElement;
  cleanup: () => void;
}

interface CommentsState {
  items: Comment[];
  page: number;
  totalPages: number;
  total: number;
  initialLoading: boolean;
  initialError: string | null;
  loadingMore: boolean;
  liveState: 'hidden' | 'connected' | 'reconnecting';
}

export function createComments(slug: string, postAuthorId: number): CommentsHandle {
  const state: CommentsState = {
    items: [],
    page: 1,
    totalPages: 0,
    total: 0,
    initialLoading: true,
    initialError: null,
    loadingMore: false,
    liveState: 'hidden',
  };

  const controller = new AbortController();
  let closed = false;
  let requestVersion = 0;
  let resyncBusy = false;
  let source: EventSource | null = null;

  const title = el('h2', {
    className: 'comments__title',
    text: 'Комментарии',
    attrs: { id: 'comments-title' },
  });
  const count = el('span', { className: 'comments__count', text: '' });
  const live = el('span', {
    className: 'comments__live',
    text: '',
    attrs: { role: 'status', 'aria-live': 'polite' },
  });
  const list = el('div', { className: 'comments__list' });
  const formArea = el('div', { className: 'comments__form-area' });
  const loadMore: LoadMoreHandle = createLoadMore(() => {
    void loadNextPage();
  });

  const header = el('div', {
    className: 'comments__header',
    children: [
      el('div', {
        className: 'comments__heading',
        children: [title, count],
      }),
      live,
    ],
  });

  const element = el('section', {
    className: 'comments',
    attrs: { 'aria-labelledby': 'comments-title' },
    children: [header, formArea, list, el('div', { className: 'comments__more', children: [loadMore.element] })],
  });

  renderHeader();
  renderForm();
  renderList();
  void loadInitial();

  const unsubscribeAuth = authStore.subscribe(() => {
    if (!closed) {
      renderForm();
      renderList();
    }
  });

  function renderHeader(): void {
    count.textContent = commentCountLabel(state.total);
    if (state.liveState === 'hidden') {
      live.hidden = true;
      live.textContent = '';
      live.removeAttribute('data-state');
      return;
    }

    live.hidden = false;
    live.dataset['state'] = state.liveState;
    live.textContent =
      state.liveState === 'reconnecting' ? 'переподключение…' : 'обновления в реальном времени';
  }

  function renderList(): void {
    clear(list);
    loadMore.setState(state.page < state.totalPages, state.loadingMore);

    if (state.initialLoading) {
      append(list, createLoadingState('Загружаем комментарии…'));
      return;
    }

    if (state.initialError) {
      append(
        list,
        createErrorState(state.initialError, () => {
          void loadInitial();
        }),
      );
      return;
    }

    if (state.items.length === 0) {
      append(list, createEmptyState('Комментариев пока нет', 'Начните обсуждение первым.'));
      return;
    }

    const currentUser = authStore.getState().user;
    for (const comment of state.items) {
      const item = createCommentItem({
        comment,
        currentUser,
        postAuthorId,
        onEdit: (target, body) => updateComment(target, body),
        onDelete: (target) => deleteComment(target),
      });
      append(list, item.element);
    }
  }

  function renderForm(): void {
    clear(formArea);
    const currentUser = authStore.getState().user;

    if (!currentUser) {
      const loginLink = link('#/login', 'Войдите, чтобы комментировать', 'comments__login-link');
      loginLink.addEventListener('click', () => {
        authStore.setReturnTo(currentHref());
      });
      append(
        formArea,
        el('p', {
          className: 'comments__login',
          children: ['Хотите присоединиться? ', loginLink],
        }),
      );
      return;
    }

    const fieldId = 'comment-body';
    const errorId = 'comment-body-error';
    const textarea = el('textarea', {
      className: 'textarea comments__textarea',
      attrs: {
        id: fieldId,
        name: 'body',
        rows: '4',
        placeholder: 'Что думаете о посте?',
        'aria-describedby': errorId,
      },
    });
    const error = el('p', {
      className: 'field__error',
      attrs: { id: errorId, role: 'alert', 'aria-live': 'assertive' },
    });
    const submit = el('button', {
      className: 'button button--primary',
      text: 'Отправить',
      attrs: { type: 'submit' },
    });

    const form = el('form', {
      className: 'comments__form',
      attrs: { novalidate: '' },
      children: [
        el('label', { className: 'field__label', text: 'Новый комментарий', attrs: { for: fieldId } }),
        textarea,
        error,
        el('div', { className: 'comments__form-actions', children: [submit] }),
      ],
    });

    let sending = false;

    form.addEventListener('submit', (event) => {
      event.preventDefault();
      if (sending) {
        return;
      }

      const validationError = validateCommentBody(textarea.value);
      if (validationError) {
        error.textContent = validationError;
        textarea.setAttribute('aria-invalid', 'true');
        textarea.focus();
        return;
      }

      sending = true;
      error.textContent = '';
      textarea.removeAttribute('aria-invalid');
      setButtonBusy(submit, true, 'Отправка…');
      textarea.disabled = true;

      void request<Comment>(`/api/posts/${encodeURIComponent(slug)}/comments`, {
        method: 'POST',
        body: { body: textarea.value },
        signal: controller.signal,
      })
        .then((comment) => {
          if (closed) {
            return;
          }
          if (!state.items.some((item) => item.id === comment.id)) {
            state.items.push(comment);
            state.total += 1;
          }
          textarea.value = '';
          renderHeader();
          renderList();
          showToast('Комментарий добавлен', 'success');
        })
        .catch((requestError: unknown) => {
          if (isAbortError(requestError) || closed) {
            return;
          }
          error.textContent = commentErrorMessage(requestError);
        })
        .finally(() => {
          sending = false;
          if (!closed) {
            textarea.disabled = false;
            setButtonBusy(submit, false);
            textarea.focus();
          }
        });
    });

    append(formArea, form);
  }

  async function loadInitial(): Promise<void> {
    state.initialLoading = true;
    state.initialError = null;
    renderList();

    const version = ++requestVersion;
    try {
      const page = await request<Page<Comment>>(commentsPath(1), { signal: controller.signal });
      if (closed || version !== requestVersion) {
        return;
      }
      state.items = page.items;
      state.page = page.page;
      state.totalPages = page.total_pages;
      state.total = page.total;
      state.initialLoading = false;
      renderHeader();
      renderList();
    } catch (error) {
      if (isAbortError(error) || closed || version !== requestVersion) {
        return;
      }
      state.initialLoading = false;
      state.initialError = getErrorMessage(error);
      renderList();
    }
  }

  async function loadNextPage(): Promise<void> {
    if (state.loadingMore || state.initialLoading || state.page >= state.totalPages) {
      return;
    }

    state.loadingMore = true;
    renderList();
    const nextPage = state.page + 1;
    const version = ++requestVersion;

    try {
      const page = await request<Page<Comment>>(commentsPath(nextPage), {
        signal: controller.signal,
      });
      if (closed || version !== requestVersion) {
        return;
      }
      mergeComments(page.items);
      state.page = page.page;
      state.totalPages = page.total_pages;
      state.total = page.total;
      renderHeader();
    } catch (error) {
      if (!isAbortError(error) && !closed) {
        showToast(getErrorMessage(error), 'error');
      }
    } finally {
      state.loadingMore = false;
      if (!closed) {
        renderList();
      }
    }
  }

  async function resync(): Promise<void> {
    if (resyncBusy || closed) {
      return;
    }
    resyncBusy = true;
    const pagesToReload = state.page;
    state.liveState = 'reconnecting';
    renderHeader();

    try {
      const responses: Page<Comment>[] = [];
      for (let pageNumber = 1; pageNumber <= pagesToReload; pageNumber += 1) {
        const response = await request<Page<Comment>>(commentsPath(pageNumber), {
          signal: controller.signal,
        });
        responses.push(response);
      }
      if (closed) {
        return;
      }

      const first = responses[0];
      state.items = [];
      for (const response of responses) {
        mergeComments(response.items);
      }
      if (first) {
        state.page = pagesToReload;
        state.totalPages = first.total_pages;
        state.total = first.total;
      }
      state.liveState = 'connected';
      renderHeader();
      renderList();
    } catch (error) {
      if (!isAbortError(error) && !closed) {
        state.liveState = 'reconnecting';
        renderHeader();
        showToast(getErrorMessage(error), 'error');
      }
    } finally {
      resyncBusy = false;
    }
  }

  async function updateComment(target: Comment, body: string): Promise<Comment> {
    const updated = await request<Comment>(`/api/comments/${target.id}`, {
      method: 'PATCH',
      body: { body },
      signal: controller.signal,
    });
    if (!closed) {
      state.items = state.items.map((item) => (item.id === updated.id ? updated : item));
      renderList();
    }
    return updated;
  }

  async function deleteComment(target: Comment): Promise<void> {
    await request<void>(`/api/comments/${target.id}`, {
      method: 'DELETE',
      signal: controller.signal,
    });
    if (!closed) {
      state.items = state.items.filter((item) => item.id !== target.id);
      state.total = Math.max(0, state.total - 1);
      renderHeader();
      renderList();
      showToast('Комментарий удалён', 'success');
    }
  }

  function mergeComments(comments: readonly Comment[]): void {
    const known = new Set(state.items.map((item) => item.id));
    for (const comment of comments) {
      if (!known.has(comment.id)) {
        known.add(comment.id);
        state.items.push(comment);
      }
    }
  }

  function commentsPath(page: number): string {
    return `/api/posts/${encodeURIComponent(slug)}/comments?page=${page}&per_page=${PER_PAGE}`;
  }

  function connectStream(): void {
    if (closed || typeof EventSource === 'undefined') {
      return;
    }

    source = new EventSource(apiUrl(`/api/posts/${encodeURIComponent(slug)}/comments/events`));
    state.liveState = 'connected';
    renderHeader();

    source.addEventListener('open', () => {
      if (!closed) {
        state.liveState = 'connected';
        renderHeader();
      }
    });

    source.addEventListener('error', () => {
      if (!closed) {
        state.liveState = 'reconnecting';
        renderHeader();
      }
    });

    source.addEventListener('comment.created', (event) => {
      const comment = parseCommentEvent(event);
      if (!comment || closed || state.items.some((item) => item.id === comment.id)) {
        return;
      }
      state.items.push(comment);
      state.total += 1;
      renderHeader();
      renderList();
    });

    source.addEventListener('comment.updated', (event) => {
      const comment = parseCommentEvent(event);
      if (!comment || closed) {
        return;
      }
      let found = false;
      state.items = state.items.map((item) => {
        if (item.id === comment.id) {
          found = true;
          return comment;
        }
        return item;
      });
      if (found) {
        renderList();
      }
    });

    source.addEventListener('comment.deleted', (event) => {
      const deleted = parseDeletedEvent(event);
      if (!deleted || closed) {
        return;
      }
      const before = state.items.length;
      state.items = state.items.filter((item) => item.id !== deleted.id);
      if (state.items.length < before) {
        state.total = Math.max(0, state.total - 1);
        renderHeader();
        renderList();
      }
    });

    source.addEventListener('resync', (event) => {
      event.preventDefault();
      void resync();
    });
  }

  connectStream();

  return {
    element,
    cleanup(): void {
      closed = true;
      requestVersion += 1;
      controller.abort();
      source?.close();
      source = null;
      unsubscribeAuth();
    },
  };
}

function commentErrorMessage(error: unknown): string {
  if (error instanceof ApiError && error.status === 422 && error.details[0]) {
    return 'Комментарий должен быть непустым и не длиннее 5 000 символов.';
  }
  return getErrorMessage(error);
}

function parseCommentEvent(event: Event): Comment | null {
  if (!(event instanceof MessageEvent) || typeof event.data !== 'string') {
    return null;
  }
  try {
    const data: unknown = JSON.parse(event.data);
    return isComment(data) ? data : null;
  } catch {
    return null;
  }
}

function parseDeletedEvent(event: Event): CommentDeletedEvent | null {
  if (!(event instanceof MessageEvent) || typeof event.data !== 'string') {
    return null;
  }
  try {
    const data: unknown = JSON.parse(event.data);
    if (
      isRecord(data) &&
      typeof data['id'] === 'number' &&
      typeof data['post_slug'] === 'string'
    ) {
      return { id: data['id'], post_slug: data['post_slug'] };
    }
    return null;
  } catch {
    return null;
  }
}

function isComment(value: unknown): value is Comment {
  if (!isRecord(value)) {
    return false;
  }
  return (
    typeof value['id'] === 'number' &&
    typeof value['post_slug'] === 'string' &&
    typeof value['body'] === 'string' &&
    typeof value['created_at'] === 'string' &&
    typeof value['updated_at'] === 'string' &&
    isAuthor(value['author'])
  );
}

function isAuthor(value: unknown): value is Author {
  return (
    isRecord(value) &&
    typeof value['id'] === 'number' &&
    typeof value['username'] === 'string'
  );
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}
