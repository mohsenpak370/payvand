import type { LearnLocale } from '#shared/learn'
import { LEARN_COLLECTIONS, LEARN_LOCALES, isLearnLocale } from '#shared/learn'

/**
 * The language a learn page shows. `/learn/...` follows the reader's chosen
 * language; `/<lang>/learn/...` pins the language in its address. The content
 * collection and date locale follow the same effective language.
 */
export async function useLearnLocale(pinned: () => LearnLocale) {
  const { locale, setLocale } = useI18n()

  const effectiveLocale = computed<LearnLocale>(() => {
    const value = pinned()
    if (value !== 'en') return value
    return isLearnLocale(locale.value) ? locale.value : 'en'
  })

  async function pin(value: LearnLocale) {
    if (value !== 'en' && locale.value !== value) await setLocale(value)
  }
  await pin(pinned())
  watch(pinned, value => pin(value))

  return {
    effectiveLocale,
    collection: computed(() => LEARN_COLLECTIONS[effectiveLocale.value]),
    language: computed(() => LEARN_LOCALES.find(entry => entry.code === effectiveLocale.value)?.language ?? 'en-US')
  }
}
