import { computed, ref } from 'vue'
import {
  type LinkAnswer,
  type LinkMethod,
  type LinkWallet,
  buildLinkUrl,
  clearPendingLink,
  newLinkKeyPair,
  pendingLink,
  readLinkAnswer,
  savePendingLink,
  saveWalletSession,
  sessionKeyPair,
  walletSession
} from '~/utils/walletLink'

/**
 * One wallet request at a time, from the tap that starts it to the answer the
 * app collects in whatever browser it lands in.
 *
 * The wallet leaves the app, so nothing here can wait on a promise across the
 * gap: `start` writes the pending request and hands the URL to the caller, and
 * `resume` picks the answer up when the app is in front again. `follow` is the
 * loop that keeps asking while the app is open, and stops on the first answer,
 * on a session that is gone, or when the caller stops it.
 */

/** How often the app asks the API while it waits. */
export const POLL_INTERVAL_MS = 3_000

interface SessionCreated {
  id: string
  poll_token: string
  answer_key: string
  expires_at: number
}

/** Where this deployment is, for the wallet's `app_url` and the return page. */
function linkOptions(): { appUrl: string, redirectUrl: string, cluster: string } {
  const origin = typeof window === 'undefined' ? 'https://payvand.app' : window.location.origin
  const cluster = String(useRuntimeConfig().public.cluster ?? 'devnet')
  return {
    appUrl: origin,
    redirectUrl: `${origin}/wallet/return`,
    // The wallets name mainnet `mainnet-beta`, as the cluster config does.
    cluster: cluster === 'mainnet' ? 'mainnet-beta' : cluster
  }
}

