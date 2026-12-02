# Rust Blog Frontend

SPA-клиент для Rust Blog API: Vite, TypeScript strict, SCSS и vanilla DOM без UI-фреймворков.

## Требования

- Node.js 20.19+ (требование Vite/Vitest) и npm
- Запущенный backend на `http://localhost:3000`
- PostgreSQL и, при необходимости, Redis для backend

## Запуск

Из корня репозитория подготовьте backend:

```bash
cp .env.example .env
docker compose up -d
cargo run
```

В отдельном терминале:

```bash
cd frontend
npm install
npm run dev
```

Приложение откроется на `http://localhost:5173`. Vite проксирует `/api`, `/healthz`, `/readyz`, `/swagger-ui` и `/api-docs` на `http://localhost:3000`.

Для dev-запросов backend должен доверять origin фронтенда:

```dotenv
CORS_ALLOWED_ORIGINS=http://localhost:5173
```

Это значение уже есть в корневом `.env.example`. Без него POST/PATCH/DELETE через dev-сервер получат `403` от CSRF-проверки.

## Переменные окружения

Скопируйте `.env.example` в `.env`, если нужно переопределить API:

```bash
cp .env.example .env
```

| Переменная | Назначение |
|---|---|
| `VITE_API_BASE_URL` | База API. Пустое значение — same-origin. |

Рекомендуется same-origin: браузер отправляет `HttpOnly` cookie `session`, а `SameSite=Lax` не подходит для cross-site fetch. Для отдельного API нужен доверенный origin в `CORS_ALLOWED_ORIGINS` и same-site размещение.

## Скрипты

```bash
npm run dev        # dev-сервер на 5173
npm run typecheck  # tsc --noEmit
npm run test       # unit-тесты чистых утилит
npm run build      # typecheck + production-сборка в dist/
npm run preview    # предпросмотр собранного приложения на 4173
```

## Production

`dist/` — статические файлы. Hash-роутинг (`#/posts/...`) не требует rewrite-правил. Отдавайте `dist/` и API с одного origin или через reverse proxy, либо задайте `VITE_API_BASE_URL` и настройте CORS и cookie.

## Проверка вручную

1. Регистрация, вход, выход; перезагрузка страницы сохраняет сессию.
2. Создание черновика и публикация; редактирование и удаление своего поста.
3. Фильтр ленты по тегу.
4. Комментарии: создание, inline-редактирование, удаление с учётом прав.
5. SSE: открыть пост в двух вкладках и создать/изменить/удалить комментарий.
6. Ошибки `401`, `403`, `404`, `409`, `422` и сетевой сбой.
7. Ширины 360, 768 и 1280 px, светлая/тёмная тема, клавиатурная навигация и отсутствие ошибок в консоли.

Результаты последней проверки: см. раздел «Статус проверки» ниже.

## Статус проверки

Проверено 2026-12-03 на Node.js 26.13.1, Vite 6.4.6, headless Edge через CDP; backend работал с PostgreSQL и Redis.

### Автоматические проверки

- `npm install` — успешно, `npm audit` без уязвимостей.
- `npm run typecheck` — без ошибок.
- `npm test` — 5 файлов, 19 unit-тестов.
- `npm run build` — production-сборка успешна.
- CDP smoke-сценарий — 57 из 57 проверок, без uncaught-исключений в консоли. Сценарий покрыл auth, сессию после reload, CRUD поста и комментария, права, SSE, ошибки и адаптивность.

### Ручная/CDP-матрица

- [x] Регистрация, вход, выход и сохранение сессии после полной навигации
- [x] Черновик → публикация; редактор без slug при обновлении
- [x] Создание, редактирование и удаление поста, включая подтверждение
- [x] Фильтр ленты по тегу и сброс фильтра
- [x] Комментарии: создание, inline-редактирование, удаление своих и чужих автором поста
- [x] SSE: `comment.created`, `comment.updated`, `comment.deleted` во второй вкладке; нет SSE для черновика
- [x] Ошибки `401`, `403`, `404`, `409`, `422`, сетевой сбой и retry
- [x] Сессия не попадает в `localStorage`/`sessionStorage`
- [x] Ширины 360, 768 и 1280 px без горизонтального overflow
- [x] Светлая и тёмная темы, labels, клавиатурный Tab и видимый focus outline
