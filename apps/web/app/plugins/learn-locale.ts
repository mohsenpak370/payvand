import { isLocalizedLearnLocale } from '#shared/learn'

/**
 * `/<lang>/learn/...` and `/<lang>/blog/...` pin their language in the address.
 * The page itself renders after the header, so setting the language there left
 * the static page with an English header and footer, and a hydration mismatch.
 * This sets it before anything renders; `useLearnLocale` and `useBlogLocale`
 * still handle moving between pages.
 */
export default defineNuxtPlugin(async (nuxtApp) => {
  const [, lang, section] = useRoute().path.split('/')
  if ((section === 'learn' || section === 'blog') && isLocalizedLearnLocale(lang)) {
    await nuxtApp.$i18n.setLocale(lang)
  }
})
