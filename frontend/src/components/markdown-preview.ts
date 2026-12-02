import { clear, el } from '../utils/dom';
import { renderMarkdownInto } from '../utils/markdown';

export interface MarkdownPreviewHandle {
  element: HTMLElement;
  update: (source: string) => void;
}

export function createMarkdownPreview(): MarkdownPreviewHandle {
  const placeholder = el('p', {
    className: 'markdown-preview__placeholder',
    text: 'Превью появится здесь, как только вы начнёте писать.',
  });
  const content = el('div', { className: 'prose markdown-preview__content' });

  const element = el('div', {
    className: 'markdown-preview',
    children: [placeholder, content],
  });

  function update(source: string): void {
    clear(content);
    if (source.trim().length === 0) {
      placeholder.hidden = false;
      content.hidden = true;
      return;
    }

    placeholder.hidden = true;
    content.hidden = false;
    renderMarkdownInto(content, source);
  }

  update('');
  return { element, update };
}
