import { describe, expect, it } from 'vitest';
import { parseHash } from './router';

describe('parseHash', () => {
  it('matches the feed with a tag query', () => {
    const match = parseHash('#/?tag=rust');

    expect(match.name).toBe('feed');
    expect(match.query.get('tag')).toBe('rust');
    expect(match.href).toBe('#/?tag=rust');
  });

  it('decodes a post slug', () => {
    const match = parseHash('#/posts/%D0%BF%D1%80%D0%B8%D0%B2%D0%B5%D1%82');

    expect(match.name).toBe('post');
    expect(match.params.slug).toBe('привет');
  });

  it('distinguishes editor creation and editing', () => {
    expect(parseHash('#/editor/new').name).toBe('editorNew');
    expect(parseHash('#/editor/hello-world').name).toBe('editorEdit');
    expect(parseHash('#/editor/hello-world').params.slug).toBe('hello-world');
  });

  it('matches static routes and unknown routes', () => {
    expect(parseHash('#/tags').name).toBe('tags');
    expect(parseHash('#/login').name).toBe('login');
    expect(parseHash('#/register').name).toBe('register');
    expect(parseHash('#/404').name).toBe('notFound');
    expect(parseHash('#/unknown').name).toBe('notFound');
  });
});
