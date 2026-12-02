import './styles/main.scss';
import { request, setUnauthorizedHandler } from './api/client';
import { createFooter, createHeader } from './components/header';
import { showToast } from './components/toast';
import { navigate, Router, type RouteDefinition, type RouteMatch } from './router';
import { authStore, bootstrapAuth } from './state/store';
import { el } from './utils/dom';
import { getErrorMessage, isAbortError } from './utils/errors';
import { createEditorPage } from './pages/editor';
import { createFeedPage } from './pages/feed';
import { createLoginPage } from './pages/login';
import { createNotFoundPage } from './pages/not-found';
import { createPostPage } from './pages/post';
import { createRegisterPage } from './pages/register';
import { createTagsPage } from './pages/tags';

const appRoot = document.querySelector<HTMLDivElement>('#app');

if (!appRoot) {
  throw new Error('Не найден корневой элемент #app');
}

const root: HTMLDivElement = appRoot;

let starting = false;

function renderBootLoading(): void {
  root.replaceChildren(
    el('main', {
      className: 'boot',
      attrs: { 'aria-busy': 'true' },
      children: [
        el('div', {
          className: 'boot__card',
          children: [
            el('p', { className: 'eyebrow', text: 'Rust Blog' }),
            el('h1', { className: 'boot__title', text: 'Загрузка…' }),
            el('div', {
              className: 'state state--loading',
              attrs: { role: 'status', 'aria-live': 'polite' },
              children: [
                el('span', { className: 'spinner', attrs: { 'aria-hidden': 'true' } }),
                el('p', { className: 'state__text', text: 'Проверяем сессию.' }),
              ],
            }),
          ],
        }),
      ],
    }),
  );
}

function renderBootError(error: unknown): void {
  const retry = el('button', {
    className: 'button button--primary',
    text: 'Повторить',
    attrs: { type: 'button' },
  });
  retry.addEventListener('click', () => {
    void start();
  });

  root.replaceChildren(
    el('main', {
      className: 'boot',
      children: [
        el('div', {
          className: 'boot__card',
          children: [
            el('p', { className: 'eyebrow', text: 'Rust Blog' }),
            el('h1', { className: 'boot__title', text: 'Сервис недоступен' }),
            el('p', { className: 'state__text', text: getErrorMessage(error) }),
            retry,
          ],
        }),
      ],
    }),
  );
}

function handleUnauthorized(): void {
  authStore.clearUser();
  showToast('Сессия истекла. Войдите снова.', 'error');
}

async function logout(): Promise<void> {
  try {
    await request<void>('/api/auth/logout', { method: 'POST' });
  } catch (error) {
    if (!isAbortError(error)) {
      // Сессия могла уже истечь; локальное состояние всё равно очищаем.
    }
  } finally {
    authStore.clearUser();
    authStore.clearReturnTo();
    navigate('#/');
    showToast('Вы вышли из аккаунта', 'success');
  }
}

function guardEditor(match: RouteMatch): string | null {
  if (authStore.getState().status === 'authenticated') {
    return null;
  }
  authStore.setReturnTo(match.href);
  return '#/login';
}

function mountApp(): void {
  const header = createHeader({ onLogout: logout });
  const outlet = el('main', {
    className: 'site-main container',
    attrs: { id: 'main-content', tabindex: '-1' },
  });

  const shell = el('div', {
    className: 'app-shell',
    children: [header.element, outlet, createFooter()],
  });
  root.replaceChildren(shell);

  const routes: RouteDefinition[] = [
    { name: 'feed', render: createFeedPage },
    { name: 'post', render: createPostPage },
    { name: 'tags', render: createTagsPage },
    { name: 'login', render: createLoginPage },
    { name: 'register', render: createRegisterPage },
    { name: 'editorNew', render: createEditorPage, guard: guardEditor },
    { name: 'editorEdit', render: createEditorPage, guard: guardEditor },
    { name: 'notFound', render: createNotFoundPage },
  ];

  const router = new Router({
    outlet,
    routes,
    onRoute: (match) => {
      header.setActive(match.name);
      document.title = titleForRoute(match);
      outlet.focus({ preventScroll: true });
      window.scrollTo({ top: 0, behavior: 'auto' });
    },
  });

  router.start();
}

function titleForRoute(match: RouteMatch): string {
  switch (match.name) {
    case 'feed':
      return match.query.get('tag') ? 'Посты по тегу — Rust Blog' : 'Лента — Rust Blog';
    case 'post':
      return 'Пост — Rust Blog';
    case 'tags':
      return 'Теги — Rust Blog';
    case 'login':
      return 'Вход — Rust Blog';
    case 'register':
      return 'Регистрация — Rust Blog';
    case 'editorNew':
      return 'Новый пост — Rust Blog';
    case 'editorEdit':
      return 'Редактор — Rust Blog';
    case 'notFound':
      return '404 — Rust Blog';
  }
}

async function start(): Promise<void> {
  if (starting) {
    return;
  }
  starting = true;
  renderBootLoading();

  try {
    await bootstrapAuth();
    setUnauthorizedHandler(handleUnauthorized);
    mountApp();
  } catch (error) {
    renderBootError(error);
  } finally {
    starting = false;
  }
}

void start();
