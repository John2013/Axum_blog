import type { Post } from '../api/types';
import { append, el } from '../utils/dom';
import { formatDate } from '../utils/format';
import { excerpt } from '../utils/markdown';

export function createPostCard(post: Post): HTMLElement {
  const title = el('h2', { className: 'post-card__title', text: post.title });
  const author = el('span', { className: 'post-card__author', text: post.author.username });
  const date = el('time', {
    className: 'post-card__date',
    text: formatDate(post.published_at ?? post.created_at),
  });
  date.dateTime = post.published_at ?? post.created_at;

  const meta = el('p', {
    className: 'post-card__meta',
    children: [author, el('span', { text: ' · ', attrs: { 'aria-hidden': 'true' } }), date],
  });

  const tags = el('ul', {
    className: 'tag-list tag-list--compact',
    attrs: { 'aria-label': 'Теги поста' },
  });
  for (const tag of post.tags) {
    append(tags, el('li', { className: 'tag', text: tag.name }));
  }

  const summary = el('p', { className: 'post-card__summary', text: excerpt(post.body) });

  const card = el('article', { className: 'post-card' });
  const anchor = el('a', {
    className: 'post-card__link',
    attrs: { href: `#/posts/${encodeURIComponent(post.slug)}` },
    children: [title, meta, tags, summary],
  });
  append(card, anchor);
  return card;
}
