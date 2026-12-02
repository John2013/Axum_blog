
export type RouteName =
  | 'feed'
  | 'post'
  | 'tags'
  | 'login'
  | 'register'
  | 'editorNew'
  | 'editorEdit'
  | 'notFound';

export interface RouteMatch {
  name: RouteName;
  path: string;
  href: string;
  query: URLSearchParams;
  params: {
    slug?: string;
  };
}

export interface PageContext {
  route: RouteMatch;
  signal: AbortSignal;
}

export interface PageHandle {
  element: HTMLElement;
  cleanup?: () => void;
}

export type PageFactory = (context: PageContext) => PageHandle;

export interface RouteDefinition {
  name: RouteName;
  render: PageFactory;
  guard?: (match: RouteMatch) => string | null;
}

export interface RouterOptions {
  outlet: HTMLElement;
  routes: RouteDefinition[];
  onRoute?: (match: RouteMatch) => void;
}

export function parseHash(hash: string): RouteMatch {
  const raw = hash.replace(/^#/, '');
  const normalized = raw.length === 0 ? '/' : raw.startsWith('/') ? raw : `/${raw}`;
  const queryIndex = normalized.indexOf('?');
  const path = queryIndex >= 0 ? normalized.slice(0, queryIndex) : normalized;
  const search = queryIndex >= 0 ? normalized.slice(queryIndex + 1) : '';
  const query = new URLSearchParams(search);
  const segments = path
    .split('/')
    .filter((segment) => segment.length > 0)
    .map(safeDecode);

  const href = `#${path}${search.length > 0 ? `?${search}` : ''}`;
  const match = matchSegments(segments);
  return { ...match, path, href, query, params: match.params };
}

function matchSegments(segments: string[]): {
  name: RouteName;
  params: { slug?: string };
} {
  if (segments.length === 0) {
    return { name: 'feed', params: {} };
  }

  const [first, second] = segments;

  if (segments.length === 1 && first === 'tags') {
    return { name: 'tags', params: {} };
  }
  if (segments.length === 1 && first === 'login') {
    return { name: 'login', params: {} };
  }
  if (segments.length === 1 && first === 'register') {
    return { name: 'register', params: {} };
  }
  if (segments.length === 2 && first === 'posts' && second !== undefined) {
    return { name: 'post', params: { slug: second } };
  }
  if (segments.length === 2 && first === 'editor' && second === 'new') {
    return { name: 'editorNew', params: {} };
  }
  if (segments.length === 2 && first === 'editor' && second !== undefined) {
    return { name: 'editorEdit', params: { slug: second } };
  }

  return { name: 'notFound', params: {} };
}

function safeDecode(value: string): string {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

export function navigate(path: string, options: { replace?: boolean } = {}): void {
  const next = path.startsWith('#') ? path : `#${path.startsWith('/') ? path : `/${path}`}`;

  if (window.location.hash === next) {
    window.dispatchEvent(new HashChangeEvent('hashchange'));
    return;
  }

  if (options.replace) {
    window.history.replaceState(null, '', next);
    window.dispatchEvent(new HashChangeEvent('hashchange'));
    return;
  }

  window.location.hash = next;
}

export function currentHref(): string {
  return window.location.hash.length > 0 ? window.location.hash : '#/';
}

export class Router {
  private readonly routes = new Map<RouteName, RouteDefinition>();
  private readonly outlet: HTMLElement;
  private readonly onRoute?: (match: RouteMatch) => void;
  private currentHandle: PageHandle | null = null;
  private controller: AbortController | null = null;
  private started = false;

  constructor(options: RouterOptions) {
    this.outlet = options.outlet;
    this.onRoute = options.onRoute;
    for (const route of options.routes) {
      this.routes.set(route.name, route);
    }
  }

  start(): void {
    if (this.started) {
      return;
    }
    this.started = true;

    if (window.location.hash.length === 0) {
      window.history.replaceState(null, '', '#/');
    }

    window.addEventListener('hashchange', this.handleHashChange);
    this.renderCurrent();
  }

  stop(): void {
    this.started = false;
    window.removeEventListener('hashchange', this.handleHashChange);
    this.cleanupCurrent();
    this.controller?.abort();
    this.controller = null;
  }

  private readonly handleHashChange = (): void => {
    this.renderCurrent();
  };

  private renderCurrent(): void {
    this.cleanupCurrent();
    this.controller = new AbortController();

    const match = parseHash(window.location.hash);
    const route = this.routes.get(match.name) ?? this.routes.get('notFound');

    if (!route) {
      this.renderError('Не удалось определить страницу.');
      return;
    }

    const redirect = route.guard?.(match);
    if (redirect) {
      navigate(redirect);
      return;
    }

    this.onRoute?.(match);

    try {
      const handle = route.render({ route: match, signal: this.controller.signal });
      this.currentHandle = handle;
      this.outlet.replaceChildren(handle.element);
    } catch (error) {
      this.renderError(error instanceof Error ? error.message : 'Не удалось открыть страницу.');
    }
  }

  private cleanupCurrent(): void {
    this.controller?.abort();
    this.controller = null;
    this.currentHandle?.cleanup?.();
    this.currentHandle = null;
  }

  private renderError(message: string): void {
    const container = document.createElement('section');
    container.className = 'state state--error';
    container.setAttribute('role', 'alert');

    const title = document.createElement('h1');
    title.className = 'state__title';
    title.textContent = 'Что-то пошло не так';

    const text = document.createElement('p');
    text.className = 'state__text';
    text.textContent = message;

    container.append(title, text);
    this.outlet.replaceChildren(container);
  }
}

