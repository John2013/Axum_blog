import { charLength } from './format';

export interface ParsedTags {
  tags: string[];
  error: string | null;
}

export interface PostFormInput {
  title: string;
  body: string;
  tagsRaw: string;
  slug: string;
  isNew: boolean;
}

export interface PostFormResult {
  title: string;
  body: string;
  tags: string[];
  slug?: string;
  errors: Record<string, string>;
}

const slugPattern = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;

export function parseTagsInput(raw: string): ParsedTags {
  const seen = new Set<string>();
  const tags: string[] = [];

  for (const part of raw.split(',')) {
    const value = part.trim();
    if (value.length === 0) {
      continue;
    }
    const key = value.toLocaleLowerCase('ru-RU');
    if (!seen.has(key)) {
      seen.add(key);
      tags.push(value);
    }
  }

  if (tags.length > 10) {
    return { tags, error: 'Можно указать не более 10 тегов.' };
  }

  const tooLong = tags.find((tag) => charLength(tag) > 50);
  if (tooLong !== undefined) {
    return { tags, error: 'Каждый тег должен содержать не более 50 символов.' };
  }

  return { tags, error: null };
}

export function validateSlug(value: string): string | null {
  const slug = value.trim();
  if (slug.length === 0) {
    return null;
  }
  if (charLength(slug) > 100) {
    return 'Slug должен содержать не более 100 символов.';
  }
  if (!slugPattern.test(slug)) {
    return 'Slug может содержать только строчные латинские буквы, цифры и одиночные дефисы.';
  }
  return null;
}

export function validatePostForm(input: PostFormInput): PostFormResult {
  const errors: Record<string, string> = {};
  const title = input.title.trim();
  const body = input.body;
  const parsedTags = parseTagsInput(input.tagsRaw);
  const slugError = input.isNew ? validateSlug(input.slug) : null;
  const slug = input.isNew ? input.slug.trim() : '';

  const titleLength = charLength(title);
  if (titleLength < 1 || titleLength > 200) {
    errors['title'] = 'Заголовок должен содержать от 1 до 200 символов.';
  }

  if (body.trim().length === 0) {
    errors['body'] = 'Тело поста не может быть пустым.';
  } else if (charLength(body) > 100_000) {
    errors['body'] = 'Тело поста должно содержать не более 100 000 символов.';
  }

  if (parsedTags.error) {
    errors['tags'] = parsedTags.error;
  }
  if (slugError) {
    errors['slug'] = slugError;
  }

  const result: PostFormResult = {
    title,
    body,
    tags: parsedTags.tags,
    errors,
  };
  if (input.isNew && slug.length > 0) {
    result.slug = slug;
  }
  return result;
}

export function validateLoginForm(login: string, password: string): Record<string, string> {
  const errors: Record<string, string> = {};
  if (login.trim().length === 0) {
    errors['login'] = 'Введите username или email.';
  }
  if (password.length === 0) {
    errors['password'] = 'Введите пароль.';
  }
  return errors;
}

export function validateRegisterForm(
  username: string,
  email: string,
  password: string,
): Record<string, string> {
  const errors: Record<string, string> = {};
  const normalizedUsername = username.trim();
  const usernameLength = charLength(normalizedUsername);

  if (usernameLength < 3 || usernameLength > 32) {
    errors['username'] = 'Username должен содержать от 3 до 32 символов.';
  } else if (!/^[A-Za-z0-9_-]+$/.test(normalizedUsername)) {
    errors['username'] = 'Username может содержать только латинские буквы, цифры, _ и -.';
  }

  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim())) {
    errors['email'] = 'Введите корректный email.';
  }

  const passwordLength = charLength(password);
  if (passwordLength < 8 || passwordLength > 128) {
    errors['password'] = 'Пароль должен содержать от 8 до 128 символов.';
  }

  return errors;
}

export function validateCommentBody(body: string): string | null {
  const length = charLength(body);
  if (body.trim().length === 0) {
    return 'Комментарий не может быть пустым.';
  }
  if (length > 5_000) {
    return 'Комментарий должен содержать не более 5 000 символов.';
  }
  return null;
}
