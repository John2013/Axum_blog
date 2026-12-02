import DOMPurify from 'dompurify';
import MarkdownIt from 'markdown-it';

const markdown = new MarkdownIt({
  html: false,
  linkify: true,
  breaks: false,
});

const allowedTags = [
  'p',
  'br',
  'strong',
  'em',
  'del',
  'ul',
  'ol',
  'li',
  'blockquote',
  'pre',
  'code',
  'h1',
  'h2',
  'h3',
  'h4',
  'h5',
  'h6',
  'a',
  'hr',
  'table',
  'thead',
  'tbody',
  'tr',
  'th',
  'td',
];

export function renderMarkdown(source: string): string {
  const rendered = markdown.render(source);
  return DOMPurify.sanitize(rendered, {
    ALLOWED_TAGS: allowedTags,
    ALLOWED_ATTR: ['href', 'title', 'start'],
    ALLOW_DATA_ATTR: false,
  });
}

export function renderMarkdownInto(target: HTMLElement, source: string): void {
  // Сюда попадает только результат DOMPurify, обычный текст выводится через textContent.
  target.innerHTML = renderMarkdown(source);
}

export function plainTextFromMarkdown(source: string): string {
  const template = document.createElement('template');
  template.innerHTML = renderMarkdown(source);
  return (template.content.textContent ?? '').replace(/\s+/g, ' ').trim();
}

export function excerpt(source: string, maxLength = 180): string {
  const text = plainTextFromMarkdown(source);
  if (text.length <= maxLength) {
    return text;
  }
  return `${text.slice(0, maxLength).trimEnd()}…`;
}
