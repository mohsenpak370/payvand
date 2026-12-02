# 0009 — Shareable shop previews (server-rendered shell + per-shop OG)

## Status

**Completed — archived 2026-12-01.** SSR shop shell, per-shop metadata, OG image route with static fallback, env/docs updates shipped.


## Status

Draft

## Linked Docs

- `README.md` — the public shop page and the QR flow
- `apps/web/nuxt.config.ts` — the `/s/**` route rule and `siteUrl`
- `apps/web/app/pages/s/[id].vue` — the page that becomes the preview
- `apps/web/app/pages/shops/[id]/index.vue` — how the seller's page is shaped
- `apps/web/app/app.vue` — the app-wide OG defaults a shop page must override
- `apps/api/src/shops/menu.rs` — `GET /api/shops/{id}/menu`, the only data a
  preview needs
- `plans/README.md` — plan index

## Objective

A `/s/{shopId}` link pasted into WhatsApp, Instagram, Slack or iMessage
unfurls as the shop: its name as the title, its description as the summary, and
a branded image. The page is rendered on the server so a crawler that runs no
JavaScript still sees those tags, while the menu and the checkout stay exactly
as client-driven as they are today. No API contract changes and no money-path
change.

## Scope

In scope:

- Render `/s/{shopId}` on the server: the header, menu and prices arrive in the
  first HTML response; only the checkout remains client-only.
- A server-side fetch path for the public menu, because the browser's
  same-origin `/api` proxy does not exist on the server.
- Per-shop `<title>`, description, canonical, Open Graph and Twitter card tags.
- A per-shop Open Graph image, rendered on demand and cached; a static card is
  the fallback.
- A deliberate crawler policy for shop pages, and honest failure behaviour when
  the API cannot be reached during SSR.

Out of scope:

- Server-rendering the checkout or the wallet/session state.
- Product photos, per-product preview pages, or an OG image built from a
  product photo (no product images exist yet).
- A sitemap of shops or any attempt to make shop menus searchable.
- Custom domains per shop.
- Changes to `GET /api/shops/{id}/menu`, the invoice endpoint or the QR
  payload.

## Dependencies

- Product decisions:
  - The preview speaks for the shop, not for Payvand: title is the shop name,
    description is the shop's own description, and the image carries the name,
    the currency and the Payvand mark.
  - Shop pages stay out of search results (`noindex, follow`). Unfurling is
    distribution; indexing a menu that changes daily is a stale answer, not a
    feature. Revisit when shops get stable public URLs.
  - A stale preview image for up to an hour is acceptable after a rename.
- Technical decisions:
  - The page is server-rendered but the checkout stays behind the existing
    `v-if="payload"` guard, so no wallet or Solana code runs on the server.
  - The menu is prefetched with `useAsyncData` and reused for hydration, not
    fetched twice.
  - Metadata comes from the same prefetch; a failed prefetch degrades to the
    generic shop title and the client's own retry, never a 500.
- Open questions: listed at the end.

## Issues Addressed

| ID | Issue | Severity | Phase |
| --- | --- | --- | --- |
| 1 | `/s/**` is `ssr: false`, so a shared link has no name, description or image | High | 1 |
| 2 | The menu is fetched in `onMounted`, so even an SSR shell would be empty | High | 1 |
| 3 | The browser's `/api` proxy is not a server-side route, so SSR has no API base | High | 1 |
| 4 | Every page inherits the app's generic OG card, including a shop link | Medium | 2 |
| 5 | A shared shop link could be indexed with yesterday's prices | Low | 3 |

## Decisions

| # | Decision | Why |
| --- | --- | --- |
| D1 | Remove `/s/**` from the `ssr: false` rules; leave it default SSR | The page's server-safe part is the menu; the client-only part (checkout) is only mounted after a buyer taps Pay |
| D2 | Load the menu with `useAsyncData` keyed by shop id, and drop the `onMounted` load | One fetch serves the server render and the hydrated page; `backToMenu` calls `refresh()` |
| D3 | A failed server fetch renders the page with generic meta and an empty menu; the client retries | A crawler or a flaky API must not turn a printed QR target into a 500 |
| D4 | Add a server-only `apiInternalBase` runtime config; the browser keeps `public.apiBase` | Nitro's `devProxy` is for the browser; server-side `$fetch` must reach `127.0.0.1:8787` (or the API origin) directly |
| D5 | Meta description is the shop description, whitespace-collapsed and cut to 160 characters, with the localized menu title as fallback | Descriptions are free text; OG consumers do not normalize them |
| D6 | The OG image is rendered by a Nitro route with `satori` + `@resvg/resvg-wasm`, cached, with `/og.png` as fallback | Pure JS/WASM fits a Vercel function; a rendering failure must not break the page |
| D7 | Non-Latin shop names get the static card rather than tofu | Satori's Arabic shaping is not dependable; a wrong-looking image is worse than a generic one |
| D8 | `robots: noindex, follow` on `/s/**` | Previews and search are different consumers; menus change daily |
| D9 | The image is cached with `s-maxage=3600, stale-while-revalidate=86400`; the HTML gets no extra cache rule | A rename may lag an hour; the page itself must stay fresh for prices |

