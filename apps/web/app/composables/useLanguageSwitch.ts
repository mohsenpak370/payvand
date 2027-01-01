import type { LearnLocale } from '#shared/learn'
import { isLearnLocale, learnGuidePath, learnIndexPath } from '#shared/learn'
import { blogIndexPath, blogPostPath } from '#shared/blog'

/**
 * The same Learn or blog page under `locale`, or null when `path` is not one.
 * English has no language folder; the other six do.
 */
export function languagePath(path: string, locale: LearnLocale): string | null {
  const match = /^\/(?:[a-z]{2}\/)?(learn|blog)(?:\/(.+?))?\/?$/.exec(path)
  if (!match) return null
  const [, section, slug] = match
  if (section === 'learn') return slug ? learnGuidePath(locale, slug) : learnIndexPath(locale)
  return slug ? blogPostPath(locale, slug) : blogIndexPath(locale)
}

/**
 * The language list and the change action shared by the header, the mobile
 * menu, Kids mode and the settings tab. On Learn and blog pages the language is
 * also in the URL, so the switch goes to the same page in the new language.
 */
export function useLanguageSwitch() {
  const { locale, locales, setLocale } = useI18n()
  const route = useRoute()

  type LocaleCode = Parameters<typeof setLocale>[0]

  const items = computed(() => locales.value.map(entry => ({
    label: entry.name ?? entry.code,
    value: entry.code,
    code: entry.code.toUpperCase()
  })))

  const choice = computed<LocaleCode>({
    get: () => locale.value as LocaleCode,
    set: next => void switchTo(next)
  })

  const current = computed(() => items.value.find(item => item.value === locale.value))

  async function switchTo(code: LocaleCode) {
    if (!isLearnLocale(code)) return
    const target = languagePath(route.path, code)
    await setLocale(code)
    if (target && target !== route.path) await navigateTo(target)
  }

  return { items, choice, current }
}
