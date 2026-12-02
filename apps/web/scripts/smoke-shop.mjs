#!/usr/bin/env node
// Smoke check for a deployed shop page: fetches /s/{id} and fails unless the
// server-rendered HTML shows the shop's menu — not the "could not be opened"
// failure card that a missing or wrong NUXT_API_INTERNAL_BASE renders.
//
// The page marks the state it rendered (`data-shop-state`), so this check names
// no shop's menu, currency or copy: any shop and any locale read the same.
//
//   node apps/web/scripts/smoke-shop.mjs
//   node apps/web/scripts/smoke-shop.mjs --url https://payvand-app.vercel.app --shop <id>
//   node apps/web/scripts/smoke-shop.mjs --expect Hoody   # also require text
//
// Exits 0 on success, 1 on any failure, so it can gate a deploy or run in CI.

const args = process.argv.slice(2)
function flag(name, fallback) {
  const i = args.indexOf(name)
  return i >= 0 && args[i + 1] ? args[i + 1] : fallback
}

const base = flag('--url', 'https://payvand-app.vercel.app').replace(/\/+$/, '')
// The shop read here is any published one; its name is never part of the check.
const shopId = flag('--shop', 'ec7e5f3277747dad47fba13c9610ceb7')
// Optional: text only this shop renders (its name, an item), when a caller
// wants a shop-specific assertion on top.
const expect = flag('--expect', '')
const url = `${base}/s/${encodeURIComponent(shopId)}?_smoke=${Date.now()}`

async function main() {
  console.log(`smoke: GET ${url}`)
  const res = await fetch(url, { redirect: 'follow' })
  const html = await res.text()
  if (res.status !== 200) {
    console.error(`smoke: FAIL — HTTP ${res.status}`)
    process.exit(1)
  }
  if (/data-shop-state="failure"/.test(html)) {
    console.error('smoke: FAIL — page rendered its failure card, not the menu')
    process.exit(1)
  }
  if (!/data-shop-state="menu"/.test(html)) {
    console.error('smoke: FAIL — page rendered neither the menu nor a failure reason')
    process.exit(1)
  }
  if (expect && !html.includes(expect)) {
    console.error(`smoke: FAIL — expected text not in the page: ${expect}`)
    process.exit(1)
  }
  console.log('smoke: OK — shop page rendered the menu, no failure card')
}

main().catch((err) => {
  console.error('smoke: FAIL —', err && err.message ? err.message : err)
  process.exit(1)
})
