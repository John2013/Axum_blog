export type PostStatus = 'draft' | 'published';

export interface Author {
  id: number;
  username: string;
}

export interface Tag {
  id: number;
  name: string;
  slug: string;
}

export interface TagCount extends Tag {
  post_count: number;
}

export interface User {
  id: number;
  username: string;
  email: string;
  created_at: string;
}

export interface Post {
  id: number;
  slug: string;
  title: string;
  body: string;
  status: PostStatus;
  author: Author;
  tags: Tag[];
  created_at: string;
  updated_at: string;
  published_at: string | null;
}

export interface Comment {
  id: number;
  post_slug: string;
  body: string;
  author: Author;
  created_at: string;
  updated_at: string;
}

export interface Page<T> {
  items: T[];
  page: number;
  per_page: number;
  total: number;
  total_pages: number;
}

export interface FieldError {
  field: string;
  message: string;
}

export interface ApiErrorEnvelope {
  error: {
    code: string;
    message: string;
    details?: FieldError[];
  };
}

export interface LoginInput {
  login: string;
  password: string;
}

export interface RegisterInput {
  username: string;
  email: string;
  password: string;
}

export interface CreatePostInput {
  title: string;
  body: string;
  status: PostStatus;
  slug?: string;
  tags: string[];
}

export interface UpdatePostInput {
  title: string;
  body: string;
  status: PostStatus;
  tags: string[];
}

export interface CommentInput {
  body: string;
}

export interface CommentDeletedEvent {
  id: number;
  post_slug: string;
}
