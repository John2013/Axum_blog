import { describe, expect, it } from 'vitest';
import { ApiError } from '../api/client';
import { getErrorMessage, isRetryable } from './errors';

describe('getErrorMessage', () => {
  it('maps API statuses to user-facing messages', () => {
    expect(getErrorMessage(new ApiError(403, 'forbidden', 'raw'))).toBe(
      'Нет прав для этого действия.',
    );
    expect(getErrorMessage(new ApiError(404, 'not_found', 'raw'))).toBe(
      'Запрошенные данные не найдены.',
    );
    expect(getErrorMessage(new ApiError(503, 'server_error', 'raw'))).toContain(
      'Сервер временно недоступен',
    );
  });

  it('marks network and 5xx errors as retryable', () => {
    expect(isRetryable(new ApiError(0, 'network_error', 'offline'))).toBe(true);
    expect(isRetryable(new ApiError(503, 'server_error', 'busy'))).toBe(true);
    expect(isRetryable(new ApiError(422, 'validation_failed', 'invalid'))).toBe(false);
  });
});
