// https://nuxt.com/docs/api/configuration/nuxt-config
import { readFileSync, readdirSync } from 'node:fs'
// The manifest's colours are the mark's: the same hex the logo tile and the QR
// clearing are painted with, so the installed app and the code do not drift.
import { MARK_BACKGROUND } from './app/utils/brand'
import { LEARN_LOCALES, learnGuidePath, learnIndexPath } from './shared/learn'
import { blogIndexPath, blogMarkdownPath, blogPostPath } from './shared/blog'

// The cluster the app targets is set in `.env` (`SOLANA_CLUSTER`), not here:
// 'localnet' for a local `solana-test-validator`, 'devnet' for testing,
// 'mainnet' for real payments. Nuxt's CLI loads `.env` before this file is
// evaluated; without the variable we fall back to devnet.
type SolanaCluster = 'localnet' | 'devnet' | 'testnet' | 'mainnet'
const SOLANA_CLUSTERS: readonly string[] = ['localnet', 'devnet', 'testnet', 'mainnet']
const rawCluster = process.env.SOLANA_CLUSTER || 'devnet'
if (!SOLANA_CLUSTERS.includes(rawCluster)) {
  throw new Error(`SOLANA_CLUSTER=${rawCluster} is not one of: ${SOLANA_CLUSTERS.join(', ')}`)
}
const solanaCluster = rawCluster as SolanaCluster

// The module has no built-in endpoint for localnet, so point it at the
// validator explicitly. An explicit NUXT_PUBLIC_SOLANA_ENDPOINT always wins.
const solanaEndpoint
  = process.env.NUXT_PUBLIC_SOLANA_ENDPOINT
    || (solanaCluster === 'localnet' ? 'http://127.0.0.1:8899' : undefined)

// Every markdown file under content/<locale>/learn is a route. All five
// languages use the same slugs: English keeps `/learn/...`, and the other four
// live under `/<lang>/learn/...`. Nitro's crawler does not follow the card
// links on the index page, so every index and guide is listed here and
// prerendered as static HTML — which also keeps the content database out of
// the deployed server function's request path.
// Where Sentry says this build is running, so a preview crash is not counted as
// a production one. Vercel sets VERCEL_ENV on every deployment; a local build
// says development.
const releaseEnvironment
  = process.env.SENTRY_ENVIRONMENT
    || process.env.VERCEL_ENV
    || (process.env.NODE_ENV === 'production' ? 'production' : 'development')

// The release number is the workspace root's version, read at build time so the
// footer cannot drift from it: bumping package.json is the whole of a release.
const { version } = JSON.parse(
  readFileSync(new URL('../../package.json', import.meta.url), 'utf8')
) as { version: string }

function learnFiles(code: string): string[] {
  try {
    return readdirSync(new URL(`./content/${code}/learn`, import.meta.url))
  } catch {
    return []
  }
}

function blogFiles(code: string): string[] {
  try {
    return readdirSync(new URL(`./content/${code}/blog`, import.meta.url))
  } catch {
    return []
  }
}

const learnRoutes = LEARN_LOCALES.flatMap(({ code }) => [
  learnIndexPath(code),
  ...learnFiles(code)
    .filter(file => file.endsWith('.md'))
    .map(file => learnGuidePath(code, file.replace(/\.md$/, '')))
])
const blogRoutes = LEARN_LOCALES.flatMap(({ code }) => [
  blogIndexPath(code),
  ...blogFiles(code)
    .filter(file => file.endsWith('.md'))
    .map(file => blogPostPath(code, file.replace(/\.md$/, '')))
])
const blogMarkdownRoutes = LEARN_LOCALES.flatMap(({ code }) => [
  blogMarkdownPath(code),
  ...blogFiles(code)
    .filter(file => file.endsWith('.md'))
    .map(file => blogMarkdownPath(code, file.replace(/\.md$/, '')))
])
const localizedLearnRules = Object.fromEntries(
  LEARN_LOCALES
    .filter(({ code }) => code !== 'en')
    .flatMap(({ code }) => [
      [`/${code}/learn`, { prerender: true }],
      [`/${code}/learn/**`, { prerender: true }]
    ])
)
const localizedBlogRules = Object.fromEntries(
  LEARN_LOCALES
    .filter(({ code }) => code !== 'en')
    .flatMap(({ code }) => [
      [`/${code}/blog`, { prerender: true }],
      [`/${code}/blog/**`, { prerender: true }]
    ])
)

