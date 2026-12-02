import { ApiError, request } from '../api/client';
import type { User } from '../api/types';
import { showToast } from '../components/toast';
import { navigate, type PageHandle } from '../router';
import { authStore } from '../state/store';
import { el, link, setButtonBusy } from '../utils/dom';
import { applyFieldErrors, getErrorMessage } from '../utils/errors';
import { validateLoginForm } from '../utils/validation';

export function createLoginPage(): PageHandle {
  const formError = el('p', {
    className: 'form__error',
    attrs: { role: 'alert', 'aria-live': 'assertive' },
  });

  const loginInput = el('input', {
    className: 'input',
    attrs: {
      id: 'login',
      name: 'login',
      type: 'text',
      autocomplete: 'username',
      required: '',
      'aria-describedby': 'login-error',
    },
  });
  const passwordInput = el('input', {
    className: 'input',
    attrs: {
      id: 'password',
      name: 'password',
      type: 'password',
      autocomplete: 'current-password',
      required: '',
      'aria-describedby': 'password-error',
    },
  });

  const submit = el('button', {
    className: 'button button--primary button--wide',
    text: 'Войти',
    attrs: { type: 'submit' },
  });

  const form = el('form', {
    className: 'form auth-form',
    attrs: { novalidate: '' },
    children: [
      field('login', 'Логин', 'Username или email', loginInput, 'login-error'),
      field('password', 'Пароль', 'Ваш пароль', passwordInput, 'password-error'),
      formError,
      submit,
    ],
  });

  const section = el('section', {
    className: 'page page--auth',
    children: [
      el('div', {
        className: 'auth-card',
        children: [
          el('p', { className: 'eyebrow', text: 'С возвращением' }),
          el('h1', { className: 'page__title', text: 'Вход' }),
          el('p', {
            className: 'page__lead',
            text: 'Войдите, чтобы писать посты и участвовать в обсуждениях.',
          }),
          form,
          el('p', {
            className: 'auth-card__switch',
            children: ['Нет аккаунта? ', link('#/register', 'Зарегистрироваться')],
          }),
        ],
      }),
    ],
  });

  let busy = false;

  form.addEventListener('submit', (event) => {
    event.preventDefault();
    if (busy) {
      return;
    }

    formError.textContent = '';
    const errors = validateLoginForm(loginInput.value, passwordInput.value);
    const details = Object.entries(errors).map(([fieldName, message]) => ({
      field: fieldName,
      message,
    }));
    if (details.length > 0) {
      applyFieldErrors(form, details);
      focusFirstInvalid(form);
      return;
    }

    busy = true;
    setButtonBusy(submit, true, 'Вход…');
    const login = loginInput.value.trim();

    void request<User>('/api/auth/login', {
      method: 'POST',
      body: { login, password: passwordInput.value },
      notifyUnauthorized: false,
    })
      .then((user) => {
        authStore.setUser(user);
        showToast(`Добро пожаловать, ${user.username}`, 'success');
        const returnTo = authStore.takeReturnTo();
        navigate(returnTo ?? '#/');
      })
      .catch((error: unknown) => {
        if (error instanceof ApiError && error.status === 401) {
          formError.textContent = 'Неверный логин или пароль.';
          passwordInput.focus();
          return;
        }
        if (error instanceof ApiError && error.details.length > 0) {
          applyFieldErrors(form, error.details);
          focusFirstInvalid(form);
          return;
        }
        formError.textContent = getErrorMessage(error);
      })
      .finally(() => {
        busy = false;
        setButtonBusy(submit, false);
      });
  });

  if (authStore.getState().status === 'authenticated') {
    const returnTo = authStore.takeReturnTo();
    navigate(returnTo ?? '#/');
  }

  return { element: section };
}

function field(
  name: string,
  label: string,
  placeholder: string,
  input: HTMLInputElement,
  errorId: string,
): HTMLElement {
  input.placeholder = placeholder;
  return el('div', {
    className: 'field',
    children: [
      el('label', { className: 'field__label', text: label, attrs: { for: name } }),
      input,
      el('p', { className: 'field__error', attrs: { id: errorId, 'data-error-for': name } }),
    ],
  });
}

export function focusFirstInvalid(form: HTMLFormElement): void {
  const invalid = form.querySelector<HTMLElement>('[aria-invalid="true"]');
  invalid?.focus();
}
