import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { User } from '../api/types';
import { authStore } from './store';

const user: User = {
  id: 1,
  username: 'alice',
  email: 'alice@example.com',
  created_at: '2026-01-01T00:00:00Z',
};

describe('authStore', () => {
  beforeEach(() => {
    authStore.clearUser();
    authStore.clearReturnTo();
  });

  it('notifies subscribers immediately and after a user is set', () => {
    const listener = vi.fn();
    const unsubscribe = authStore.subscribe(listener);

    expect(listener).toHaveBeenCalledTimes(1);
    expect(listener).toHaveBeenLastCalledWith(
      expect.objectContaining({ status: 'guest', user: null }),
    );

    authStore.setUser(user);

    expect(listener).toHaveBeenCalledTimes(2);
    expect(listener).toHaveBeenLastCalledWith(
      expect.objectContaining({ status: 'authenticated', user }),
    );

    unsubscribe();
  });

  it('clears the user and consumes the stored return path', () => {
    authStore.setUser(user);
    authStore.setReturnTo('#/editor/new');

    expect(authStore.takeReturnTo()).toBe('#/editor/new');
    expect(authStore.takeReturnTo()).toBeNull();

    authStore.clearUser();
    expect(authStore.getState()).toMatchObject({ status: 'guest', user: null });
  });
});
