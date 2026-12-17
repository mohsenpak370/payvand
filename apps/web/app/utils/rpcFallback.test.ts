import { describe, expect, it, vi } from 'vitest'
import {
  createFallbackFetch,
  fallbackEndpoint,
  QUOTA_COOLDOWN_MS,
  redactEndpoint,
  THROUGHPUT_COOLDOWN_MS
} from './rpcFallback'

const PRIMARY = 'https://solana-devnet.g.alchemy.com/v2/secret-key'
const FALLBACK = 'https://api.devnet.solana.com'
const BODY = '{"jsonrpc":"2.0","id":1,"method":"getLatestBlockhash"}'

function harness(answer: (url: string, init?: RequestInit) => Promise<Response>) {
  let clock = 1_000
  const calls: { url: string, body: unknown }[] = []
  const baseFetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = String(input)
    calls.push({ url, body: init?.body })
    return answer(url, init)
  }) as unknown as typeof fetch
  const onFallback = vi.fn()
  const wrapped = createFallbackFetch({
    primary: PRIMARY,
    fallback: FALLBACK,
    baseFetch,
    now: () => clock,
    timeoutMs: 50,
    retryDelayMs: 0,
    onFallback
  })
  const send = () => wrapped(PRIMARY, { method: 'POST', body: BODY })
  return { calls, onFallback, send, advance: (ms: number) => {
    clock += ms
  }, wrapped }
}

const ok = () => Promise.resolve(new Response('{"result":1}', { status: 200 }))

describe('fallbackEndpoint', () => {
  it('uses the public endpoint of the cluster', () => {
    expect(fallbackEndpoint('devnet', PRIMARY)).toBe(FALLBACK)
    expect(fallbackEndpoint('mainnet', PRIMARY)).toBe('https://api.mainnet.solana.com')
  })
  it('prefers an explicit fallback', () => {
    expect(fallbackEndpoint('devnet', PRIMARY, 'https://other.example')).toBe('https://other.example')
  })
  it('has none without a provider, on localnet, or when the primary is already public', () => {
    expect(fallbackEndpoint('devnet', undefined)).toBeNull()
    expect(fallbackEndpoint('localnet', 'http://127.0.0.1:8899')).toBeNull()
    expect(fallbackEndpoint('devnet', `${FALLBACK}/`)).toBeNull()
  })
})

