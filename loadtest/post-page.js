import http from 'k6/http';
import { check } from 'k6';

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';
const POST_SLUG = __ENV.POST_SLUG || 'loadtest-post';
const PROFILE = __ENV.PROFILE || 'smoke';
const RESULT_DIR = __ENV.RESULT_DIR || 'loadtest/results';

const profiles = {
  smoke: {
    scenarios: {
      smoke: {
        executor: 'constant-vus',
        vus: 10,
        duration: '30s',
      },
    },
  },
  max: {
    scenarios: {
      max: {
        executor: 'ramping-arrival-rate',
        startRate: 50,
        timeUnit: '1s',
        preAllocatedVUs: 500,
        maxVUs: 8000,
        stages: [
          { target: 100, duration: '15s' },
          { target: 1000, duration: '20s' },
          { target: 3000, duration: '30s' },
          { target: 6000, duration: '30s' },
        ],
      },
    },
  },
  sustain: {
    scenarios: {
      sustain: {
        executor: 'constant-arrival-rate',
        rate: Number(__ENV.RATE || 3000),
        timeUnit: '1s',
        duration: __ENV.DURATION || '60s',
        preAllocatedVUs: Number(__ENV.VUS || 2000),
        maxVUs: Number(__ENV.MAX_VUS || 8000),
      },
    },
  },
};

export const options = {
  ...profiles[PROFILE],
  thresholds: {
    http_req_failed: ['rate<0.01'],
  },
  summaryTrendStats: ['avg', 'min', 'med', 'p(50)', 'p(95)', 'p(99)', 'max'],
};

export default function () {
  const post = http.get(`${BASE_URL}/api/posts/${POST_SLUG}`, {
    tags: { name: 'post' },
  });
  check(post, { 'post 200': (response) => response.status === 200 });

  const comments = http.get(
    `${BASE_URL}/api/posts/${POST_SLUG}/comments?per_page=50`,
    { tags: { name: 'comments' } },
  );
  check(comments, {
    'comments 200': (response) => response.status === 200,
  });
}

export function handleSummary(data) {
  const rps = data.metrics.http_reqs?.values?.rate ?? 0;
  const summary = {
    profile: PROFILE,
    base_url: BASE_URL,
    post_slug: POST_SLUG,
    rps,
    rpm: rps * 60,
    error_rate: data.metrics.http_req_failed?.values?.rate,
    http_req_duration: data.metrics.http_req_duration?.values,
    post_duration: data.metrics['http_req_duration{name:post}']?.values,
    comments_duration: data.metrics['http_req_duration{name:comments}']?.values,
  };
  const stamp = new Date().toISOString().replace(/[:.]/g, '-');
  return {
    [`${RESULT_DIR}/summary-${PROFILE}-${stamp}.json`]:
      JSON.stringify(summary, null, 2),
    stdout: `${JSON.stringify(summary, null, 2)}\n`,
  };
}
