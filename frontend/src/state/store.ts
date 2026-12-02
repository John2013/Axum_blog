import { ApiError, request } from '../api/client';
import type { User } from '../api/types';

export type AuthStatus = 'checking' | 'authenticated' | 'guest';

export interface AuthState {
  user: User | null;
  status: AuthStatus;
  returnTo: string | null;
}

type AuthListener = (state: Readonly<AuthState>) => void;

const listeners = new Set<AuthListener>();

let state: AuthState = {
  user: null,
  status: 'checking',
  returnTo: null,
};

function emit(): void {
  for (const listener of [...listeners]) {
    listener(state);
  }
}

export const authStore = {
  getState(): Readonly<AuthState> {
    return state;
  },

  subscribe(listener: AuthListener): () => void {
    listeners.add(listener);
    listener(state);
    return () => {
      listeners.delete(listener);
    };
  },

  setUser(user: User): void {
    state = { ...state, user, status: 'authenticated' };
    emit();
  },

  clearUser(): void {
    state = { ...state, user: null, status: 'guest' };
    emit();
  },

  setReturnTo(path: string): void {
    state = { ...state, returnTo: path };
  },

  takeReturnTo(): string | null {
    const path = state.returnTo;
    state = { ...state, returnTo: null };
    return path;
  },

  clearReturnTo(): void {
    state = { ...state, returnTo: null };
  },
};

export async function bootstrapAuth(): Promise<void> {
  try {
    const user = await request<User>('/api/auth/me', { notifyUnauthorized: false });
    authStore.setUser(user);
  } catch (error) {
    if (error instanceof ApiError && error.status === 401) {
      authStore.clearUser();
      return;
    }
    throw error;
  }
}
