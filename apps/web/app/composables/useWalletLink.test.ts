import { beforeEach, describe, expect, it, vi } from 'vitest'
import nacl from 'tweetnacl'
import { decodeBase58, encodeBase58 } from '~/utils/base58'
import { LINK_STORAGE_KEY, linkWalletById, walletSession } from '~/utils/walletLink'
import { useWalletLink } from './useWalletLink'

/**
 * Plan 0022, Phase 3: the loop that starts a request and collects its answer,
 * with the API and the wallet played by this test.
 */

function memoryStorage() {
  const map = new Map<string, string>()
  return {
    getItem: (key: string) => map.get(key) ?? null,
    setItem: (key: string, value: string) => void map.set(key, value),
    removeItem: (key: string) => void map.delete(key)
  }
}

const PHANTOM = linkWalletById('phantom')!
const ADDRESS = '7Ytt1gCkR5NuMVV6sHYrC3Wt8UwdgVspZGJXjLcU4Vqy'
const SESSION = {
  id: 'session-1',
  poll_token: 'poll-1',
  answer_key: 'answer-1',
  expires_at: 1
}

/** A document that is in front, as the app is while it waits. */
function withDocument(): void {
  vi.stubGlobal('document', {
    visibilityState: 'visible',
    addEventListener: vi.fn(),
    removeEventListener: vi.fn()
  })
}

/** The API: a session on POST, then each queued poll answer in turn. */
function apiWith(...polls: ({ state: string, answer?: string } | Error)[]) {
  const queue = [...polls]
  return vi.fn(async (path: string) => {
    if (path === '/api/wallet/sessions') return SESSION
    const next = queue.shift()
    if (next instanceof Error) throw next
    return next ?? { state: 'pending' }
  })
}

/** The wallet's answer, sealed to the public key the app put in its URL. */
function answerFor(linkUrl: string): string {
  const dappPublic = new URL(linkUrl).searchParams.get('dapp_encryption_public_key')!
  const wallet = nacl.box.keyPair()
  const shared = nacl.box.before(decodeBase58(dappPublic), wallet.secretKey)
  const nonce = nacl.randomBytes(nacl.box.nonceLength)
  const data = nacl.box.after(
    new TextEncoder().encode(JSON.stringify({ public_key: ADDRESS, session: 'wallet-session-1' })),
    nonce,
    shared
  )
  return `?${new URLSearchParams({
    data: encodeBase58(data),
    nonce: encodeBase58(nonce),
    phantom_encryption_public_key: encodeBase58(wallet.publicKey)
  })}`
}

const options = {
  appUrl: 'https://payvand.app',
  redirectUrl: 'https://payvand.app/wallet/return',
  cluster: 'devnet'
}

beforeEach(() => {
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { apiBase: '', cluster: 'devnet' } }))
  vi.stubGlobal('authHeaders', () => ({}))
  Object.defineProperty(globalThis, 'localStorage', {
    value: memoryStorage(),
    configurable: true,
    writable: true
  })
})

describe('start', () => {
  it('asks for a session, keeps the request, and builds the wallet URL', async () => {
    vi.stubGlobal('$fetch', apiWith())
    const link = useWalletLink()

    const url = await link.start(PHANTOM, 'connect', undefined, options)

    expect(url).toContain('https://phantom.app/ul/v1/connect')
    expect(link.waiting.value).toBe(true)
    const kept = JSON.parse(localStorage.getItem(LINK_STORAGE_KEY)!)
    expect(kept.pending).toMatchObject({ sessionId: 'session-1', walletId: 'phantom', method: 'connect' })
    vi.unstubAllGlobals()
  })

  it('reports a session it could not start, and keeps nothing', async () => {
    vi.stubGlobal('$fetch', vi.fn(async () => {
      throw new Error('the API is down')
    }))
    const link = useWalletLink()

    const url = await link.start(PHANTOM, 'connect', undefined, options)

    expect(url).toBeNull()
    expect(link.failure.value).toMatch(/API is down/)
    expect(JSON.parse(localStorage.getItem(LINK_STORAGE_KEY)!).pending).toBeUndefined()
    vi.unstubAllGlobals()
  })
})