describe('createFallbackFetch', () => {
  it('leaves every other request alone', async () => {
    const h = harness(ok)
    await h.wrapped('https://api.example/thing')
    expect(h.calls.map(c => c.url)).toEqual(['https://api.example/thing'])
  })

  it('returns the provider answer when it answers', async () => {
    const h = harness(ok)
    const response = await h.send()
    expect(response.status).toBe(200)
    expect(h.calls.map(c => c.url)).toEqual([PRIMARY])
    expect(h.onFallback).not.toHaveBeenCalled()
  })

  it('repeats the same body on the fallback when the provider does not answer', async () => {
    const h = harness(url => url === PRIMARY ? Promise.reject(new TypeError('Failed to fetch')) : ok())
    const response = await h.send()
    expect(response.status).toBe(200)
    expect(h.calls).toEqual([{ url: PRIMARY, body: BODY }, { url: FALLBACK, body: BODY }])
    expect(h.onFallback).toHaveBeenCalledWith('no answer', THROUGHPUT_COOLDOWN_MS)
  })

  it('falls back on a timeout', async () => {
    const h = harness((url, init) => url === PRIMARY
      ? new Promise((_, reject) => init?.signal?.addEventListener('abort', () => reject(new Error('aborted'))))
      : ok())
    await h.send()
    expect(h.calls.map(c => c.url)).toEqual([PRIMARY, FALLBACK])
    expect(h.onFallback).toHaveBeenCalledWith('timeout', THROUGHPUT_COOLDOWN_MS)
  })

  it.each([
    [429, THROUGHPUT_COOLDOWN_MS],
    [503, THROUGHPUT_COOLDOWN_MS],
    [401, QUOTA_COOLDOWN_MS],
    [403, QUOTA_COOLDOWN_MS]
  ])('falls back on HTTP %i with the matching cooldown', async (status, cooldown) => {
    const h = harness(url => url === PRIMARY ? Promise.resolve(new Response('', { status })) : ok())
    await h.send()
    expect(h.calls.map(c => c.url)).toEqual([PRIMARY, FALLBACK])
    expect(h.onFallback).toHaveBeenCalledWith(`HTTP ${status}`, cooldown)
  })

  it('never falls back on a chain answer', async () => {
    const h = harness(() => Promise.resolve(new Response('{"error":{"code":-32002}}', { status: 200 })))
    await h.send()
    expect(h.calls.map(c => c.url)).toEqual([PRIMARY])
  })

  it('skips the provider while the breaker is open, then tries it again', async () => {
    let down = true
    const h = harness(url => url === PRIMARY && down ? Promise.reject(new TypeError('Failed to fetch')) : ok())
    await h.send()
    await h.send()
    expect(h.calls.map(c => c.url)).toEqual([PRIMARY, FALLBACK, FALLBACK])
    expect(h.onFallback).toHaveBeenCalledTimes(1)

    down = false
    h.advance(THROUGHPUT_COOLDOWN_MS)
    await h.send()
    expect(h.calls.map(c => c.url).at(-1)).toBe(PRIMARY)
  })

  it('asks the provider again when the public endpoint refuses too', async () => {
    // The provider paced one request; the public endpoint, stricter still,
    // refuses the repeat. One 429 must not become a failed request.
    let primaryCalls = 0
    const h = harness((url) => {
      if (url === FALLBACK) return Promise.resolve(new Response('', { status: 429 }))
      primaryCalls += 1
      return primaryCalls === 1
        ? Promise.resolve(new Response('', { status: 429 }))
        : ok()
    })

    const response = await h.send()
    expect(response.status).toBe(200)
    expect(h.calls.map(c => c.url)).toEqual([PRIMARY, FALLBACK, PRIMARY])
    expect(h.calls.every(c => c.body === BODY)).toBe(true)

    // The provider answered, so the breaker is closed again: the next request
    // goes straight to it instead of the public endpoint.
    await h.send()
    expect(h.calls.map(c => c.url).at(-1)).toBe(PRIMARY)
    expect(h.calls).toHaveLength(4)
  })

  it('gives the provider retry the same deadline as the first request', async () => {
    // The breaker opened because the provider stopped answering. Asked again
    // after the public endpoint refused, it must not hold the page forever.
    const h = harness((url, init) => url === FALLBACK
      ? Promise.resolve(new Response('', { status: 429 }))
      : new Promise((_, reject) =>
          init?.signal?.addEventListener('abort', () => reject(new Error('aborted')))))

    const response = await h.send()
    expect(response.status).toBe(429)
    expect(h.calls.map(c => c.url)).toEqual([PRIMARY, FALLBACK, PRIMARY])
  })

  it('returns the refusal when both endpoints keep refusing', async () => {
    const h = harness(() => Promise.resolve(new Response('', { status: 429 })))
    const response = await h.send()
    expect(response.status).toBe(429)
    expect(h.calls.map(c => c.url)).toEqual([PRIMARY, FALLBACK, PRIMARY])
  })

  it('does not fall back when the caller aborted', async () => {
    const h = harness((url, init) => new Promise((_, reject) =>
      init?.signal?.addEventListener('abort', () => reject(new Error('aborted')))))
    const caller = new AbortController()
    const pending = h.wrapped(PRIMARY, { method: 'POST', body: BODY, signal: caller.signal })
    caller.abort()
    await expect(pending).rejects.toThrow('aborted')
    expect(h.calls.map(c => c.url)).toEqual([PRIMARY])
    expect(h.onFallback).not.toHaveBeenCalled()
  })
})

describe('redactEndpoint', () => {
  it('drops the key path', () => {
    expect(redactEndpoint(PRIMARY)).toBe('https://solana-devnet.g.alchemy.com')
  })
})
