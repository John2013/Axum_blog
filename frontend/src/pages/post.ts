import { ApiError, request } from '../api/client';
import type { Post } from '../api/types';
import { confirmAction } from '../components/confirm-dialog';
import { createComments, type CommentsHandle } from '../components/comments';
import { showToast } from '../components/toast';
import { navigate, type PageContext, type PageHandle } from '../router';
import { authStore } from '../state/store';
import {
  append,
  clear,
  createErrorState,
  createLoadingState,
  el,
  link,
  setButtonBusy,
} from '../utils/dom';
import { getErrorMessage, isAbortError } from '../utils/errors';
import { formatDate } from '../utils/format';
import { renderMarkdownInto } from '../utils/markdown';
import { createForbiddenView, createNotFoundView } from './not-found';

export function createPostPage(context: PageContext): PageHandle {
  const slug = context.route.params.slug ?? '';
  const controller = new AbortController();

  let post: Post | null = null;
  let loading = true;
  let errorMessage: string | null = null;
  let comments: CommentsHandle | null = null;

  const content = el('div', { className: 'post-page__content' });
  const article = el('article', { className: 'page page--post', children: [content] });

  const unsubscribeAuth = authStore.subscribe(() => {
    updateAuthorActions();
  });

  function render(): void {
    clear(content);
    comments?.cleanup();
    comments = null;

    if (loading) {
      append(content, createLoadingState('Загружаем пост…'));
      return;
    }

    if (!post) {
      append(
        content,
        errorMessage
          ? createErrorState(errorMessage, () => {
              void load();
            })
          : createNotFoundView(),
      );
      return;
    }

    const currentPost = post;
    const header = el('header', { className: 'post-page__header' });

    const meta = el('div', { className: 'post-page__meta' });
    append(
      meta,
      el('span', { className: 'post-page__author', text: currentPost.author.username }),
      el('span', { className: 'post-page__dot', text: '·', attrs: { 'aria-hidden': 'true' } }),
    );

    const date = el('time', {
      className: 'post-page__date',
      text: formatDate(currentPost.published_at ?? currentPost.created_at),
    });
    date.dateTime = currentPost.published_at ?? currentPost.created_at;
    append(meta, date);

    if (currentPost.status === 'draft') {
      append(meta, el('span', { className: 'badge badge--draft', text: 'Черновик' }));
    }

    const title = el('h1', { className: 'post-page__title', text: currentPost.title });

    const tagList = el('ul', {
      className: 'tag-list',
      attrs: { 'aria-label': 'Теги поста' },
    });
    for (const tag of currentPost.tags) {
      append(
        tagList,
        el('li', {
          children: [
            el('a', {
              className: 'tag tag--link',
              text: tag.name,
              attrs: { href: `#/?tag=${encodeURIComponent(tag.slug)}` },
            }),
          ],
        }),
      );
    }

    const actions = el('div', { className: 'post-page__actions' });

    append(header, meta, title, tagList, actions);
    append(
      content,
      header,
      el('div', { className: 'prose post-page__body' }),
    );

    const body = content.querySelector<HTMLElement>('.post-page__body');
    if (body) {
      renderMarkdownInto(body, currentPost.body);
    }

    updateAuthorActions(actions);

    if (currentPost.status === 'published') {
      comments = createComments(currentPost.slug, currentPost.author.id);
      append(content, comments.element);
    } else {
      append(
        content,
        el('p', {
          className: 'post-page__draft-note',
          text: 'Комментарии станут доступны после публикации поста.',
        }),
      );
    }
  }

  function updateAuthorActions(target?: HTMLElement): void {
    const container =
      target ?? content.querySelector<HTMLElement>('.post-page__actions');
    if (!container || !post) {
      return;
    }

    clear(container);
    const user = authStore.getState().user;
    if (!user || user.id !== post.author.id) {
      return;
    }

    const edit = link(
      `#/editor/${encodeURIComponent(post.slug)}`,
      'Редактировать',
      'button button--secondary',
    );
    const remove = el('button', {
      className: 'button button--danger',
      text: 'Удалить',
      attrs: { type: 'button' },
    });
    remove.addEventListener('click', () => {
      void deletePost(remove);
    });

    append(container, edit, remove);
  }

  async function deletePost(target: HTMLButtonElement): Promise<void> {
    if (!post) {
      return;
    }
    const confirmed = await confirmAction({
      title: 'Удалить пост?',
      message: 'Пост и все его комментарии будут удалены без возможности восстановления.',
      confirmLabel: 'Удалить пост',
      danger: true,
    });
    if (!confirmed) {
      return;
    }

    setButtonBusy(target, true, 'Удаление…');
    try {
      await request<void>(`/api/posts/${encodeURIComponent(post.slug)}`, {
        method: 'DELETE',
        signal: controller.signal,
      });
      showToast('Пост удалён', 'success');
      navigate('#/');
    } catch (error) {
      if (!isAbortError(error)) {
        showToast(getErrorMessage(error), 'error');
        setButtonBusy(target, false);
      }
    }
  }

  async function load(): Promise<void> {
    loading = true;
    errorMessage = null;
    render();

    try {
      post = await request<Post>(`/api/posts/${encodeURIComponent(slug)}`, {
        signal: controller.signal,
      });
      loading = false;
    } catch (error) {
      if (isAbortError(error)) {
        return;
      }
      loading = false;
      if (error instanceof ApiError && error.status === 404) {
        post = null;
        errorMessage = null;
        content.replaceChildren(createNotFoundView('Пост не найден'));
        return;
      }
      if (error instanceof ApiError && error.status === 403) {
        post = null;
        errorMessage = null;
        content.replaceChildren(createForbiddenView());
        return;
      }
      errorMessage = getErrorMessage(error);
      post = null;
    }
    render();
  }

  void load();

  return {
    element: article,
    cleanup(): void {
      controller.abort();
      unsubscribeAuth();
      comments?.cleanup();
      comments = null;
    },
  };
}