## How It Works

```text
crawler / browser ──► Nuxt SSR ──► server utils ──► API /api/shops/{id}/menu
                        │
                        ├─ first HTML: header, menu, prices, OG tags
                        └─ hydration: same payload, no second read
                                │
                                └─ Pay tapped ──► client-only PaymentCheckout
```

`app.vue` already sets app-wide OG tags and a per-path canonical. A page-level
`useSeoMeta` overrides the keys it names, which is how the shop page replaces
the generic card without touching the app shell.

## Phases

### Phase 1: A Server-Rendered Shop Shell

#### Task 1.1: Give the server a way to read the public menu

Description: Add a server utility that fetches `GET /api/shops/{id}/menu` from
the API origin, and a composable the page uses on both sides.

Acceptance criteria:

- [ ] `nuxt.config.ts` gains `runtimeConfig.apiInternalBase`, defaulting to
      `http://127.0.0.1:8787` in development and to
      `process.env.NUXT_API_INTERNAL_BASE` otherwise; the public config is
      unchanged.
- [ ] A new `apps/web/app/composables/useShopMenu.ts` exposes
      `useShopMenu(shopId)`, which calls `useAsyncData('shop-menu:' + id, …)`.
- [ ] The fetch handler uses the internal base on the server and the public
      base (empty means same origin, through the dev proxy) in the browser.
- [ ] A missing or unreachable base on the server throws; the composable
      converts that into `shop: null` plus a failure flag rather than
      propagating.
- [ ] The menu shape stays `ShopWithProducts`; no API change.

Verification:

- [ ] `pnpm -C apps/web typecheck`
- [ ] Manual check: `pnpm dev` and a request to `/s/{id}` logs a fetch to
      `127.0.0.1:8787`, while the browser's own requests still go through the
      Nuxt proxy.

Files likely touched:

- `apps/web/nuxt.config.ts`
- `apps/web/app/composables/useShopMenu.ts` (new)
- `apps/web/server/utils/shopMenu.ts` (new)

Dependencies: None.

Estimated scope: Small.

#### Task 1.2: Render the menu in the first response

Description: Replace the page's `onMounted` load with the prefetched menu, and
keep the existing loading, failure and empty-menu states.

Acceptance criteria:

- [ ] `nuxt.config.ts` no longer has a `'/s/**': { ssr: false }` rule; the
      comment that justified it is replaced with one explaining the split
      between shell and checkout.
- [ ] `/s/{id}` HTML contains the shop name, description, currency line and
      every product/variant name and price without JavaScript.
- [ ] With JavaScript enabled, hydration does not refetch the menu and does not
      log a hydration mismatch; the basket, Pay button and checkout behave as
      before.
- [ ] `backToMenu()` refreshes the prefetched data; a failure shows the existing
      load-failure panel, not a blank page.
- [ ] A sold-out or empty menu still renders its empty state server-side.
- [ ] Nothing on the page calls `useSolanaClient`, `useWallet` or `useAuth` at
      setup time; the checkout remains inside `v-if="payload"`.

Verification:

- [ ] `pnpm -C apps/web build`
- [ ] `pnpm -C apps/web typecheck`
- [ ] Manual check: `curl -s http://localhost:3001/s/{id} | grep -E 'name|price'`
      shows the menu, and `curl` with JavaScript never involved sees it too.
- [ ] Manual check: disable JavaScript in the browser; the menu is readable and
      the Pay button does nothing rather than crashing the page.

Files likely touched:

- `apps/web/app/pages/s/[id].vue`
- `apps/web/nuxt.config.ts`

Dependencies: 1.1.

