#!/usr/bin/env node
// Smoke check for a deployed shop page: fetches /s/{id} and fails if the
// server-rendered HTML shows the "could not be opened" failure card (which is
// what a missing or wrong NUXT_API_INTERNAL_BASE produces) instead of the menu.
//
//   node apps/web/scripts/smoke-shop.mjs
//   node apps/web/scripts/smoke-shop.mjs --url https://payvand-app.vercel.app --shop <id>
//
// Exits 0 on success, 1 on any failure, so it can gate a deploy or run in CI.

const args = process.argv.slice(2)
function flag(name, fallback) {
  const i = args.indexOf(name)
  return i >= 0 && args[i + 1] ? args[i + 1] : fallback
}

const base = flag('--url', 'https://payvand-app.vercel.app').replace(/\/+$/, '')
const shopId = flag('--shop', 'ec7e5f3277747dad47fba13c9610ceb7')
const url = `${base}/s/${encodeURIComponent(shopId)}?_smoke=${Date.now()}`

async function main() {
  console.log(`smoke: GET ${url}`)
  const res = await fetch(url, { redirect: 'follow' })
  const html = await res.text()
  if (res.status !== 200) {
    console.error(`smoke: FAIL — HTTP ${res.status}`)
    process.exit(1)
  }
  if (/could not be opened/i.test(html)) {
    console.error('smoke: FAIL — page rendered the "could not be opened" failure card')
    process.exit(1)
  }
  if (!/Mason Fashion/.test(html) && !/Hoody/.test(html)) {
    // Shop-specific sanity: the known smoke shop must render its menu.
    console.error('smoke: FAIL — menu content not present in the rendered HTML')
    process.exit(1)
  }
  console.log('smoke: OK — shop page rendered the menu, no failure card')
}

main().catch((err) => {
  console.error('smoke: FAIL —', err && err.message ? err.message : err)
  process.exit(1)
})
