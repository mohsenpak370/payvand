/**
 * The browser's half of plan 0013's fallback: when the configured RPC provider
 * (Alchemy) does not answer, or refuses for its own reasons, the same JSON-RPC
 * request is repeated on the cluster's public endpoint.
 *
 * `@vue-solana/nuxt` builds its Kit client internally and takes no transport,
 * but Kit's HTTP transport calls the global `fetch` on every request. So the
 * seam is `fetch` itself, narrowed to requests whose URL is the provider's: no
 * other request is touched.
 *
 * The rules match the API's `payments::provider`:
 * - Only the provider's failures fall back: no answer (a network error, a
 *   refused CORS preflight, a timeout), HTTP 401/403/429 and 5xx. A JSON-RPC
 *   error in a 200 is the chain's answer and is returned as it came.
 * - The request is repeated byte for byte. A `sendTransaction` carries its own
 *   signature, so resending it is the same transaction, never a second one.
 * - A breaker skips the provider for a while after it fails (60 s for pacing or
 *   no answer, 15 min for a refused key or a spent month), so a burst of reads
 *   does not each pay a failed round trip first.
 * - When the public endpoint refuses as well, the provider is asked once more
 *   before the request fails: the public endpoint is the stricter of the two,
 *   so sending everything there for the whole cooldown turned one 429 into a
 *   minute of them.
 * - Nothing here changes which endpoint a payment *records*: that identity comes
 *   from the API and the payment code, not from where the browser's read went.
 */

/** Skip the provider this long after it paced us or did not answer. */
export const THROUGHPUT_COOLDOWN_MS = 60_000
/** …and this long after a refusal that will not clear by itself. */
export const QUOTA_COOLDOWN_MS = 15 * 60_000
/** How long a provider request may take before it counts as no answer. */
export const PROVIDER_TIMEOUT_MS = 8_000
/**
 * How long to wait before asking the provider again when the public endpoint
 * refused too. The public endpoint paces far harder than a provider, so it
 * refusing is no reason to fail a request the provider may answer a moment
 * later: its own pacing clears long before the cooldown does.
 */
export const PRIMARY_RETRY_DELAY_MS = 500

/** The public endpoint of each cluster that has one. */
const PUBLIC_ENDPOINTS: Record<string, string> = {
  'devnet': 'https://api.devnet.solana.com',
  'testnet': 'https://api.testnet.solana.com',
  'mainnet': 'https://api.mainnet.solana.com',
  'mainnet-beta': 'https://api.mainnet.solana.com'
}

/**
 * Where a refused provider request goes instead, or null for none. An explicit
 * fallback wins; a localnet validator has none, since a public endpoint would
 * answer from a different ledger; and a primary that already is the public
 * endpoint has nothing to fall back to.
 */
export function fallbackEndpoint(
  cluster: string,
  primary: string | undefined,
  explicit?: string
): string | null {
  if (!primary) return null
  const fallback = explicit || PUBLIC_ENDPOINTS[cluster]
  if (!fallback || cluster === 'localnet') return null
  if (stripSlash(fallback) === stripSlash(primary)) return null
  return fallback
}

/**
 * How long to skip the provider after this HTTP status, or null when the
 * status is not the provider's failure.
 */
export function cooldownForStatus(status: number): number | null {
  if (status === 401 || status === 403) return QUOTA_COOLDOWN_MS
  if (status === 429 || status >= 500) return THROUGHPUT_COOLDOWN_MS
  return null
}

/** Scheme, host and port only: the provider's URL carries its key in the path. */
export function redactEndpoint(url: string): string {
  try {
    return new URL(url).origin
  } catch {
    return '<endpoint>'
  }
}

type Fetch = typeof globalThis.fetch

export interface FallbackFetchOptions {
  primary: string
  fallback: string
  baseFetch: Fetch
  now?: () => number
  timeoutMs?: number
  /** Told once per transition, with origins only. */
  onFallback?: (reason: string, cooldownMs: number) => void
  /** Overrides `PRIMARY_RETRY_DELAY_MS`, for tests. */
  retryDelayMs?: number
}

