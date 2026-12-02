import { describe, expect, it } from 'vitest';
import {
  parseTagsInput,
  validateCommentBody,
  validateLoginForm,
  validatePostForm,
  validateSlug,
} from './validation';

describe('parseTagsInput', () => {
  it('trims, deduplicates and preserves the first spelling', () => {
    expect(parseTagsInput('Rust, rust,  PostgreSQL ')).toEqual({
      tags: ['Rust', 'PostgreSQL'],
      error: null,
    });
  });

  it('rejects more than ten unique tags', () => {
    const raw = Array.from({ length: 11 }, (_, index) => `tag-${index}`).join(',');
    expect(parseTagsInput(raw).error).toContain('не более 10');
  });
});

describe('validateSlug', () => {
  it('accepts a valid slug and rejects uppercase or spaces', () => {
    expect(validateSlug('hello-world-2')).toBeNull();
    expect(validateSlug('Hello')).not.toBeNull();
    expect(validateSlug('hello world')).not.toBeNull();
  });
});

describe('validatePostForm', () => {
  it('returns normalized values for a valid draft', () => {
    const result = validatePostForm({
      title: '  Привет  ',
      body: 'Текст поста',
      tagsRaw: 'Rust, postgres',
      slug: 'hello-world',
      isNew: true,
    });

    expect(result.errors).toEqual({});
    expect(result.title).toBe('Привет');
    expect(result.tags).toEqual(['Rust', 'postgres']);
    expect(result.slug).toBe('hello-world');
  });

  it('rejects an empty title and body', () => {
    const result = validatePostForm({
      title: '   ',
      body: '  ',
      tagsRaw: '',
      slug: '',
      isNew: true,
    });

    expect(result.errors['title']).toBeDefined();
    expect(result.errors['body']).toBeDefined();
  });
});

describe('auth and comment validation', () => {
  it('validates login fields', () => {
    expect(validateLoginForm('', '')).toEqual({
      login: 'Введите username или email.',
      password: 'Введите пароль.',
    });
  });

  it('validates comment length', () => {
    expect(validateCommentBody('   ')).not.toBeNull();
    expect(validateCommentBody('ok')).toBeNull();
  });
});