Estimated scope: Medium.

### Phase 2: Per-Shop Metadata

#### Task 2.1: Describe the shop to a crawler

Description: Set the page's title, description, canonical, Open Graph and
Twitter tags from the prefetched shop.

Acceptance criteria:

- [ ] Title is the shop name, followed by `· Payvand`; fallback is the existing
      `shopMenu.metaTitle`.
- [ ] Description is the shop's description with whitespace collapsed and cut
      to 160 characters; when empty, use the localized
      "Menu and prices for {shop}" copy.
- [ ] `ogTitle`, `ogDescription`, `ogImage`, `ogImageAlt`, `ogImageWidth`
      (1200), `ogImageHeight` (630), `ogImageType`, `ogType: 'website'`,
      `ogSiteName: 'Payvand'`, `twitterCard: 'summary_large_image'`,
      `twitterTitle`, `twitterDescription` and `twitterImage` are all set.
- [ ] `og:image` and `twitter:image` are absolute, built from `siteUrl` exactly
      as `app.vue` does, never from the request host.
- [ ] The canonical remains the per-path URL `app.vue` already computes.
- [ ] `useHead` sets `robots: 'noindex, follow'` only on `/s/**`.
- [ ] No owner id, wallet address, seller email or buyer data appears in any
      tag.

Verification:

- [ ] `curl -s -A 'WhatsApp/2.23' http://localhost:3001/s/{id} | grep -E 'og:|twitter:|robots'`
- [ ] Manual check in a link-preview debugger (Slack, Telegram or
      opengraph.xyz) against the deployed preview.

Files likely touched:

- `apps/web/app/pages/s/[id].vue`
- `apps/web/i18n/locales/{en,fa,fr,de,es}.json`

Dependencies: 1.2.

Estimated scope: Small.

#### Task 2.2: Render a per-shop image

Description: A Nitro route that draws a 1200×630 card from the shop's own
words, caches it, and falls back to the existing static card.

Acceptance criteria:

- [ ] `apps/web/server/routes/og/shop/[id].png.ts` reads the menu, renders the
      shop name (2 lines max), description (2 lines max), currency and product
      count, and a Payvand mark on the brand background.
- [ ] Output is a PNG, `Content-Type: image/png`, with
      `Cache-Control: public, max-age=0, s-maxage=3600, stale-while-revalidate=86400`.
- [ ] Any failure — API down, unknown shop, unsupported script — returns the
      static `/og.png` bytes rather than a 500 or an empty image.
- [ ] A shop name that is empty after trimming, longer than 48 characters, or
      contains no Latin characters uses the static card (D7).
- [ ] Fonts are bundled as server assets with their license file; no font is
      fetched at request time.
- [ ] The page's `ogImage` points at `/og/shop/{id}.png` with a version query
      only if one is needed to bust a stale cache.

Verification:

- [ ] `pnpm -C apps/web build`
- [ ] `curl -sI http://localhost:3001/og/shop/{id}.png` shows 200,
      `image/png` and the cache header.
- [ ] `curl -s http://localhost:3001/og/shop/{id}.png -o /tmp/shop.png` and
      `file /tmp/shop.png` reports `1200 x 630`.
- [ ] Manual check: the image is legible at 300 px wide and has no clipped
      text.

Files likely touched:

- `apps/web/server/routes/og/shop/[id].png.ts` (new)
- `apps/web/server/utils/ogCard.ts` (new)
- `apps/web/server/assets/og-font.ttf` (new, with license)
- `apps/web/package.json` (`satori`, `@resvg/resvg-wasm`)

Dependencies: 1.1, 2.1.

Estimated scope: Medium.

### Phase 3: Policy, Docs And Verification

#### Task 3.1: Document the preview contract

Description: Record what a shared link shows, what it deliberately does not,
and the environment variable SSR needs.

Acceptance criteria:

- [ ] `README.md` explains that `/s/{id}` is server-rendered for link previews,
      that shop pages are `noindex`, and that `NUXT_API_INTERNAL_BASE` must be
      set on the web project in production.
- [ ] `.env.example` lists `NUXT_API_INTERNAL_BASE` with a local value and a
      comment that production uses the API origin.
- [ ] `plans/README.md` lists this plan as Draft.
- [ ] No API route, invoice field or QR payload changed.

Verification:

- [ ] Read each statement against the code and the deployed preview.

Files likely touched:

