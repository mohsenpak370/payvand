// @vitest-environment happy-dom
import { flushPromises } from '@vue/test-utils'
import { computed, ref } from 'vue'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { languagePath, useLanguageSwitch } from './useLanguageSwitch'

function switchOn(path: string, current = 'de') {
  const setLocale = vi.fn()
  const navigateTo = vi.fn()
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('navigateTo', navigateTo)
  vi.stubGlobal('useRoute', () => ({ path }))
  vi.stubGlobal('useI18n', () => ({
    locale: ref(current),
    locales: ref([{ code: 'en', name: 'English' }, { code: 'de', name: 'Deutsch' }, { code: 'fr', name: 'Français' }]),
    setLocale
  }))
  return { ...useLanguageSwitch(), setLocale, navigateTo }
}

afterEach(() => vi.unstubAllGlobals())

describe('languagePath', () => {
  it('maps Learn indexes and guides to the chosen language', () => {
    expect(languagePath('/learn', 'de')).toBe('/de/learn')
    expect(languagePath('/learn/what-is-crypto', 'de')).toBe('/de/learn/what-is-crypto')
    expect(languagePath('/fa/learn', 'en')).toBe('/learn')
    expect(languagePath('/fa/learn/what-is-crypto', 'en')).toBe('/learn/what-is-crypto')
    expect(languagePath('/de/learn/what-is-crypto', 'fr')).toBe('/fr/learn/what-is-crypto')
  })

  it('maps blog indexes and posts to the chosen language', () => {
    expect(languagePath('/blog', 'fr')).toBe('/fr/blog')
    expect(languagePath('/blog/quantum-computing-and-solana', 'ja')).toBe('/ja/blog/quantum-computing-and-solana')
    expect(languagePath('/de/blog', 'en')).toBe('/blog')
    expect(languagePath('/ko/blog/quantum-computing-and-solana', 'en')).toBe('/blog/quantum-computing-and-solana')
    expect(languagePath('/fa/blog/quantum-computing-and-solana/', 'es')).toBe('/es/blog/quantum-computing-and-solana')
  })

  it('leaves pages that carry no language in the URL alone', () => {
    expect(languagePath('/', 'de')).toBeNull()
    expect(languagePath('/payment', 'de')).toBeNull()
    expect(languagePath('/kids/learn', 'de')).toBeNull()
    expect(languagePath('/start', 'de')).toBeNull()
  })
})

describe('switching the language', () => {
  it('lists full names and gives the current language a code', () => {
    const { items, current } = switchOn('/', 'de')
    expect(items.value.map(item => item.label)).toEqual(['English', 'Deutsch', 'Français'])
    expect(current.value).toMatchObject({ label: 'Deutsch', code: 'DE' })
  })

  it('moves a Learn guide to its new-language URL', async () => {
    const { choice, setLocale, navigateTo } = switchOn('/de/learn/what-is-crypto', 'de')
    choice.value = 'en'
    await flushPromises()
    expect(setLocale).toHaveBeenCalledWith('en')
    expect(navigateTo).toHaveBeenCalledWith('/learn/what-is-crypto')
  })

  it('moves a blog post to its new-language URL', async () => {
    const { choice, navigateTo } = switchOn('/fa/blog/quantum-computing-and-solana', 'fa')
    choice.value = 'fr'
    await flushPromises()
    expect(navigateTo).toHaveBeenCalledWith('/fr/blog/quantum-computing-and-solana')
  })

  it('does not navigate on a page that has no language in its URL', async () => {
    const { choice, setLocale, navigateTo } = switchOn('/payment', 'en')
    choice.value = 'de'
    await flushPromises()
    expect(setLocale).toHaveBeenCalledWith('de')
    expect(navigateTo).not.toHaveBeenCalled()
  })

  it('stays on the same localized URL when the language does not change', async () => {
    const { choice, setLocale, navigateTo } = switchOn('/de/blog', 'de')
    choice.value = 'de'
    await flushPromises()
    expect(setLocale).toHaveBeenCalledWith('de')
    expect(navigateTo).not.toHaveBeenCalled()
  })
})