/**
 * A `fetch` that sends provider requests through the fallback when the provider
 * fails, and every other request straight to `baseFetch`.
 */
export function createFallbackFetch(options: FallbackFetchOptions): Fetch {
  const { primary, fallback, baseFetch } = options
  const now = options.now ?? Date.now
  const timeoutMs = options.timeoutMs ?? PROVIDER_TIMEOUT_MS
  const retryDelayMs = options.retryDelayMs ?? PRIMARY_RETRY_DELAY_MS
  const primaryUrl = stripSlash(primary)
  let openUntil = 0

  function trip(reason: string, cooldownMs: number) {
    const announce = now() >= openUntil
    openUntil = now() + cooldownMs
    if (announce) options.onFallback?.(reason, cooldownMs)
  }

  return async function fallbackFetch(input, init) {
    const url = urlOf(input)
    if (url === null || stripSlash(url) !== primaryUrl) {
      return baseFetch(input, init)
    }
    // Kit sends a string body; a Request is read once here so it can be sent
    // twice.
    const request = input instanceof Request ? input : null
    const body = init?.body ?? (request ? await request.clone().text() : undefined)
    const headers = init?.headers ?? request?.headers
    const method = init?.method ?? request?.method ?? 'POST'
    const callerSignal = init?.signal ?? request?.signal ?? undefined
    /**
     * One provider request, given up after `timeoutMs`. Kit's requests carry
     * no deadline of their own, so a provider that stops answering would
     * otherwise hold the page forever. Returns the timeout's signal too, so a
     * caller can tell "too slow" from "no answer".
     */
    async function askPrimary(): Promise<{ response?: Response, error?: unknown, timedOut: boolean }> {
      const timeout = new AbortController()
      const timer = setTimeout(() => timeout.abort(), timeoutMs)
      const onCallerAbort = () => timeout.abort()
      callerSignal?.addEventListener('abort', onCallerAbort, { once: true })
      try {
        const response = await baseFetch(primary, { ...init, method, headers, body, signal: timeout.signal })
        return { response, timedOut: false }
      } catch (error) {
        return { error, timedOut: timeout.signal.aborted }
      } finally {
        clearTimeout(timer)
        callerSignal?.removeEventListener('abort', onCallerAbort)
      }
    }

    /**
     * The public endpoint's answer, unless it refused too: then the provider
     * gets one more try, and its answer wins when it gives one. A
     * `sendTransaction` is the same signed bytes every time, so this can never
     * become a second transaction.
     */
    async function toFallback(): Promise<Response> {
      let refused: Response | null = null
      try {
        const response = await baseFetch(fallback, { ...init, method, headers, body, signal: callerSignal })
        if (cooldownForStatus(response.status) === null) return response
        refused = response
      } catch (error) {
        if (callerSignal?.aborted) throw error
      }
      await new Promise(resolve => setTimeout(resolve, retryDelayMs))
      const retried = await askPrimary()
      if (callerSignal?.aborted) throw retried.error ?? new DOMException('Aborted', 'AbortError')
      if (retried.response && cooldownForStatus(retried.response.status) === null) {
        // The provider is back: stop sending everything elsewhere.
        openUntil = 0
        return retried.response
      }
      if (refused) return refused
      if (retried.response) return retried.response
      throw retried.error
    }

    if (now() < openUntil) return toFallback()

    const first = await askPrimary()
    if (first.response) {
      const cooldown = cooldownForStatus(first.response.status)
      if (cooldown === null) return first.response
      trip(`HTTP ${first.response.status}`, cooldown)
      return toFallback()
    }
    // The caller gave up: that is not the provider's failure, and there is
    // nobody left to answer.
    if (callerSignal?.aborted) throw first.error
    trip(first.timedOut ? 'timeout' : 'no answer', THROUGHPUT_COOLDOWN_MS)
    return toFallback()
  }
}

function urlOf(input: Parameters<Fetch>[0]): string | null {
  if (typeof input === 'string') return input
  if (input instanceof URL) return input.href
  if (input instanceof Request) return input.url
  return null
}

function stripSlash(url: string): string {
  return url.endsWith('/') ? url.slice(0, -1) : url
}