- `README.md`
- `apps/web/.env.example`
- `plans/README.md`

Dependencies: Phase 2.

Estimated scope: Small.

## Checkpoints

- [ ] After Phase 1, the page is server-rendered, still usable without
      JavaScript, and clicking Pay works exactly as before.
- [ ] After Phase 2, a WhatsApp/Slack unfurl shows the shop name, description
      and a 1200×630 image served by the app.
- [ ] Before completion, `task verify` passes and the README section is written.

## Testing

### Build and type checks

- [ ] `pnpm -C apps/web build`
- [ ] `pnpm -C apps/web typecheck`
- [ ] `pnpm -C apps/web exec eslint app/pages/s/[id].vue app/composables/useShopMenu.ts server/routes/og/shop/[id].png.ts server/utils/shopMenu.ts`

### Server-render checks

- [ ] `curl` without a JavaScript engine returns the shop name, description,
      every product name and every price.
- [ ] `curl` shows per-shop `og:title`, `og:description`, `og:image`,
      `twitter:image` and `robots`.
- [ ] The API being down yields a 200 page with generic meta and the client's
      retry, not a 500.
- [ ] A nonexistent shop id yields a 200 page with the "shop not found" panel
      and generic meta, not a 500.
- [ ] No hydration warnings in the browser console on a hydrated shop page.

### OG image checks

- [ ] 1200×630 PNG for a normal shop, a 48-character name, an empty
      description and a non-Latin name.
- [ ] Cache header present; a second request is a cache hit at the CDN.
- [ ] Rendering failure (API stopped) returns the static card.

### Manual preview matrix

- [ ] WhatsApp mobile, Telegram, Slack and Instagram DM unfurls.
- [ ] A long description is truncated without breaking the summary.
- [ ] A shop rename updates the title immediately and the image within the
      cache window.
- [ ] A buyer scans the shop QR: the page behaves exactly as before the change.

## Risks And Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Server rendering a page that imports the Solana plugin or wallet code | High | Keep the checkout behind `v-if="payload"`; verify the built server bundle and a JS-off load |
| The API is slow or down during SSR, delaying the page | Medium | 3 s server fetch budget, generic meta, client retry |
| Hydration mismatch between server and client menu | Medium | One `useAsyncData` payload shared by both; no clock- or locale-dependent markup |
| `NUXT_API_INTERNAL_BASE` missing in production | High | Documented, `.env.example` entry, and a startup log line when SSR cannot reach the API |
| satori/resvg increase the serverless bundle beyond a limit | Medium | Measure the build output; the static card is the fallback, and the image route can be dropped without touching the page |
| Arabic shop name renders as disconnected letters | Medium | Non-Latin names use the static card (D7) |
| Shop menus get indexed with stale prices | Low | `noindex, follow` |
| A crawled link triggers one API read per unfurl | Low | Reads are two indexed queries; add a CDN cache on the image route, not on the HTML |
| OG image stays stale after a rename | Low | One-hour shared cache, documented |

## Rollout / Deployment

No program upgrade, no API deploy, no migration.

- [ ] Web: set `NUXT_API_INTERNAL_BASE` to the deployed API origin before the
      first deploy that removes the `ssr: false` rule.
- [ ] Web: deploy the page, the OG route and the static fallback together;
      the image tags must never point at a route that is not deployed.
- [ ] Smoke tests: `curl` the deployed `/s/{id}` for `og:title` and the image;
      one real WhatsApp/Slack unfurl.
- [ ] Rollback: restore `'/s/**': { ssr: false }` and redeploy; the API and the
      QR codes are untouched.

## Definition Of Done

- [ ] All acceptance criteria are met.
- [ ] `task verify` passes.
- [ ] The README and `.env.example` changes are written.
- [ ] No change to `docs/payment-costs.md` is needed, because no settle path
      changed.
- [ ] The plan is moved to `plans/archive/` and listed in `plans/README.md`.

## Open Questions

- Should shop pages be indexable after all, and if so, does that require a
  stable canonical URL per shop and a `lastmod` for price changes?
- Should the OG card carry the shop's best-selling item or a product photo once
  product photos exist?
- Should the preview follow the visitor's language (`Accept-Language`) or stay
  in the shop's own language? The page itself is translated today; the meta is
  currently server-defaulted English.
- Is an hour of image staleness after a rename acceptable to sellers, or does
  the image need an invalidation hook on the shop update?