export function useWalletLink() {
  const base = useRuntimeConfig().public.apiBase ?? ''
  const waiting = ref(false)
  const failure = ref('')
  const pending = computed(() => pendingLink())
  /** The poll timer, running only while a request is open. */
  let timer: ReturnType<typeof setInterval> | undefined
  let answered: ((answer: LinkAnswer) => void) | undefined
  /** Told when a request ends without an answer: refused, expired, unreadable. */
  let failed: ((message: string) => void) | undefined

  function fail(message: string): void {
    failure.value = message
    failed?.(message)
  }

  function stopWaiting(): void {
    waiting.value = false
  }

  /** Starts the timer, and does nothing while one already runs. */
  function arm(): void {
    if (timer || !pendingLink()) return
    timer = setInterval(() => {
      void look()
    }, POLL_INTERVAL_MS)
  }

  function disarm(): void {
    if (!timer) return
    clearInterval(timer)
    timer = undefined
  }

  /** One turn of the timer: ask, and stop on an answer or an ended request. */
  async function look(): Promise<void> {
    if (!pendingLink()) return disarm()
    if (typeof document !== 'undefined' && document.visibilityState !== 'visible') return
    const answer = await resume()
    if (answer) {
      disarm()
      answered?.(answer)
    } else if (!pendingLink()) {
      disarm()
    }
  }

  function forget(): void {
    clearPendingLink()
    disarm()
    stopWaiting()
  }

  /**
   * Starts a request and returns the URL to open. The caller opens it, so a
   * test can look at it without a browser.
   */
  async function start(
    wallet: LinkWallet,
    method: LinkMethod,
    transaction?: string,
    options?: { appUrl: string, redirectUrl: string, cluster: string },
    message?: string
  ): Promise<string | null> {
    failure.value = ''
    const where = options ?? linkOptions()
    try {
      // A connect starts a fresh key pair; every later request reuses the
      // connect's, because the wallet's session is bound to it.
      const connected = method === 'connect' ? null : walletSession(wallet.id)
      const pair = connected ? sessionKeyPair(connected) : newLinkKeyPair()
      if (!pair) throw new Error('Connect this wallet again before signing.')
      const created = await $fetch<SessionCreated>(`${base}/api/wallet/sessions`, {
        method: 'POST',
        headers: authHeaders()
      })
      savePendingLink({
        sessionId: created.id,
        pollToken: created.poll_token,
        walletId: wallet.id,
        method,
        secretKey: pair.secretKey
      })
      const url = buildLinkUrl({
        wallet,
        method,
        sessionId: created.id,
        answerKey: created.answer_key,
        dappPublicKey: pair.publicKey,
        dappSecretKey: pair.secretKey,
        appUrl: where.appUrl,
        redirectUrl: where.redirectUrl,
        cluster: where.cluster,
        transaction,
        message
      })
      waiting.value = true
      arm()
      open(url)
      return url
    } catch (error) {
      forget()
      fail(errorMessage(error))
      return null
    }
  }

  /**
   * One look at the API. It answers null while the wallet has not answered,
   * and an error when the request is finished or gone.
   */
  async function resume(): Promise<LinkAnswer | null> {
    const request = pendingLink()
    if (!request) {
      stopWaiting()
      return null
    }

    let response: { state: string, answer?: string }
    try {
      response = await $fetch<{ state: string, answer?: string }>(
        `${base}/api/wallet/sessions/${request.sessionId}`,
        { headers: { 'x-poll-token': request.pollToken } }
      )
    } catch (error) {
      // 409: this app already read the answer, so the request is over either
      // way. 404: it expired. Anything else: try again on the next look.
      const status = (error as { statusCode?: number }).statusCode
      if (status === 409 || status === 404) {
        forget()
        fail(status === 409
          ? 'That answer was already read. Start again.'
          : 'That request expired. Start again.')
      }
      return null
    }

    if (response.state !== 'answered' || !response.answer) {
      waiting.value = true
      return null
    }

    try {
      const answer = readLinkAnswer(response.answer, request)
      if (answer.kind === 'connect') {
        saveWalletSession({
          walletId: request.walletId,
          address: answer.address,
          walletSession: answer.session,
          walletEncryptionKey: answer.walletEncryptionKey,
          dappSecretKey: request.secretKey
        })
      }
      clearPendingLink()
      stopWaiting()
      return answer
    } catch (error) {
      forget()
      fail(errorMessage(error))
      return null
    }
  }

  /**
   * Asks for the answer while the app is in front, and stops at the first one.
   * Returns the stop call, for `onUnmounted`.
   */
  function follow(onAnswer: (answer: LinkAnswer) => void): () => void {
    answered = onAnswer

    // The app is suspended while the wallet is open, so the first look after
    // coming back matters more than the timer.
    function onVisible(): void {
      if (document.visibilityState === 'visible') void look()
    }

    document.addEventListener('visibilitychange', onVisible)
    arm()
    void look()

    return () => {
      answered = undefined
      disarm()
      document.removeEventListener('visibilitychange', onVisible)
    }
  }

  function cancel(): void {
    forget()
    failure.value = ''
    failed?.('cancelled')
  }

  /**
   * One wallet request, start to answer, as a promise. The app is suspended
   * while the wallet is open and resumes when the person comes back; the answer
   * is collected then, from wherever the wallet sent it. It rejects when the
   * wallet refuses, the request expires, or `cancel` is called.
   */
  function request(
    wallet: LinkWallet,
    method: LinkMethod,
    input: { transaction?: string, message?: string } = {}
  ): Promise<LinkAnswer> {
    return new Promise((resolve, reject) => {
      let stop: (() => void) | undefined
      const finish = () => {
        stop?.()
        failed = undefined
      }
      failed = (message) => {
        finish()
        reject(new Error(message))
      }
      void start(wallet, method, input.transaction, undefined, input.message).then((url) => {
        if (!url) return
        stop = follow((answer) => {
          finish()
          resolve(answer)
        })
      })
    })
  }

  return { waiting, failure, pending, start, resume, follow, cancel, request }
}

function open(url: string): void {
  if (typeof window === 'undefined') return
  window.location.assign(url)
}

function errorMessage(error: unknown): string {
  if (error instanceof Error && error.message) return error.message
  return 'The wallet request did not start. Try again.'
}
