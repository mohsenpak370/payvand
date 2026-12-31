import { isLocalizedLearnLocale } from '#shared/learn'

/**
 * `/<lang>/learn/...` pins its language in the address. The page itself renders
 * after the header, so setting the language there left the static page with an
 * English header and footer, and a hydration mismatch. This sets it before
 * anything renders; `useLearnLocale` still handles moving between pages.
 */
export default defineNuxtPlugin(async (nuxtApp) => {
  const [, lang, section] = useRoute().path.split('/')
  if (section === 'learn' && isLocalizedLearnLocale(lang)) await nuxtApp.$i18n.setLocale(lang)
})