describe('resume', () => {
  it('keeps waiting while the wallet has not answered', async () => {
    vi.stubGlobal('$fetch', apiWith({ state: 'pending' }))
    const link = useWalletLink()
    await link.start(PHANTOM, 'connect', undefined, options)

    expect(await link.resume()).toBeNull()
    expect(link.waiting.value).toBe(true)
    expect(link.failure.value).toBe('')
    vi.unstubAllGlobals()
  })

  it('opens a connect once, remembers the wallet, and forgets the request', async () => {
    vi.stubGlobal('$fetch', apiWith())
    const link = useWalletLink()
    const linkUrl = (await link.start(PHANTOM, 'connect', undefined, options))!
    vi.stubGlobal('$fetch', apiWith({ state: 'answered', answer: answerFor(linkUrl) }))

    const answer = await link.resume()

    expect(answer).toEqual({
      kind: 'connect',
      address: ADDRESS,
      session: 'wallet-session-1',
      walletEncryptionKey: expect.any(String)
    })
    expect(walletSession('phantom')?.address).toBe(ADDRESS)
    expect(link.waiting.value).toBe(false)
    expect(JSON.parse(localStorage.getItem(LINK_STORAGE_KEY)!).pending).toBeUndefined()
    vi.unstubAllGlobals()
  })

  it('stops on a session that was already read', async () => {
    vi.stubGlobal('$fetch', apiWith())
    const link = useWalletLink()
    await link.start(PHANTOM, 'connect', undefined, options)
    vi.stubGlobal('$fetch', apiWith(Object.assign(new Error('consumed'), { statusCode: 409 })))

    expect(await link.resume()).toBeNull()
    expect(link.failure.value).toMatch(/already read/)
    expect(JSON.parse(localStorage.getItem(LINK_STORAGE_KEY)!).pending).toBeUndefined()
    vi.unstubAllGlobals()
  })

  it('has nothing to read without a pending request', async () => {
    vi.stubGlobal('$fetch', apiWith())
    const link = useWalletLink()

    expect(await link.resume()).toBeNull()
    expect(link.waiting.value).toBe(false)
    vi.unstubAllGlobals()
  })
})

describe('follow', () => {
  it('runs no timer when no request is open', async () => {
    vi.useFakeTimers()
    const api = apiWith()
    vi.stubGlobal('$fetch', api)
    withDocument()
    const link = useWalletLink()

    const stop = link.follow(() => {})
    await vi.advanceTimersByTimeAsync(30_000)

    expect(api).not.toHaveBeenCalled()
    stop()
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('stops asking once the answer arrives', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('$fetch', apiWith())
    withDocument()
    const link = useWalletLink()
    const linkUrl = (await link.start(PHANTOM, 'connect', undefined, options))!
    const api = apiWith({ state: 'answered', answer: answerFor(linkUrl) })
    vi.stubGlobal('$fetch', api)

    const answers: unknown[] = []
    const stop = link.follow(answer => answers.push(answer))
    await vi.advanceTimersByTimeAsync(3_000)

    expect(answers).toHaveLength(1)
    const asked = api.mock.calls.length
    await vi.advanceTimersByTimeAsync(30_000)
    expect(api.mock.calls.length).toBe(asked)
    stop()
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('stops asking when the request is cancelled', async () => {
    vi.useFakeTimers()
    vi.stubGlobal('$fetch', apiWith())
    withDocument()
    const link = useWalletLink()
    await link.start(PHANTOM, 'connect', undefined, options)
    const api = apiWith({ state: 'pending' })
    vi.stubGlobal('$fetch', api)

    const stop = link.follow(() => {})
    // `follow` looks once at once; only what comes after the cancel matters.
    await vi.advanceTimersByTimeAsync(0)
    const asked = api.mock.calls.length
    link.cancel()
    await vi.advanceTimersByTimeAsync(30_000)

    expect(api.mock.calls.length).toBe(asked)
    stop()
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })
})

describe('the connect key pair', () => {
  it('signs with the key pair the connect was made with', async () => {
    withDocument()
    vi.stubGlobal('$fetch', apiWith())
    const link = useWalletLink()
    const connectUrl = (await link.start(PHANTOM, 'connect', undefined, options))!
    vi.stubGlobal('$fetch', apiWith({ state: 'answered', answer: answerFor(connectUrl) }))
    await link.resume()

    vi.stubGlobal('$fetch', apiWith())
    const signUrl = (await link.start(PHANTOM, 'signTransaction', '3Bxs', options))!

    // The wallet's session is bound to the connect's key: a fresh one is refused.
    expect(new URL(signUrl).searchParams.get('dapp_encryption_public_key'))
      .toBe(new URL(connectUrl).searchParams.get('dapp_encryption_public_key'))
    vi.unstubAllGlobals()
  })
})

describe('request', () => {
  it('resolves with the answer once the wallet has given one', async () => {
    withDocument()
    const link = useWalletLink()
    let connectUrl = ''
    const api = vi.fn(async (path: string) => {
      if (path === '/api/wallet/sessions') return SESSION
      return { state: 'answered', answer: answerFor(connectUrl) }
    })
    vi.stubGlobal('$fetch', api)
    vi.stubGlobal('window', { location: { origin: 'https://payvand.app', assign: (url: string) => (connectUrl = url) } })

    const answer = await link.request(PHANTOM, 'connect')

    expect(answer).toMatchObject({ kind: 'connect', address: ADDRESS })
    vi.unstubAllGlobals()
  })

  it('rejects when the request cannot start', async () => {
    withDocument()
    vi.stubGlobal('$fetch', vi.fn(async () => {
      throw new Error('the API is down')
    }))
    const link = useWalletLink()

    await expect(link.request(PHANTOM, 'connect')).rejects.toThrow('the API is down')
    vi.unstubAllGlobals()
  })
})
