import { apiUrl } from '../api/client';
import { authStore } from '../state/store';
import type { RouteName } from '../router';
import { append, button, clear, el, link, setButtonBusy } from '../utils/dom';

export interface HeaderOptions {
  onLogout: () => Promise<void>;
}

export interface HeaderHandle {
  element: HTMLElement;
  setActive: (route: RouteName) => void;
}

const routeForNav: Partial<Record<RouteName, string>> = {
  feed: 'feed',
  post: 'feed',
  tags: 'tags',
  editorNew: 'editor',
  editorEdit: 'editor',
};

export function createHeader(options: HeaderOptions): HeaderHandle {
  const nav = el('nav', {
    className: 'main-nav',
    attrs: { 'aria-label': 'Основная навигация' },
  });
  const feedLink = link('#/', 'Лента', 'main-nav__link');
  const tagsLink = link('#/tags', 'Теги', 'main-nav__link');
  feedLink.dataset['route'] = 'feed';
  tagsLink.dataset['route'] = 'tags';
  append(nav, feedLink, tagsLink);

  const actions = el('div', { className: 'header__actions' });

  const inner = el('div', {
    className: 'site-header__inner container',
    children: [
      link('#/', 'Rust Blog', 'brand'),
      nav,
      actions,
    ],
  });
  const element = el('header', { className: 'site-header', children: [inner] });
  const brand = inner.querySelector<HTMLAnchorElement>('.brand');
  brand?.setAttribute('aria-label', 'Rust Blog — на главную');

  let logoutBusy = false;

  function renderActions(): void {
    clear(actions);
    const state = authStore.getState();

    if (state.status === 'checking') {
      append(actions, el('span', { className: 'header__muted', text: 'Проверка сессии…' }));
      return;
    }

    if (state.status === 'authenticated' && state.user) {
      const newPost = link('#/editor/new', 'Новый пост', 'button button--primary button--small');
      const userLabel = el('span', {
        className: 'header__user',
        text: state.user.username,
        attrs: { title: state.user.email },
      });
      const logout = button('Выйти', 'button button--ghost button--small', () => {
        void handleLogout();
      });

      append(actions, newPost, userLabel, logout);
      return;
    }

    append(
      actions,
      link('#/login', 'Войти', 'button button--ghost button--small'),
      link('#/register', 'Регистрация', 'button button--primary button--small'),
    );
  }

  async function handleLogout(): Promise<void> {
    if (logoutBusy) {
      return;
    }
    logoutBusy = true;
    const target = actions.querySelector<HTMLButtonElement>('button');
    if (target) {
      setButtonBusy(target, true, 'Выход…');
    }
    try {
      await options.onLogout();
    } finally {
      logoutBusy = false;
    }
  }

  const unsubscribe = authStore.subscribe(renderActions);

  function setActive(route: RouteName): void {
    const active = routeForNav[route];
    for (const navLink of nav.querySelectorAll<HTMLAnchorElement>('.main-nav__link')) {
      if (navLink.dataset['route'] === active) {
        navLink.setAttribute('aria-current', 'page');
      } else {
        navLink.removeAttribute('aria-current');
      }
    }
  }

  // Подписка живёт столько же, сколько приложение.
  void unsubscribe;

  return { element, setActive };
}

export function createFooter(): HTMLElement {
  const docs = link(apiUrl('/swagger-ui'), 'Документация API', 'site-footer__link');
  docs.target = '_blank';
  docs.rel = 'noopener noreferrer';

  const inner = el('div', {
    className: 'site-footer__inner container',
    children: [
      el('p', {
        className: 'site-footer__tagline',
        text: 'Rust Blog — спокойный блог о разработке.',
      }),
      docs,
    ],
  });

  return el('footer', { className: 'site-footer', children: [inner] });
}