export default defineNuxtConfig({
  // `@nuxtjs/i18n` has to come before `@nuxt/ui` in this list: the UI module
  // looks for it during setup to hand its components the locale messages
  // ("Open menu", "Switch to dark mode", …), and a module registered later is
  // not there yet, which leaves those labels in English.
  // Vercel Web Analytics is not a module here: `app/plugins/vercel-analytics.
  // client.ts` starts it, because the module's own plugin cannot be given the
  // `beforeSend` that keeps invoices and tokens out of the URLs it reports.
  // The dashboard switch must be on, or its script 404s through the renderer.
  modules: [
    '@nuxt/eslint',
    '@nuxtjs/i18n',
    '@nuxt/ui',
    '@nuxt/content',
    '@vite-pwa/nuxt',
    '@vue-solana/nuxt',
    // Exception tracking only: the SDK is initialized by the two root config
    // files, and does nothing at all when `NUXT_PUBLIC_SENTRY_DSN` is empty.
    '@sentry/nuxt/module'
  ],

  // Source maps are generated, uploaded and then deleted from the output only
  // when a token is present. A build without one neither fails nor ships a
  // `.map` file, so a deploy that forgets the token leaks no source — it just
  // keeps having minified browser frames. `hidden` keeps the maps out of the
  // bundle's comments, and the deletion keeps them out of `public` once Sentry
  // has them, which is what makes them safe to generate at all.
  ...(process.env.SENTRY_AUTH_TOKEN
    ? {
        sourcemap: { client: 'hidden' as const },
        sentry: {
          org: process.env.SENTRY_ORG,
          project: process.env.SENTRY_PROJECT,
          authToken: process.env.SENTRY_AUTH_TOKEN,
          telemetry: false,
          sourcemaps: {
            filesToDeleteAfterUpload: ['.output/**/public/**/*.map']
          }
        }
      }
    : {}),

  devtools: {
    enabled: true
  },

  css: ['~/assets/css/main.css'],

  runtimeConfig: {
    // Server-only: where SSR (and the OG image route) reach the Axum API.
    // The browser keeps using the public apiBase (empty = same origin via
    // the dev proxy). Defaults to the local API in development; production
    // must set NUXT_API_INTERNAL_BASE to the deployed API origin.
    apiInternalBase: process.env.NUXT_API_INTERNAL_BASE || (process.env.NODE_ENV === 'production' ? '' : 'http://127.0.0.1:8787'),
    public: {
      // Empty means same origin. In dev Nitro proxies /api to the Axum
      // server below; in production set NUXT_PUBLIC_API_BASE to the API's
      // origin (it is deployed as its own Vercel project).
      apiBase: '',
      cluster: solanaCluster,
      // Where the browser repeats an RPC request the provider in
      // NUXT_PUBLIC_SOLANA_ENDPOINT did not answer. Empty means the cluster's
      // public endpoint (plugins/rpc-fallback.client.ts, plan 0013).
      solanaFallbackEndpoint: '',
      // 'on' routes deep-link wallets (iPhone) through the server-relayed
      // answers of plan 0022, so signing finishes in the installed app.
      // On by default; set NUXT_PUBLIC_RELAYED_WALLET_SIGNING=off to turn it off.
      relayedWalletSigning: 'on',
      // 'on' opens /kids and its links on the landing and signup pages, on
      // devnet only (plan 0035). Set it with NUXT_PUBLIC_KIDS_MODE.
      kidsMode: 'off',
      version,
      // Where the app is served from, for the metadata a crawler cannot resolve
      // relative to the page (`og:image`). The production origin by default;
      // NUXT_PUBLIC_SITE_URL points it at another host, such as a custom domain.
      siteUrl: process.env.NUXT_PUBLIC_SITE_URL || 'https://payvand-app.vercel.app',
      // Exception tracking and the funnel. Both are off until a key is set, and
      // either can be switched off again without a deploy of its own.
      sentry: {
        dsn: process.env.NUXT_PUBLIC_SENTRY_DSN || '',
        enabled: process.env.NUXT_PUBLIC_SENTRY_ENABLED || '',
        environment: releaseEnvironment
      },
      posthog: {
        key: process.env.NUXT_PUBLIC_POSTHOG_KEY || '',
        host: process.env.NUXT_PUBLIC_POSTHOG_HOST || 'https://eu.i.posthog.com',
        enabled: process.env.NUXT_PUBLIC_POSTHOG_ENABLED || ''
      }
    }
  },

  routeRules: {
    // `/` is rendered per request rather than prerendered: a page cached as one
    // static file cannot answer `Accept: text/markdown` with Markdown, and the
    // server's negotiation has to see the request. The page is still the same
    // page, rendered the same way, and it is fast to render.
    //
    // The sitemap is the opposite: it is a build artifact, and prerendering it
    // lets it read the guide list off disk while the build runs.
    '/sitemap.xml': { prerender: true },
    // The guides are markdown compiled at build time, so there is nothing per
    // request to render: ship them as static pages and keep the content
    // database out of the server function entirely.
    '/learn': { prerender: true },
    '/learn/**': { prerender: true },
    ...localizedLearnRules,
    // The blog is the same: markdown compiled at build time, shipped static.
    '/blog': { prerender: true },
    '/blog/**': { prerender: true },
    ...localizedBlogRules,
    // The seller form reads this device's wallet, its session key and, for the
    // camera flow, a live video stream: every input is browser state, so there
    // is nothing for the server to render.
    '/payment': { ssr: false },
    // The page was /sell before it was named for what it does, so links already
    // shared for it still land on the form.
    '/sell': { redirect: { to: '/payment', statusCode: 301 } },
    // The checkout is the scan target now, and it is as client-only as /pay:
    // it reads the invoice from the URL, the wallet and the allowance.
    '/p/**': { ssr: false },
    '/pay': { ssr: false },
    '/scan': { ssr: false },
    // Budget state lives in the wallet + localStorage, same reason.
    '/budget': { ssr: false },
    // Plan 0030: the wallet's own browser approving the installed app's
    // allowance. It reads the wallet and the chain, so nothing renders server-side.
    '/approve': { ssr: false },
    // Settings is a tab of the profile page now. Old links and push
    // notifications still use /settings, so send them to that tab.
    '/settings': { redirect: { to: '/profile?tab=settings', statusCode: 301 } },
    // The allowance card reads the chain for the connected wallet, and the
    // session and the account's own history live in localStorage: every input
    // is browser state, so there is nothing to render on the server.
    '/profile': { ssr: false },
    // Same auth middleware, which only runs in the browser: rendered on the
    // server the page was the admin panel, then the client redirected a
    // signed-out visitor to /signin and hydration reported a mismatch.
    '/admin': { ssr: false },
    // Kids mode: the nickname, progress and wallet are all browser state.
    '/kids': { ssr: false },
    '/kids/**': { ssr: false },
    // The shops pages are the same purchase and catalogue as the profile: the
    // subscription card reads a budget for the connected wallet, and a shop's
    // payment page prices an invoice from that wallet's chain state.
    '/shops': { ssr: false },
    '/shops/**': { ssr: false }
    // The customer's shop page is server-rendered so a shared link unfurls
    // with the shop's name, description and a branded image. The checkout
    // itself stays client-only: it only mounts once the buyer taps Pay, so no
    // wallet or Solana code runs during SSR.
  },

  // Listen on every interface so a phone on the same network can open the
  // app for testing (port 3001: 3000 is taken by another local project).
  // HTTPS matters beyond politeness: browsers only expose the camera
  // (getUserMedia) in a secure context, so plain http:// on the LAN IP
  // cannot scan QR codes.
  devServer: {
    host: '0.0.0.0',
    port: 3001,
    https: {
      key: './.certs/dev-key.pem',
      cert: './.certs/dev.pem'
    }
  },

  compatibilityDate: '2026-06-30',

  nitro: {
    prerender: {
      routes: [...learnRoutes, ...blogRoutes, ...blogMarkdownRoutes, '/sitemap.xml']
    },
    // The mobile wallet adapter drags in two versions of @noble/curves and
    // @noble/hashes (1.x for @solana/wallet-standard-util, 2.x for the protocol
    // itself). Nitro externalizes each into .nitro/<name>@version, where the
    // 1.x copy's own `@noble/hashes/crypto` import resolves through the hoisted
    // 2.x package and fails on Node ("Package subpath './crypto' is not
    // defined"), turning every server-rendered page that imports the checkout
    // (/r, /s) into a 500. Bundling the adapter with its @noble dependencies
    // keeps each lookup inside the right copy.
    externals: {
      inline: ['@noble/', '@solana-mobile/']
    },
    // `pnpm dev` forwards API calls to the local Axum server. The prefixes
    // are listed explicitly instead of a single `/api` rule: Nuxt Icon also
    // serves its collections from `/api/_nuxt_icon/*`, and a blanket `/api`
    // proxy would swallow those requests and force the CDN fallback.
    devProxy: {
      '/api/auth': {
        target: 'http://127.0.0.1:8787/api/auth',
        changeOrigin: true
      },
      // The account's own on-chain history, read by /profile. Its own prefix:
      // it is not under /api/auth, so without this rule the browser's call
      // falls through to Nitro and comes back "Page not found".
      '/api/me': {
        target: 'http://127.0.0.1:8787/api/me',
        changeOrigin: true
      },
      '/api/payments': {
        target: 'http://127.0.0.1:8787/api/payments',
        changeOrigin: true
      },
      // Wallet sessions (plan 0022) and allowance tickets (plan 0030).
      '/api/wallet': {
        target: 'http://127.0.0.1:8787/api/wallet',
        changeOrigin: true
      },
      // A reusable code is stored and minted here, so its page works in dev
      // the way it does in production.
      '/api/reusable': {
        target: 'http://127.0.0.1:8787/api/reusable',
        changeOrigin: true
      },
      // Wallets ask the API for a transaction; in dev the QR points at this
      // origin, so forward that request to the Axum server.
      '/api/solana-pay': {
        target: 'http://127.0.0.1:8787/api/solana-pay',
        changeOrigin: true
      },
      '/api/discounts': {
        target: 'http://127.0.0.1:8787/api/discounts',
        changeOrigin: true
      },
      '/api/waitlist': {
        target: 'http://127.0.0.1:8787/api/waitlist',
        changeOrigin: true
      },
      // The seller's shops and their products, read by /profile and the shop
      // pages.
      '/api/shops': {
        target: 'http://127.0.0.1:8787/api/shops',
        changeOrigin: true
      },
      // The shops subscription read by /shops: without this the card's status
      // request fell through to Nitro and came back 404, so the page could not
      // be seen working against the local API at all.
      '/api/subscription': {
        target: 'http://127.0.0.1:8787/api/subscription',
        changeOrigin: true
      },
      '/api/health': {
        target: 'http://127.0.0.1:8787/api/health',
        changeOrigin: true
      },
      // Readiness, which answers 503 until the database is reachable. It has its
      // own rule like every other prefix, so a local check reaches the Axum
      // server instead of Nitro's 404 — and the proxy test holds the list to the
      // API's route table, which is what caught it missing.
      '/api/ready': {
        target: 'http://127.0.0.1:8787/api/ready',
        changeOrigin: true
      },
      // The /start page's test-token card: its status and the one claim.
      '/api/faucet': {
        target: 'http://127.0.0.1:8787/api/faucet',
        changeOrigin: true
      },
      // The fee payer for sponsored payments, and the settle that follows.
      '/api/sponsor': {
        target: 'http://127.0.0.1:8787/api/sponsor',
        changeOrigin: true
      },
      // The program config the fee preview and payment builder read.
      '/api/config': {
        target: 'http://127.0.0.1:8787/api/config',
        changeOrigin: true
      },
      // The settings page's notifications card: the VAPID key, this device's
      // subscription and the test send.
      '/api/push': {
        target: 'http://127.0.0.1:8787/api/push',
        changeOrigin: true
      },
      // Admin routes, so /admin and the header's account menu work in dev
      // the same way they do against the deployed API.
      '/api/admin': {
        target: 'http://127.0.0.1:8787/api/admin',
        changeOrigin: true
      },
      // The API's own reference page and the spec it renders.
      '/api/docs': {
        target: 'http://127.0.0.1:8787/api/docs',
        changeOrigin: true
      },
      '/api/openapi.json': {
        target: 'http://127.0.0.1:8787/api/openapi.json',
        changeOrigin: true
      }
      // Not /api/cron: Vercel Cron calls the API project directly, never
      // through this origin. devProxy.test.ts checks this list against the
      // API's route table and the app's own calls.
    }
  },

  // No Vite workarounds for the Solana module: `@vue-solana/nuxt` 4.11+ builds
  // its server context from a subscription-free read-only client, so Kit's Node
  // `ws` channel never reaches the bundle and `ssr.external: ['ws']` is not
  // needed; 4.12+ pre-bundles `qrcode` from the module itself, so the app does
  // not list it in `optimizeDeps.include` or depend on it directly.

  eslint: {
    config: {
      stylistic: {
        commaDangle: 'never',
        braceStyle: '1tbs'
      }
    }
  },

  // Every word the app shows lives in i18n/locales/<locale>.json; nothing is
  // written into a template, so a second language is a second file and no
  // component changes. `no_prefix` keeps the URLs exactly as they are: these
  // are QR targets and wallet hand-offs, and an /en/ in front of an invoice
  // link would break every code already printed or shown.
  i18n: {
    // URLs never carry the locale: payment links are permanent and printed QR
    // codes point at them, so a shared link must read the same to everyone.
    strategy: 'no_prefix',
    defaultLocale: 'en',
    locales: [
      { code: 'en', language: 'en-US', name: 'English', file: 'en.json' },
      { code: 'fa', language: 'fa-IR', name: 'فارسی', dir: 'rtl', file: 'fa.json' },
      { code: 'fr', language: 'fr-FR', name: 'Français', file: 'fr.json' },
      { code: 'de', language: 'de-DE', name: 'Deutsch', file: 'de.json' },
      { code: 'es', language: 'es-ES', name: 'Español', file: 'es.json' },
      { code: 'ja', language: 'ja-JP', name: '日本語', file: 'ja.json' },
      { code: 'ko', language: 'ko-KR', name: '한국어', file: 'ko.json' }
    ],
    // The choice made on the settings page is kept in a cookie so it survives
    // a reload, and a first visit follows the browser's own language.
    detectBrowserLanguage: {
      useCookie: true,
      cookieKey: 'payvand.locale'
    }
  },

  // Every icon comes from the three Iconify collections installed in
  // package.json, and this makes them part of the build instead of a request.
  // Without `clientBundle.scan` the module ships no icons: each one is asked of
  // `/api/_nuxt_icon` after the page has painted, so an icon on a card arrived
  // a beat after the text around it — most visibly on the pages that are
  // client-only (payment, profile, shops), where nothing is inlined from the
  // server render. The scan reads the source for `i-lucide-*` names, which are
  // all literals here, and inlines those SVGs into the client chunk; Nuxt UI
  // adds the ones its own components use through `icon:clientBundleIcons`.
  // The server bundle stays for any name the scan cannot see, and listing the
  // collections keeps every icon served from the installed packages.
  // `fallbackToApi: false` closes the last remote path: a name outside these
  // collections fails locally instead of asking api.iconify.design.
  icon: {
    clientBundle: {
      scan: true,
      // Comfortably above the whole lucide set this app uses, so the scanner
      // never silently drops an icon once more are added.
      sizeLimitKb: 512
    },
    serverBundle: {
      collections: ['lucide', 'simple-icons', 'circle-flags']
    },
    fallbackToApi: false
  },

  // Installable app: the module emits the web manifest, links it from every
  // page and registers a service worker that precaches the build assets.
  // `autoUpdate` keeps the installed app on the current release; the worker
  // deliberately caches no navigation responses, because an invoice or a
  // payment status read from a cache would be a stale one.
  pwa: {
    // A new deployment installs a new service worker. Taking over immediately
    // reloads the page under whoever is on it, which on the checkout can land
    // mid-payment; the update waits instead and app/plugins/update.client.ts
    // offers it.
    registerType: 'prompt',
    // The worker is ours now, not Workbox's generated one: it has to listen for
    // `push` and `notificationclick`, which a generated worker has nowhere to
    // put. It still precaches the build's hashed assets, and it still waits for
    // the update prompt to say `SKIP_WAITING`. `build-sw` because the source
    // lives in app/, not public/: the module bundles it and fills in
    // `self.__WB_MANIFEST`. The output takes the source's name, sw.js.
    strategies: 'build-sw',
    manifest: {
      id: '/',
      // The launch splash prints this under the icon and truncates anything
      // long, so it is the name alone; the tagline lives in `description`.
      name: 'Payvand',
      short_name: 'Payvand',
      description: 'Take payment with a QR code, or scan one and pay from your wallet.',
      lang: 'en',
      categories: ['finance', 'business'],
      start_url: '/',
      scope: '/',
      display: 'standalone',
      // Matches the logo's navy, so the launch splash and the app window share
      // one colour instead of flashing white before the dark theme loads.
      theme_color: MARK_BACKGROUND,
      background_color: MARK_BACKGROUND,
      icons: [
        { src: '/pwa-192x192.png', sizes: '192x192', type: 'image/png' },
        { src: '/pwa-512x512.png', sizes: '512x512', type: 'image/png' },
        // Full-bleed navy so launchers that crop icons to a circle keep the
        // mark intact.
        { src: '/pwa-maskable-512x512.png', sizes: '512x512', type: 'image/png', purpose: 'maskable' }
      ]
    },
    buildSW: {
      // Resolved from the project root, not from `app/`.
      swSrc: 'app/service-worker/sw.js',
      globPatterns: ['**/*.{js,css,png,svg,ico,woff2}'],
      // Only wallets and explorers load the NFT pictures; the app has the SVGs.
      globIgnores: ['**/node_modules/**/*', 'badges/nft/**']
    }
  },

  solana: {
    cluster: solanaCluster,
    autoConnect: true,
    ...(solanaEndpoint ? { endpoint: solanaEndpoint } : {})
  }
})
