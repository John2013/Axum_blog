import { request } from '../api/client';
import type { Page, Post } from '../api/types';
import { createPostCard } from '../components/post-card';
import { createLoadMore, type LoadMoreHandle } from '../components/pagination';
import { showToast } from '../components/toast';
import { navigate, type PageContext, type PageHandle } from '../router';
import {
  append,
  button,
  clear,
  createEmptyState,
  createErrorState,
  createSkeletonList,
  el,
} from '../utils/dom';
import { getErrorMessage, isAbortError } from '../utils/errors';
import { postCountLabel } from '../utils/format';

const PER_PAGE = 20;

export function createFeedPage(context: PageContext): PageHandle {
  const tag = (context.route.query.get('tag') ?? '').trim();
  const controller = new AbortController();

  let posts: Post[] = [];
  let page = 1;
  let totalPages = 0;
  let total = 0;
  let initialLoading = true;
  let loadingMore = false;
  let errorMessage: string | null = null;

  const heading = el('div', {
    className: 'page__header',
    children: [
      el('p', { className: 'eyebrow', text: 'Читайте и обсуждайте' }),
      el('h1', { className: 'page__title', text: tag ? 'Посты по тегу' : 'Лента' }),
      el('p', {
        className: 'page__lead',
        text: tag
          ? 'Материалы, отмеченные выбранным тегом.'
          : 'Свежие публикации сообщества Rust Blog.',
      }),
    ],
  });

  const controls = el('div', { className: 'feed__controls' });
  if (tag) {
    const chip = button(`Тег: ${tag} ×`, 'chip chip--removable', () => {
      navigate('#/');
    });
    chip.setAttribute('aria-label', `Сбросить фильтр по тегу ${tag}`);
    append(controls, chip);
  }

  const content = el('div', { className: 'feed__content' });
  const loadMore: LoadMoreHandle = createLoadMore(() => {
    void loadPage(page + 1, true);
  });

  const section = el('section', {
    className: 'page page--feed',
    children: [heading, controls, content],
  });

  function render(): void {
    clear(content);
    loadMore.setState(page < totalPages, loadingMore);

    if (initialLoading && posts.length === 0) {
      append(content, createSkeletonList(3));
      return;
    }

    if (errorMessage && posts.length === 0) {
      append(
        content,
        createErrorState(errorMessage, () => {
          void loadPage(1, false);
        }),
      );
      return;
    }

    if (posts.length === 0) {
      append(
        content,
        createEmptyState(
          tag ? 'По этому тегу постов пока нет' : 'Постов пока нет',
          tag ? 'Попробуйте снять фильтр или выбрать другой тег.' : 'Первые публикации появятся здесь.',
        ),
      );
      return;
    }

    append(
      content,
      el('p', {
        className: 'feed__summary',
        text: postCountLabel(total),
        attrs: { 'aria-live': 'polite' },
      }),
    );

    const list = el('div', { className: 'post-list' });
    for (const post of posts) {
      append(list, createPostCard(post));
    }
    append(content, list, loadMore.element);
  }

  async function loadPage(targetPage: number, appendItems: boolean): Promise<void> {
    if (loadingMore) {
      return;
    }

    if (appendItems) {
      loadingMore = true;
    } else {
      initialLoading = true;
      errorMessage = null;
    }
    render();

    try {
      const query = new URLSearchParams({
        page: String(targetPage),
        per_page: String(PER_PAGE),
      });
      if (tag) {
        query.set('tag', tag);
      }

      const result = await request<Page<Post>>(`/api/posts?${query.toString()}`, {
        signal: controller.signal,
      });

      if (appendItems) {
        const known = new Set(posts.map((post) => post.id));
        for (const post of result.items) {
          if (!known.has(post.id)) {
            known.add(post.id);
            posts.push(post);
          }
        }
      } else {
        posts = result.items;
      }

      page = result.page;
      totalPages = result.total_pages;
      total = result.total;
      initialLoading = false;
    } catch (error) {
      if (isAbortError(error)) {
        return;
      }
      if (appendItems) {
        showToast(getErrorMessage(error), 'error');
      } else {
        errorMessage = getErrorMessage(error);
        initialLoading = false;
      }
    } finally {
      loadingMore = false;
      if (!controller.signal.aborted) {
        render();
      }
    }
  }

  render();
  void loadPage(1, false);

  return {
    element: section,
    cleanup(): void {
      controller.abort();
    },
  };
}
