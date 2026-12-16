import { onScopeDispose } from 'vue'

/**
 * Waits for the page to be in front before opening a wallet.
 *
 * A mobile wallet answers a connect while its own app is still in front, so
 * this page is hidden then. A wallet request started there would make the
 * adapter wait for a blur that cannot happen, and it would report that no
 * compatible wallet is installed. Waiting for the page to come back lets the
 * next wallet request open normally.
 *
 * Mobile browsers do not always send `visibilitychange` when the wallet app
 * returns. A short poll covers that case too.
 *
 * Returns false when the caller's scope goes away before the page returns.
 */
export function useWaitForVisible() {
  let cancel: (() => void) | undefined

  onScopeDispose(() => cancel?.())

  return function waitForVisible(): Promise<boolean> {
    if (typeof document === 'undefined' || document.visibilityState === 'visible') {
      return Promise.resolve(true)
    }
    return new Promise((resolve) => {
      let timer: ReturnType<typeof setInterval> | undefined
      const finish = (visible: boolean) => {
        document.removeEventListener('visibilitychange', onVisible)
        if (timer !== undefined) clearInterval(timer)
        timer = undefined
        cancel = undefined
        resolve(visible)
      }
      const onVisible = () => {
        if (document.visibilityState === 'visible') finish(true)
      }
      cancel?.()
      cancel = () => finish(false)
      document.addEventListener('visibilitychange', onVisible)
      timer = setInterval(onVisible, 100)
    })
  }
}
