import type { PageHandle } from '../router';
import { el, link } from '../utils/dom';

export function createNotFoundView(
  title = 'Страница не найдена',
  description = 'Возможно, ссылка устарела или такой страницы никогда не было.',
): HTMLElement {
  return el('section', {
    className: 'page page--not-found',
    children: [
      el('p', { className: 'eyebrow', text: '404' }),
      el('h1', { className: 'page__title', text: title }),
      el('p', { className: 'page__lead', text: description }),
      el('div', {
        className: 'page__actions',
        children: [link('#/', '← Вернуться к ленте', 'button button--primary')],
      }),
    ],
  });
}

export function createNotFoundPage(): PageHandle {
  return { element: createNotFoundView() };
}

export function createForbiddenView(): HTMLElement {
  return el('section', {
    className: 'page page--not-found',
    children: [
      el('p', { className: 'eyebrow', text: '403' }),
      el('h1', { className: 'page__title', text: 'Нет доступа' }),
      el('p', {
        className: 'page__lead',
        text: 'Этот пост доступен для редактирования только его автору.',
      }),
      el('div', {
        className: 'page__actions',
        children: [link('#/', '← Вернуться к ленте', 'button button--primary')],
      }),
    ],
  });
}


