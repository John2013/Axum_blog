import { ApiError, request } from '../api/client';
import type { User } from '../api/types';
import { showToast } from '../components/toast';
import { navigate, type PageHandle } from '../router';
import { authStore } from '../state/store';
import { el, link, setButtonBusy } from '../utils/dom';
import { applyFieldErrors, getErrorMessage } from '../utils/errors';
import { validateRegisterForm } from '../utils/validation';
import { focusFirstInvalid } from './login';

export function createRegisterPage(): PageHandle {
  const formError = el('p', {
    className: 'form__error',
    attrs: { role: 'alert', 'aria-live': 'assertive' },
  });

  const usernameInput = el('input', {
    className: 'input',
    attrs: {
      id: 'username',
      name: 'username',
      type: 'text',
      autocomplete: 'username',
      required: '',
      'aria-describedby': 'username-error',
    },
  });
  const emailInput = el('input', {
    className: 'input',
    attrs: {
      id: 'email',
      name: 'email',
      type: 'email',
      autocomplete: 'email',
      required: '',
      'aria-describedby': 'email-error',
    },
  });
  const passwordInput = el('input', {
    className: 'input',
    attrs: {
      id: 'password',
      name: 'password',
      type: 'password',
      autocomplete: 'new-password',
      required: '',
      'aria-describedby': 'password-error',
    },
  });

  const submit = el('button', {
    className: 'button button--primary button--wide',
    text: 'Создать аккаунт',
    attrs: { type: 'submit' },
  });

  const form = el('form', {
    className: 'form auth-form',
    attrs: { novalidate: '' },
    children: [
      field('username', 'Username', '3–32 символа: буквы, цифры, _ и -', usernameInput, 'username-error'),
      field('email', 'Email', 'you@example.com', emailInput, 'email-error'),
      field('password', 'Пароль', 'Не короче 8 символов', passwordInput, 'password-error'),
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
          el('p', { className: 'eyebrow', text: 'Присоединяйтесь' }),
          el('h1', { className: 'page__title', text: 'Регистрация' }),
          el('p', {
            className: 'page__lead',
            text: 'Создайте аккаунт, чтобы публиковать посты и комментировать.',
          }),
          form,
          el('p', {
            className: 'auth-card__switch',
            children: ['Уже есть аккаунт? ', link('#/login', 'Войти')],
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
    const errors = validateRegisterForm(
      usernameInput.value,
      emailInput.value,
      passwordInput.value,
    );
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
    setButtonBusy(submit, true, 'Создание…');

    void request<User>('/api/auth/register', {
      method: 'POST',
      body: {
        username: usernameInput.value.trim(),
        email: emailInput.value.trim(),
        password: passwordInput.value,
      },
      notifyUnauthorized: false,
    })
      .then((user) => {
        authStore.setUser(user);
        showToast('Аккаунт создан', 'success');
        const returnTo = authStore.takeReturnTo();
        navigate(returnTo ?? '#/');
      })
      .catch((error: unknown) => {
        if (error instanceof ApiError && error.status === 409) {
          formError.textContent = 'Этот username или email уже используются.';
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
