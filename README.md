# Rust Blog API

Бэкенд блога на Rust: Axum 0.8, PostgreSQL 18, Redis-кэш, серверные сессии и SSE-обновления комментариев. Только API — фронтенд появится позже.

## Стек

- **Axum 0.8** + Tokio
- **PostgreSQL 18** + `sqlx` (runtime-запросы, реверсивные миграции)
- **Redis 7** для кэша публичных чтений (необязателен)
- **Argon2id** для паролей, серверные сессии в PostgreSQL с `HttpOnly` cookie
- **utoipa** + Swagger UI
- **k6** для нагрузочного тестирования

## Требования

- Rust 1.85+ (edition 2024)
- PostgreSQL 18
- Redis 7 (опционально; без него сервис работает через БД)
- Docker и Docker Compose (рекомендуется для зависимостей)
- `k6` или Docker-образ `grafana/k6` (только для нагрузочных тестов)

## Быстрый старт

```bash
cp .env.example .env
docker compose up -d
cargo run --bin rust_blog
```

Сервис слушает `http://localhost:3000` и при старте сам применяет миграции. `cargo run` без `--bin` также запускает сервер благодаря `default-run = "rust_blog"`; `seed` — отдельный бинарник.

Docker Compose публикует зависимости на **нестандартных портах**, чтобы не конфликтовать с локальными PostgreSQL/Redis:

- PostgreSQL: `localhost:55432` (внутри контейнера `5432`)
- Redis: `localhost:56379` (внутри контейнера `6379`)

Если вы используете локальные PostgreSQL на `5432` и Redis на `6379`, измените `DATABASE_URL` и `REDIS_URL` в `.env`.

Проверка:

```bash
curl http://localhost:3000/healthz
curl http://localhost:3000/readyz
```

Документация: `http://localhost:3000/swagger-ui` и `http://localhost:3000/api-docs/openapi.json`.

## Конфигурация

| Переменная | По умолчанию | Назначение |
|---|---|---|
| `DATABASE_URL` | — (обязательна) | Строка подключения PostgreSQL |
| `REDIS_URL` | пусто | Адрес Redis; пусто отключает кэш |
| `CACHE_TTL_SECONDS` | `30` | TTL записей кэша |
| `CACHE_PREFIX` | `blog` | Префикс ключей, изолирует окружения |
| `BIND_ADDR` | `0.0.0.0:3000` | Адрес HTTP-сервера |
| `SESSION_TTL_HOURS` | `720` | Срок жизни сессии (30 дней) |
| `COOKIE_SECURE` | `false` | Добавлять `Secure` к cookie (включить на https) |
| `PUBLIC_BASE_URL` | `http://localhost:3000` | Собственный origin для CORS/CSRF |
| `CORS_ALLOWED_ORIGINS` | пусто | Дополнительные origins через запятую |
| `RUST_LOG` | `info,tower_http=info` | Уровень логирования |

## API

| Метод | Путь | Доступ |
|---|---|---|
| `POST` | `/api/auth/register` | публичный |
| `POST` | `/api/auth/login` | публичный |
| `POST` | `/api/auth/logout` | cookie |
| `GET` | `/api/auth/me` | cookie |
| `GET` | `/api/posts` | публичный, фильтр `?tag=` |
| `POST` | `/api/posts` | cookie |
| `GET` | `/api/posts/{slug}` | публичный (черновик — только автор) |
| `PATCH` | `/api/posts/{slug}` | автор поста |
| `DELETE` | `/api/posts/{slug}` | автор поста |
| `GET` | `/api/tags` | публичный |
| `GET` | `/api/posts/{slug}/comments` | публичный |
| `POST` | `/api/posts/{slug}/comments` | cookie |
| `PATCH` | `/api/comments/{id}` | автор комментария |
| `DELETE` | `/api/comments/{id}` | автор комментария или автор поста |
| `GET` | `/api/posts/{slug}/comments/events` | публичный SSE |
| `GET` | `/healthz`, `/readyz` | публичный |

Сессия передаётся cookie `session` (`HttpOnly`, `SameSite=Lax`, `Path=/`). Для небраузерных клиентов используйте cookie-jar `curl`:

