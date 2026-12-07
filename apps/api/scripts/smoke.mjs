#!/usr/bin/env node
// Smoke check for the deployed API: `/health` must answer 200 with `ok: true`
// and `/api/ready` must answer 200 with `ready: true`.
//
// A green build proves the deployment compiled, not that the app answers. The
// API once deployed READY and answered 500 on every route — a migration panic at
// cold start — and nothing noticed for days. This is the check that notices.
//
//   node apps/api/scripts/smoke.mjs
//   node apps/api/scripts/smoke.mjs --url http://127.0.0.1:8787
//   node apps/api/scripts/smoke.mjs --wait 10   # seconds to keep retrying
//
// A deploy is not serving the instant it is created, so each endpoint is retried
// until `--wait` runs out. Exits 0 on success, 1 on any failure, so it can gate
// a deploy or run in CI.

const args = process.argv.slice(2);
function flag(name, fallback) {
  const i = args.indexOf(name);
  return i >= 0 && args[i + 1] ? args[i + 1] : fallback;
}

const base = flag("--url", "https://payvand-api.vercel.app").replace(
  /\/+$/,
  "",
);
const waitSeconds = Number(flag("--wait", "45"));
const checks = [
  // Liveness: the process is up. Takes no state and runs nothing.
  { path: "/health", holds: (body) => body.ok === true, wanted: '{"ok":true}' },
  // Readiness: the database answered. This is the one that stayed broken.
  {
    path: "/api/ready",
    holds: (body) => body.ready === true,
    wanted: '{"ready":true,...}',
  },
];

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function probe({ path, holds, wanted }) {
  const url = `${base}${path}`;
  const deadline = Date.now() + waitSeconds * 1000;
  for (let attempt = 1; ; attempt += 1) {
    try {
      const res = await fetch(url, { signal: AbortSignal.timeout(10_000) });
      const text = await res.text();
      let body = null;
      try {
        body = JSON.parse(text);
      } catch {
        body = null;
      }
      if (res.status === 200 && body && holds(body)) {
        console.log(`smoke: OK — ${url} answered 200 ${text.slice(0, 80)}`);
        return;
      }
      if (Date.now() >= deadline) {
        console.error(`smoke: FAIL — ${url} is not serving`);
        console.error(
          `  answered HTTP ${res.status} on attempt ${attempt}, expected 200 with ${wanted}`,
        );
        console.error(`  body: ${text.slice(0, 300) || "(empty)"}`);
        console.error(
          "  the deployment may be live but broken; read its logs: vercel logs <deployment>",
        );
        process.exit(1);
      }
      console.log(
        `smoke: waiting — ${url} answered ${res.status} (attempt ${attempt})`,
      );
    } catch (error) {
      // `fetch failed` alone says nothing; its cause names the DNS, TLS or
      // connection problem that stopped it.
      const detail =
        error && error.cause && error.cause.message
          ? `${error.message} (${error.cause.message})`
          : error.message;
      if (Date.now() >= deadline) {
        console.error(`smoke: FAIL — ${url} did not answer`);
        console.error(
          `  ${attempt} attempt(s) over ${waitSeconds}s: ${detail}`,
        );
        process.exit(1);
      }
      console.log(`smoke: waiting — ${url}: ${detail} (attempt ${attempt})`);
    }
    await sleep(3000);
  }
}

async function main() {
  for (const check of checks) await probe(check);
  console.log("smoke: OK — the API is up and its database answers");
}

main().catch((err) => {
  console.error("smoke: FAIL —", err && err.message ? err.message : err);
  process.exit(1);
});
