import { button, setButtonBusy } from '../utils/dom';

export interface LoadMoreHandle {
  element: HTMLButtonElement;
  setState: (hasMore: boolean, loading: boolean) => void;
}

export function createLoadMore(onLoad: () => void, label = 'Показать ещё'): LoadMoreHandle {
  const element = button(label, 'button button--secondary load-more', () => onLoad());
  element.hidden = true;

  function setState(hasMore: boolean, loading: boolean): void {
    element.hidden = !hasMore;
    if (loading) {
      setButtonBusy(element, true, 'Загрузка…');
    } else if (element.dataset['idleLabel'] !== undefined || element.disabled) {
      setButtonBusy(element, false);
    } else {
      element.textContent = label;
      element.disabled = false;
      element.setAttribute('aria-busy', 'false');
    }
  }

  return { element, setState };
}