```bash
curl -c cookies.txt -H 'Content-Type: application/json' \
  -d '{"username":"alice","email":"alice@example.com","password":"password123"}' \
  http://localhost:3000/api/auth/register

curl -b cookies.txt -H 'Content-Type: application/json' \
  -d '{"title":"Привет, мир","body":"Первый пост","status":"published","tags":["Rust"]}' \
  http://localhost:3000/api/posts

curl -b cookies.txt -X PATCH -H 'Content-Type: application/json' \
  -d '{"status":"published"}' \
  http://localhost:3000/api/posts/privet-mir

curl -b cookies.txt -H 'Content-Type: application/json' \
  -d '{"body":"Отличный пост!"}' \
  http://localhost:3000/api/posts/privet-mir/comments

curl http://localhost:3000/api/posts?tag=rust
curl http://localhost:3000/api/tags

curl -b cookies.txt -X DELETE http://localhost:3000/api/posts/privet-mir
```

### Формат ошибок

```json
{
  "error": {
    "code": "validation_failed",
    "message": "request validation failed",
    "details": [{ "field": "title", "message": "must not be empty" }]
  }
}
```

### Пагинация

Коллекции принимают `page` (с 1) и `per_page` (1–100, по умолчанию 20) и возвращают `{items, page, per_page, total, total_pages}`.

## Кэширование

Кэшируются только публичные чтения:

- `GET /api/posts/{slug}` для опубликованных постов
- `GET /api/posts/{slug}/comments` с учётом `page`/`per_page`

Инвалидация — версионная: мутация увеличивает `{prefix}:v1:post:{slug}:ver`, старые ключи доживают TTL. Fail-open: если Redis недоступен, сервис работает через PostgreSQL и не возвращает 5xx из-за кэша. `/readyz` проверяет только БД.

Проверить попадания:

```bash
docker compose exec redis redis-cli INFO stats | grep keyspace
```

## SSE

`GET /api/posts/{slug}/comments/events` отдаёт `text/event-stream` с событиями:

- `comment.created`, `comment.updated` — полный объект комментария в `data`
- `comment.deleted` — `{id, post_slug}`
- `resync` — подписчик отстал, нужно перезапросить список

Heartbeat отправляется каждые 15 секунд. События видят только клиенты этого инстанса; для нескольких инстансов потребуется `LISTEN/NOTIFY` или внешняя шина.

## Тесты

Тесты используют `#[sqlx::test]`: создаётся временная БД, применяются миграции. Нужны доступные PostgreSQL и Redis.

```bash
DATABASE_URL=postgres://postgres:1@localhost:55432/rust_blog \
REDIS_URL=redis://127.0.0.1:56379 \
cargo test
```

Проверки качества:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

## Нагрузочное тестирование

Сид создаёт фиксированный пост `loadtest-post` с 50 комментариями и идемпотентен:

```bash
cargo run --release --bin seed
```

Запустите сервис в release-сборке:

```bash
cargo build --release
cargo run --release --bin rust_blog
```

Затем выполните k6 (нативный или через Docker):

```bash
# нативный k6
k6 run -e PROFILE=smoke -e BASE_URL=http://localhost:3000 loadtest/post-page.js

# Docker (Windows/macOS: host.docker.internal)
docker run --rm -i \
  -e BASE_URL=http://host.docker.internal:3000 \
  -e PROFILE=smoke \
  -e RESULT_DIR=/loadtest/results \
  -v "$PWD/loadtest:/loadtest" \
  grafana/k6 run /loadtest/post-page.js
```

Профили: `smoke` (10 VUs, 30 с), `sustain` (постоянная интенсивность через `RATE`) и `max` (ramp 100 → 6000 итераций/с). Отчёт пишется в `loadtest/results/*.json`, итоговая таблица и окружение — в `loadtest/RESULTS.md`. Порог ошибок — 1%.

Для сравнения с кэшем и без запустите сервис дважды: с `REDIS_URL` и с пустым значением.

## Структура

```
src/
  main.rs / lib.rs
  config.rs / state.rs / db.rs / cache.rs / error.rs
  auth/        # пароли, сессии, middleware, хендлеры
  posts/       # slug, DTO, запросы, хендлеры
  tags/        # нормализация, авто-создание, каталог
  comments/    # DTO, запросы, хендлеры
  stream.rs    # SSE
  openapi.rs / routes.rs
  bin/seed.rs
migrations/
tests/api.rs
loadtest/
docker-compose.yml
```

## Ограничения

- Один инстанс: SSE-события не разделяются между процессами, авто-миграции рассчитаны на один экземпляр.
- Нет rate limiting, подтверждения email, сброса пароля и модерации.
- Markdown хранится как текст; санитизацию при рендеринге должен делать фронтенд.
- OFFSET-пагинация достаточна для текущих объёмов; keyset — отдельное изменение.
