import { afterEach, describe, expect, it, vi } from 'vitest';
import { ApiError, parseErrorResponse, request } from './client';

describe('parseErrorResponse', () => {
  it('parses the API error envelope with field details', async () => {
    const response = new Response(
      JSON.stringify({
        error: {
          code: 'validation_failed',
          message: 'request validation failed',
          details: [{ field: 'title', message: 'must not be empty' }],
        },
      }),
      { status: 422, headers: { 'Content-Type': 'application/json' } },
    );

    const error = await parseErrorResponse(response);

    expect(error).toBeInstanceOf(ApiError);
    expect(error.status).toBe(422);
    expect(error.code).toBe('validation_failed');
    expect(error.details).toEqual([{ field: 'title', message: 'must not be empty' }]);
  });

  it('falls back to a neutral error for a non-JSON response', async () => {
    const response = new Response('bad gateway', { status: 502 });

    const error = await parseErrorResponse(response);

    expect(error.status).toBe(502);
    expect(error.code).toBe('server_error');
    expect(error.details).toEqual([]);
  });
});

describe('request', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('reports a network failure as ApiError with status 0', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('network down')));

    await expect(request('/api/posts')).rejects.toMatchObject({
      name: 'ApiError',
      status: 0,
      code: 'network_error',
    });
  });

  it('returns void for 204 responses', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(new Response(null, { status: 204 })),
    );

    await expect(request<void>('/api/auth/logout', { method: 'POST' })).resolves.toBeUndefined();
  });
});
