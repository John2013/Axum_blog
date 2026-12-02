import { ApiError } from '../api/client';
import type { FieldError } from '../api/types';

export function isAbortError(error: unknown): boolean {
  return error instanceof Error && error.name === 'AbortError';
}

export function isRetryable(error: unknown): boolean {
  return !(error instanceof ApiError) || error.status === 0 || error.status >= 500;
}

export function getErrorMessage(error: unknown): string {
  if (error instanceof ApiError) {
    switch (error.status) {
      case 0:
        return 'Не удалось связаться с сервером. Проверьте подключение и попробуйте снова.';
      case 401:
        return 'Сессия истекла. Войдите снова.';
      case 403:
        return 'Нет прав для этого действия.';
      case 404:
        return 'Запрошенные данные не найдены.';
      case 409:
        return 'Такие данные уже используются.';
      case 422:
        return 'Проверьте заполнение формы.';
      default:
        if (error.status >= 500) {
          return 'Сервер временно недоступен. Попробуйте ещё раз.';
        }
        return error.message || 'Не удалось выполнить запрос.';
    }
  }

  if (error instanceof Error && error.message.length > 0) {
    return error.message;
  }

  return 'Не удалось выполнить действие. Попробуйте ещё раз.';
}

export function getFieldErrors(error: unknown): FieldError[] {
  return error instanceof ApiError ? error.details : [];
}

export function clearFormErrors(form: HTMLFormElement): void {
  for (const element of form.querySelectorAll<HTMLElement>('[data-error-for]')) {
    element.textContent = '';
  }

  for (const control of form.querySelectorAll<HTMLElement>('[aria-invalid="true"]')) {
    control.removeAttribute('aria-invalid');
  }
}

export function applyFieldErrors(form: HTMLFormElement, details: readonly FieldError[]): void {
  clearFormErrors(form);

  for (const detail of details) {
    const field = findField(form, detail.field);
    const errorElement = findErrorElement(form, detail.field);

    if (errorElement) {
      errorElement.textContent = detail.message;
    }

    if (field) {
      field.setAttribute('aria-invalid', 'true');
      if (errorElement?.id) {
        addDescribedBy(field, errorElement.id);
      }
    }
  }
}

export function clearFieldError(form: HTMLFormElement, fieldName: string): void {
  const field = findField(form, fieldName);
  const errorElement = findErrorElement(form, fieldName);
  if (errorElement) {
    errorElement.textContent = '';
  }
  field?.removeAttribute('aria-invalid');
}

function findField(form: HTMLFormElement, fieldName: string): HTMLElement | null {
  const named = form.elements.namedItem(fieldName);
  if (named instanceof HTMLElement) {
    return named;
  }
  return form.querySelector<HTMLElement>(`[name="${escapeAttribute(fieldName)}"]`);
}

function findErrorElement(form: HTMLFormElement, fieldName: string): HTMLElement | null {
  return form.querySelector<HTMLElement>(`[data-error-for="${escapeAttribute(fieldName)}"]`);
}

function escapeAttribute(value: string): string {
  return value.replaceAll('\\', '\\\\').replaceAll('"', '\\"');
}

function addDescribedBy(field: HTMLElement, id: string): void {
  const current = (field.getAttribute('aria-describedby') ?? '')
    .split(/\s+/)
    .filter((item) => item.length > 0);
  if (!current.includes(id)) {
    current.push(id);
    field.setAttribute('aria-describedby', current.join(' '));
  }
}
