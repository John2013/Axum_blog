import type { ApiErrorEnvelope, FieldError } from './types';

const configuredBase = (import.meta.env.VITE_API_BASE_URL ?? '').trim();
const apiBase = configuredBase.replace(/\/+$/, '');

let unauthorizedHandler: (() => void) | null = null;

export type HttpMethod = 'GET' | 'POST' | 'PATCH' | 'DELETE';

export interface RequestOptions {
  method?: HttpMethod;
  body?: unknown;
  signal?: AbortSignal;
  notifyUnauthorized?: boolean;
}

export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly details: FieldError[];

  constructor(status: number, code: string, message: string, details: FieldError[] = []) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
    this.details = details;
  }
}

export function setUnauthorizedHandler(handler: (() => void) | null): void {
  unauthorizedHandler = handler;
}

export function apiUrl(path: string): string {
  const normalized = path.startsWith('/') ? path : `/${path}`;
  return `${apiBase}${normalized}`;
}

export async function request<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const method = options.method ?? 'GET';
  const headers = new Headers({ Accept: 'application/json' });
  let body: string | undefined;

  if (options.body !== undefined) {
    headers.set('Content-Type', 'application/json');
    body = JSON.stringify(options.body);
  }

  let response: Response;
  try {
    response = await fetch(apiUrl(path), {
      method,
      headers,
      body,
      credentials: 'include',
      signal: options.signal,
    });
  } catch (error) {
    if (isAbortError(error)) {
      throw error;
    }
    throw new ApiError(
      0,
      'network_error',
      'Не удалось связаться с сервером. Проверьте подключение и попробуйте снова.',
    );
  }

  if (!response.ok) {
    const apiError = await parseErrorResponse(response);
    if (apiError.status === 401 && options.notifyUnauthorized !== false) {
      unauthorizedHandler?.();
    }
    throw apiError;
  }

  if (response.status === 204) {
    return undefined as T;
  }

  const text = await response.text();
  if (text.length === 0) {
    return undefined as T;
  }

  try {
    return JSON.parse(text) as T;
  } catch {
    throw new ApiError(
      response.status,
      'invalid_response',
      'Сервер вернул некорректный ответ. Попробуйте ещё раз.',
    );
  }
}

export async function parseErrorResponse(response: Response): Promise<ApiError> {
  let body: unknown = null;

  try {
    const text = await response.text();
    body = text.length > 0 ? JSON.parse(text) : null;
  } catch {
    body = null;
  }

  const envelope = asRecord(body);
  const errorBody = envelope ? asRecord(envelope['error']) : null;

  if (!errorBody) {
    return new ApiError(response.status, defaultCode(response.status), defaultMessage(response.status));
  }

  const code = typeof errorBody['code'] === 'string' ? errorBody['code'] : defaultCode(response.status);
  const message =
    typeof errorBody['message'] === 'string' ? errorBody['message'] : defaultMessage(response.status);
  const details = Array.isArray(errorBody['details'])
    ? errorBody['details'].filter(isFieldError).map((item) => ({
        field: item.field,
        message: item.message,
      }))
    : [];

  return new ApiError(response.status, code, message, details);
}

function asRecord(value: unknown): Record<string, unknown> | null {
  return typeof value === 'object' && value !== null ? (value as Record<string, unknown>) : null;
}

function isFieldError(value: unknown): value is FieldError {
  const record = asRecord(value);
  return (
    record !== null &&
    typeof record['field'] === 'string' &&
    typeof record['message'] === 'string'
  );
}

function isAbortError(error: unknown): boolean {
  return error instanceof Error && error.name === 'AbortError';
}

function defaultCode(status: number): string {
  if (status === 401) return 'unauthorized';
  if (status === 403) return 'forbidden';
  if (status === 404) return 'not_found';
  if (status === 409) return 'conflict';
  if (status === 422) return 'validation_failed';
  if (status >= 500) return 'server_error';
  return 'request_failed';
}

function defaultMessage(status: number): string {
  if (status === 401) return 'Требуется вход в аккаунт.';
  if (status === 403) return 'Нет прав для этого действия.';
  if (status === 404) return 'Запрошенные данные не найдены.';
  if (status === 409) return 'Данные уже используются.';
  if (status === 422) return 'Проверьте заполнение формы.';
  if (status >= 500) return 'Сервер временно недоступен. Попробуйте ещё раз.';
  return 'Не удалось выполнить запрос.';
}

// Экспортируется для проверки конверта ошибок в unit-тестах.
export type { ApiErrorEnvelope };
