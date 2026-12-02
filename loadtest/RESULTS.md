# Load test results

Экспериментальные замеры страницы поста с комментариями. Числа относятся к конкретной машине и не являются гарантией SLA.

## Environment

- CPU: AMD Ryzen 5 7500F, 6 ядер / 12 потоков
- RAM: 31.4 GB
- OS: Windows
- Rust: 1.100.0, release build (`cargo build --release`)
- PostgreSQL: 18.1 (`postgres:18-alpine`, Docker)
- Redis: 7 (`redis:7-alpine`, Docker)
- k6: v2.4.0 (`grafana/k6`, Docker)
- Приложение: один инстанс на хосте, пул БД 10 соединений, `RUST_LOG=warn`
- k6 и приложение делят CPU одной машины, поэтому клиент частично конкурирует с сервером

## Scenario

- Seed: опубликованный пост `loadtest-post` и 50 комментариев (`cargo run --release --bin seed`)
- Одна итерация: `GET /api/posts/loadtest-post` + `GET /api/posts/loadtest-post/comments?per_page=50`
- `RPS` в таблице — HTTP-запросы в секунду; итераций в секунду вдвое меньше
- `RPM = RPS × 60`
- `smoke`: 10 VUs, 30 секунд
- `max`: ramp 100 → 1 000 → 3 000 → 6 000 итераций/с
- `sustain`: постоянная интенсивность (`RATE` итераций/с), 30 секунд
- Порог ошибок: < 1%

## Results

| Mode | Profile | Target | RPS | RPM | p50 | p95 | p99 | Errors |
|---|---|---|---:|---:|---:|---:|---:|---:|
| cache on | smoke (3 runs) | 10 VUs | 2 842 | 170 523 | 3.3 ms | 5.4 ms | 7.7 ms | 0% |
| cache off | smoke (3 runs) | 10 VUs | 1 726 | 103 546 | 5.6 ms | 8.3 ms | 9.6 ms | 0% |
| cache on | sustain (3 runs) | 2 000 iters/s | 3 999 | 239 938 | 5.9 ms | 28.2 ms | 157.6 ms | 0% (худший прогон 0.08%) |
| cache on | sustain | 3 000 iters/s | 4 662 | 279 744 | 805 ms | 1 930 ms | 2 741 ms | 0% |
| cache on | max | ramp to 6 000 iters/s | 2 639 (avg) | 158 357 (avg) | 14 ms | 4 790 ms | 8 992 ms | 3.34% |
| cache off | max | ramp to 2 000 iters/s | 1 114 (avg) | 66 878 (avg) | 138 ms | 1 380 ms | 1 477 ms | 0% |

Пояснения:

- На профиле `max` с кэшем последняя ступень выдержала **6 000 итераций/с ≈ 12 000 HTTP RPS ≈ 720 000 RPM**, но с 3.34% ошибок и многомиллисекундными хвостами — это режим перегрузки, а не устойчивая работа.
- При `sustain` 2 000 итераций/с (≈4 000 HTTP RPS ≈ 240 000 RPM) сервис держит p95 ≈ 28 мс по медиане трёх прогонов и ошибки < 0.1% — это измеренный устойчивый режим на данной машине.
- При `sustain` 3 000 итераций/с ошибок нет, но p95 вырастает до ~1.9 с: сервер упирается в насыщение (вероятно, пул БД и CPU).
- Без кэша даже 10 VUs дают заметно меньше (1 726 против 2 847 RPS) и больший p95; на `max` без кэша k6 упёрся в 2 000 VUs уже на 2 000 итераций/с.
- Узкое место при высоких нагрузках — пул из 10 соединений PostgreSQL; увеличение пула и вынос k6 на отдельную машину — следующие шаги для более точного замера.

## Raw results

JSON-выгрузки прогонов лежат в `loadtest/results/`.

## Reproduction

```bash
docker compose up -d
cp .env.example .env
cargo build --release
cargo run --release --bin seed
cargo run --release
```

В отдельном терминале:

```bash
# smoke
docker run --rm -i \
  -e BASE_URL=http://host.docker.internal:3000 \
  -e PROFILE=smoke \
  -e RESULT_DIR=/loadtest/results \
  -v "$PWD/loadtest:/loadtest" \
  grafana/k6 run /loadtest/post-page.js

# устойчивый режим 2000 итераций/с
docker run --rm -i \
  -e BASE_URL=http://host.docker.internal:3000 \
  -e PROFILE=sustain \
  -e RATE=2000 \
  -e DURATION=30s \
  -e RESULT_DIR=/loadtest/results \
  -v "$PWD/loadtest:/loadtest" \
  grafana/k6 run /loadtest/post-page.js

# поиск насыщения
docker run --rm -i \
  -e BASE_URL=http://host.docker.internal:3000 \
  -e PROFILE=max \
  -e RESULT_DIR=/loadtest/results \
  -v "$PWD/loadtest:/loadtest" \
  grafana/k6 run /loadtest/post-page.js
```

Для прогона без кэша перезапустите сервис с пустым `REDIS_URL`.
На Windows при запуске из Git Bash добавьте `MSYS_NO_PATHCONV=1` перед `docker run`, чтобы путь `/loadtest/post-page.js` не преобразовывался в локальный.
