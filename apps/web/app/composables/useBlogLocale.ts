import type { LearnLocale } from '#shared/learn'
import { LEARN_LOCALES, isLearnLocale } from '#shared/learn'
import { BLOG_COLLECTIONS } from '#shared/blog'

/**
 * The language a blog page shows. `/blog/...` follows the reader's chosen
 * language; `/<lang>/blog/...` pins the language in its address. The content
 * collection and date locale follow the same effective language.
 */
export async function useBlogLocale(pinned: () => LearnLocale) {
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
    collection: computed(() => BLOG_COLLECTIONS[effectiveLocale.value]),
    language: computed(() => LEARN_LOCALES.find(entry => entry.code === effectiveLocale.value)?.language ?? 'en-US')
  }
}
