export type Child = Node | string | null | undefined | false;

export interface ElementOptions {
  className?: string;
  text?: string;
  attrs?: Record<string, string>;
  children?: readonly Child[];
}

export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  options: ElementOptions = {},
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);

  if (options.className) {
    node.className = options.className;
  }
  if (options.text !== undefined) {
    node.textContent = options.text;
  }
  if (options.attrs) {
    for (const [name, value] of Object.entries(options.attrs)) {
      node.setAttribute(name, value);
    }
  }
  if (options.children) {
    append(node, ...options.children);
  }

  return node;
}

export function append(parent: Node, ...children: Child[]): void {
  for (const child of children) {
    if (child === null || child === undefined || child === false) {
      continue;
    }
    parent.appendChild(typeof child === 'string' ? document.createTextNode(child) : child);
  }
}

export function clear(node: Element): void {
  node.replaceChildren();
}

export function link(href: string, text: string, className = ''): HTMLAnchorElement {
  const anchor = el('a', { className, text });
  anchor.href = href;
  return anchor;
}

export function button(
  text: string,
  className = 'button',
  onClick?: () => void,
): HTMLButtonElement {
  const node = el('button', { className, text, attrs: { type: 'button' } });
  if (onClick) {
    node.addEventListener('click', onClick);
  }
  return node;
}

export function createLoadingState(message = 'Загрузка…'): HTMLElement {
  const container = el('div', {
    className: 'state state--loading',
    attrs: { role: 'status', 'aria-live': 'polite' },
  });
  append(
    container,
    el('span', { className: 'spinner', attrs: { 'aria-hidden': 'true' } }),
    el('p', { className: 'state__text', text: message }),
  );
  return container;
}

export function createSkeletonList(count = 3): HTMLElement {
  const container = el('div', {
    className: 'skeleton-list',
    attrs: { 'aria-hidden': 'true' },
  });
  for (let index = 0; index < count; index += 1) {
    append(
      container,
      el('div', {
        className: 'skeleton-card',
        children: [
          el('span', { className: 'skeleton skeleton--title' }),
          el('span', { className: 'skeleton skeleton--meta' }),
          el('span', { className: 'skeleton skeleton--line' }),
          el('span', { className: 'skeleton skeleton--line skeleton--short' }),
        ],
      }),
    );
  }
  return container;
}

export function createEmptyState(title: string, description?: string): HTMLElement {
  const container = el('div', { className: 'state state--empty' });
  append(container, el('h2', { className: 'state__title', text: title }));
  if (description) {
    append(container, el('p', { className: 'state__text', text: description }));
  }
  return container;
}

export function createErrorState(message: string, onRetry: () => void): HTMLElement {
  const container = el('div', {
    className: 'state state--error',
    attrs: { role: 'alert' },
  });
  append(
    container,
    el('h2', { className: 'state__title', text: 'Не удалось загрузить данные' }),
    el('p', { className: 'state__text', text: message }),
    button('Повторить', 'button button--secondary', onRetry),
  );
  return container;
}

export function setButtonBusy(
  target: HTMLButtonElement,
  busy: boolean,
  busyLabel = 'Подождите…',
): void {
  if (busy) {
    if (target.dataset['idleLabel'] === undefined) {
      target.dataset['idleLabel'] = target.textContent ?? '';
    }
    target.textContent = busyLabel;
    target.disabled = true;
  } else {
    target.textContent = target.dataset['idleLabel'] ?? target.textContent;
    delete target.dataset['idleLabel'];
    target.disabled = false;
  }
  target.setAttribute('aria-busy', String(busy));
}
