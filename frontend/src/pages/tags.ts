import { request } from '../api/client';
import type { Page, TagCount } from '../api/types';
import { createLoadMore, type LoadMoreHandle } from '../components/pagination';
import { showToast } from '../components/toast';
import type { PageHandle } from '../router';
import {
  append,
  clear,
  createEmptyState,
  createErrorState,
  createSkeletonList,
  el,
} from '../utils/dom';
import { getErrorMessage, isAbortError } from '../utils/errors';
import { postCountLabel } from '../utils/format';

const PER_PAGE = 50;

export function createTagsPage(): PageHandle {
  const controller = new AbortController();

  let tags: TagCount[] = [];
  let page = 1;
  let totalPages = 0;
  let initialLoading = true;
  let loadingMore = false;
  let errorMessage: string | null = null;

  const content = el('div', { className: 'tags-page__content' });
  const loadMore: LoadMoreHandle = createLoadMore(() => {
    void loadPage(page + 1, true);
  });

  const section = el('section', {
    className: 'page page--tags',
    children: [
      el('div', {
        className: 'page__header',
        children: [
          el('p', { className: 'eyebrow', text: 'Навигация по темам' }),
          el('h1', { className: 'page__title', text: 'Теги' }),
          el('p', {
            className: 'page__lead',
            text: 'Выберите тему, чтобы увидеть связанные публикации.',
          }),
        ],
      }),
      content,
    ],
  });

  function render(): void {
    clear(content);
    loadMore.setState(page < totalPages, loadingMore);

    if (initialLoading && tags.length === 0) {
      append(content, createSkeletonList(2));
      return;
    }

    if (errorMessage && tags.length === 0) {
      append(
        content,
        createErrorState(errorMessage, () => {
          void loadPage(1, false);
        }),
      );
      return;
    }

    if (tags.length === 0) {
      append(content, createEmptyState('Тегов пока нет', 'Теги появятся вместе с публикациями.'));
      return;
    }

    const grid = el('ul', { className: 'tag-grid', attrs: { 'aria-label': 'Каталог тегов' } });
    for (const tag of tags) {
      const anchor = el('a', {
        className: 'tag-card',
        attrs: { href: `#/?tag=${encodeURIComponent(tag.slug)}` },
        children: [
          el('span', { className: 'tag-card__name', text: tag.name }),
          el('span', { className: 'tag-card__count', text: postCountLabel(tag.post_count) }),
        ],
      });
      append(grid, el('li', { children: [anchor] }));
    }

    append(content, grid, loadMore.element);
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
      const result = await request<Page<TagCount>>(`/api/tags?${query.toString()}`, {
        signal: controller.signal,
      });

      if (appendItems) {
        const known = new Set(tags.map((tag) => tag.id));
        for (const tag of result.items) {
          if (!known.has(tag.id)) {
            known.add(tag.id);
            tags.push(tag);
          }
        }
      } else {
        tags = result.items;
      }

      page = result.page;
      totalPages = result.total_pages;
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
