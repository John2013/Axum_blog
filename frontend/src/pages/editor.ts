import { ApiError, request } from '../api/client';
import type { CreatePostInput, Post, PostStatus, UpdatePostInput } from '../api/types';
import { confirmAction } from '../components/confirm-dialog';
import { createMarkdownPreview, type MarkdownPreviewHandle } from '../components/markdown-preview';
import { showToast } from '../components/toast';
import { currentHref, navigate, type PageContext, type PageHandle } from '../router';
import { authStore } from '../state/store';
import {
  append,
  clear,
  createLoadingState,
  el,
  link,
  setButtonBusy,
} from '../utils/dom';
import {
  applyFieldErrors,
  clearFormErrors,
  getErrorMessage,
  isAbortError,
  isRetryable,
} from '../utils/errors';
import { validatePostForm, type PostFormResult } from '../utils/validation';
import { createForbiddenView, createNotFoundView } from './not-found';

export function createEditorPage(context: PageContext): PageHandle {
  const isNew = context.route.name === 'editorNew';
  const slug = context.route.params.slug ?? '';
  const controller = new AbortController();
  let previewTimer: number | null = null;

  const content = el('div', { className: 'editor-page__content' });
  const section = el('section', { className: 'page page--editor', children: [content] });

  let post: Post | null = null;
  let preview: MarkdownPreviewHandle | null = null;

  function clearPreviewTimer(): void {
    if (previewTimer !== null) {
      window.clearTimeout(previewTimer);
      previewTimer = null;
    }
  }

  function showLoadError(error: unknown): void {
    clear(content);
    const message = getErrorMessage(error);
    const retry = el('button', {
      className: 'button button--secondary',
      text: 'Повторить',
      attrs: { type: 'button' },
    });
    retry.addEventListener('click', () => {
      void loadPost();
    });
    append(
      content,
      el('div', {
        className: 'state state--error',
        attrs: { role: 'alert' },
        children: [
          el('h1', { className: 'state__title', text: 'Не удалось открыть редактор' }),
          el('p', { className: 'state__text', text: message }),
          retry,
        ],
      }),
    );
  }

  async function loadPost(): Promise<void> {
    if (isNew) {
      renderEditor(null);
      return;
    }

    if (slug.length === 0) {
      content.replaceChildren(createNotFoundView());
      return;
    }

    clear(content);
    append(content, createLoadingState('Загружаем пост…'));

    try {
      const loaded = await request<Post>(`/api/posts/${encodeURIComponent(slug)}`, {
        signal: controller.signal,
      });
      if (controller.signal.aborted) {
        return;
      }

      const currentUser = authStore.getState().user;
      if (!currentUser || currentUser.id !== loaded.author.id) {
        content.replaceChildren(createForbiddenView());
        return;
      }
      post = loaded;
      renderEditor(loaded);
    } catch (error) {
      if (isAbortError(error) || controller.signal.aborted) {
        return;
      }
      if (error instanceof ApiError && error.status === 404) {
        content.replaceChildren(createNotFoundView('Пост не найден'));
        return;
      }
      if (error instanceof ApiError && error.status === 403) {
        content.replaceChildren(createForbiddenView());
        return;
      }
      showLoadError(error);
    }
  }

  function renderEditor(current: Post | null): void {
    clearPreviewTimer();
    clear(content);
    preview?.element.remove();

    const titleInput = input('title', 'Заголовок', 'Название поста', 'title-error');
    const bodyTextarea = el('textarea', {
      className: 'textarea editor__body',
      attrs: {
        id: 'body',
        name: 'body',
        rows: '18',
        placeholder: 'Текст в Markdown…',
        'aria-describedby': 'body-error',
      },
    });
    const statusSelect = el('select', {
      className: 'select',
      attrs: { id: 'status', name: 'status', 'aria-describedby': 'status-error' },
      children: [
        el('option', { text: 'Черновик', attrs: { value: 'draft' } }),
        el('option', { text: 'Опубликовать', attrs: { value: 'published' } }),
      ],
    });
    const tagsInput = input(
      'tags',
      'Теги',
      'Через запятую, не больше 10',
      'tags-error',
    );
    const slugInput = input(
      'slug',
      'Slug',
      'Необязательно: hello-world',
      'slug-error',
    );

    titleInput.value = current?.title ?? '';
    bodyTextarea.value = current?.body ?? '';
    statusSelect.value = current?.status ?? 'draft';
    tagsInput.value = current?.tags.map((tag) => tag.name).join(', ') ?? '';

    const previewHandle = createMarkdownPreview();
    preview = previewHandle;
    previewHandle.update(bodyTextarea.value);
    bodyTextarea.addEventListener('input', () => {
      clearPreviewTimer();
      previewTimer = window.setTimeout(() => {
        previewHandle.update(bodyTextarea.value);
      }, 120);
    });

    const formError = el('p', {
      className: 'form__error',
      attrs: { role: 'alert', 'aria-live': 'assertive' },
    });
    const retryButton = el('button', {
      className: 'button button--secondary button--small',
      text: 'Повторить',
      attrs: { type: 'button' },
    });
    retryButton.hidden = true;

    const saveButton = el('button', {
      className: 'button button--primary',
      text: current ? 'Сохранить' : 'Создать пост',
      attrs: { type: 'submit' },
    });
    const cancelHref = current
      ? `#/posts/${encodeURIComponent(current.slug)}`
      : '#/';
    const cancel = link(cancelHref, 'Отмена', 'button button--ghost');

    const actions = el('div', {
      className: 'editor__actions',
      children: [cancel, saveButton],
    });

    if (current) {
      const remove = el('button', {
        className: 'button button--danger-ghost',
        text: 'Удалить пост',
        attrs: { type: 'button' },
      });
      remove.addEventListener('click', () => {
        void deletePost(remove);
      });
      append(actions, remove);
    }

    const form = el('form', {
      className: 'form editor__form',
      attrs: { novalidate: '' },
      children: [
        field('title', 'Заголовок', titleInput, 'title-error'),
        el('div', {
          className: 'editor__workspace',
          children: [
            el('div', {
              className: 'editor__pane',
              children: [
                el('div', {
                  className: 'field',
                  children: [
                    el('label', {
                      className: 'field__label',
                      text: 'Текст поста',
                      attrs: { for: 'body' },
                    }),
                    bodyTextarea,
                    el('p', {
                      className: 'field__error',
                      attrs: { id: 'body-error', 'data-error-for': 'body' },
                    }),
                  ],
                }),
              ],
            }),
            el('div', {
              className: 'editor__pane editor__pane--preview',
              children: [
                el('p', { className: 'field__label', text: 'Превью' }),
                previewHandle.element,
              ],
            }),
          ],
        }),
        el('div', {
          className: 'editor__meta-grid',
          children: [
            field('status', 'Статус', statusSelect, 'status-error'),
            field('tags', 'Теги', tagsInput, 'tags-error'),
            ...(isNew ? [field('slug', 'Slug', slugInput, 'slug-error')] : []),
          ],
        }),
        formError,
        el('div', { className: 'form__status', children: [retryButton] }),
        actions,
      ],
    });

    const controls = Array.from(
      form.querySelectorAll<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>(
        'input, textarea, select',
      ),
    );

    let saving = false;
    retryButton.addEventListener('click', () => {
      form.requestSubmit();
    });

    form.addEventListener('submit', (event) => {
      event.preventDefault();
      if (saving) {
        return;
      }

      clearFormErrors(form);
      formError.textContent = '';
      retryButton.hidden = true;

      const result = validatePostForm({
        title: titleInput.value,
        body: bodyTextarea.value,
        tagsRaw: tagsInput.value,
        slug: slugInput.value,
        isNew,
      });

      if (Object.keys(result.errors).length > 0) {
        applyValidationErrors(form, result);
        return;
      }

      saving = true;
      setButtonBusy(saveButton, true, 'Сохранение…');
      for (const control of controls) {
        control.disabled = true;
      }

      const status: PostStatus =
        statusSelect.value === 'published' ? 'published' : 'draft';

      const requestPromise = current
        ? updatePost(current, result, status)
        : createPost(result, status);

      void requestPromise
        .then((saved) => {
          if (current) {
            post = saved;
            titleInput.value = saved.title;
            bodyTextarea.value = saved.body;
            statusSelect.value = saved.status;
            tagsInput.value = saved.tags.map((tag) => tag.name).join(', ');
            previewHandle.update(saved.body);
            showToast('Изменения сохранены', 'success');
          } else {
            showToast(
              saved.status === 'draft' ? 'Черновик сохранён' : 'Пост опубликован',
              'success',
            );
            navigate(`#/posts/${encodeURIComponent(saved.slug)}`);
          }
        })
        .catch((error: unknown) => {
          if (isAbortError(error)) {
            return;
          }
          if (error instanceof ApiError && error.status === 401) {
            authStore.setReturnTo(currentHref());
            navigate('#/login');
            return;
          }
          if (error instanceof ApiError && error.status === 404) {
            content.replaceChildren(createNotFoundView('Пост не найден'));
            return;
          }
          if (error instanceof ApiError && error.details.length > 0) {
            applyFieldErrors(form, error.details);
            formError.textContent = 'Проверьте выделенные поля.';
          } else if (error instanceof ApiError && error.status === 409) {
            formError.textContent = 'Этот slug уже занят.';
            const slugError = form.querySelector<HTMLElement>('[data-error-for="slug"]');
            if (slugError) {
              slugError.textContent = 'Этот slug уже занят.';
            }
            slugInput.setAttribute('aria-invalid', 'true');
          } else {
            formError.textContent = getErrorMessage(error);
          }
          retryButton.hidden = !isRetryable(error);
        })
        .finally(() => {
          saving = false;
          if (!controller.signal.aborted) {
            setButtonBusy(saveButton, false);
            for (const control of controls) {
              control.disabled = false;
            }
          }
        });
    });

    append(
      content,
      el('div', {
        className: 'page__header',
        children: [
          el('p', { className: 'eyebrow', text: current ? 'Авторский режим' : 'Новая публикация' }),
          el('h1', {
            className: 'page__title',
            text: current ? 'Редактирование поста' : 'Новый пост',
          }),
          el('p', {
            className: 'page__lead',
            text: 'Markdown поддерживается. Черновик виден только вам.',
          }),
        ],
      }),
      form,
    );
  }

  function createPost(result: PostFormResult, status: PostStatus): Promise<Post> {
    const payload: CreatePostInput = {
      title: result.title,
      body: result.body,
      status,
      tags: result.tags,
    };
    if (result.slug) {
      payload.slug = result.slug;
    }
    return request<Post>('/api/posts', {
      method: 'POST',
      body: payload,
      signal: controller.signal,
    });
  }

  function updatePost(
    current: Post,
    result: PostFormResult,
    status: PostStatus,
  ): Promise<Post> {
    const payload: UpdatePostInput = {
      title: result.title,
      body: result.body,
      status,
      tags: result.tags,
    };
    return request<Post>(`/api/posts/${encodeURIComponent(current.slug)}`, {
      method: 'PATCH',
      body: payload,
      signal: controller.signal,
    });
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

  void loadPost();

  return {
    element: section,
    cleanup(): void {
      clearPreviewTimer();
      controller.abort();
      preview = null;
    },
  };
}

function input(name: string, label: string, placeholder: string, errorId: string): HTMLInputElement {
  const element = el('input', {
    className: 'input',
    attrs: {
      id: name,
      name,
      type: 'text',
      placeholder,
      'aria-describedby': errorId,
    },
  });
  element.setAttribute('aria-label', label);
  return element;
}

function field(
  name: string,
  label: string,
  control: HTMLInputElement | HTMLSelectElement,
  errorId: string,
): HTMLElement {
  return el('div', {
    className: 'field',
    children: [
      el('label', { className: 'field__label', text: label, attrs: { for: name } }),
      control,
      el('p', { className: 'field__error', attrs: { id: errorId, 'data-error-for': name } }),
    ],
  });
}

function applyValidationErrors(form: HTMLFormElement, result: PostFormResult): void {
  const details = Object.entries(result.errors).map(([fieldName, message]) => ({
    field: fieldName,
    message,
  }));
  applyFieldErrors(form, details);
  form.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus();
}
