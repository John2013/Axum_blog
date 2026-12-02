const dateFormatter = new Intl.DateTimeFormat('ru-RU', {
  day: 'numeric',
  month: 'long',
  year: 'numeric',
});

const dateTimeFormatter = new Intl.DateTimeFormat('ru-RU', {
  day: 'numeric',
  month: 'long',
  year: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
});

export function formatDate(value: string | null): string {
  if (!value) {
    return '—';
  }
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? '—' : dateFormatter.format(date);
}

export function formatDateTime(value: string): string {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? '—' : dateTimeFormatter.format(date);
}

export function pluralizeRu(
  count: number,
  one: string,
  few: string,
  many: string,
): string {
  const absolute = Math.abs(count) % 100;
  const last = absolute % 10;

  if (absolute > 10 && absolute < 20) {
    return many;
  }
  if (last === 1) {
    return one;
  }
  if (last >= 2 && last <= 4) {
    return few;
  }
  return many;
}

export function commentCountLabel(count: number): string {
  return `${count} ${pluralizeRu(count, 'комментарий', 'комментария', 'комментариев')}`;
}

export function postCountLabel(count: number): string {
  return `${count} ${pluralizeRu(count, 'пост', 'поста', 'постов')}`;
}

export function charLength(value: string): number {
  return Array.from(value).length;
}
