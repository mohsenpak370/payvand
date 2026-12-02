import { createFallbackFetch, fallbackEndpoint, redactEndpoint } from '~/utils/rpcFallback'

/**
 * Repeats a browser RPC request on the cluster's public endpoint when the
 * configured provider does not answer or refuses it (`~/utils/rpcFallback.ts`,
 * plan 0013). Installed before the Solana plugin, and inert unless
 * `NUXT_PUBLIC_SOLANA_ENDPOINT` names a provider: the public endpoint has
 * nothing to fall back to.
 */
export default defineNuxtPlugin({
  name: 'rpc-fallback',
  enforce: 'pre',
  setup() {
    const config = useRuntimeConfig()
    const solana = config.public.solana as { cluster?: string, endpoint?: string } | undefined
    const primary = solana?.endpoint
    const fallback = fallbackEndpoint(
      solana?.cluster ?? 'devnet',
      primary,
      (config.public.solanaFallbackEndpoint as string | undefined) || undefined
    )
    if (!primary || !fallback) return

    globalThis.fetch = createFallbackFetch({
      primary,
      fallback,
      baseFetch: globalThis.fetch.bind(globalThis),
      onFallback: (reason, cooldownMs) => {
        console.warn(
          `rpc provider ${redactEndpoint(primary)} unavailable (${reason}); `
          + `using ${redactEndpoint(fallback)} for ${Math.round(cooldownMs / 1000)}s`
        )
      }
    })
  }
})
