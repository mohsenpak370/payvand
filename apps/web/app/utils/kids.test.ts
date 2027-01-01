import { existsSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import {
  KIDS_ANSWERS,
  KIDS_CHAPTERS,
  KIDS_COLLECTIONS,
  KIDS_LESSON_SLUGS,
  KIDS_LOCALES,
  KIDS_META_DESCRIPTION,
  KIDS_META_TITLE,
  KIDS_OG_IMAGE_PATH,
  isKidsLocale,
  isKidsPath,
  kidsBadgesPath,
  kidsChapterFor,
  kidsHomePath,
  kidsLearnPath,
  kidsLessonPath,
  kidsParentsPath,
  kidsPracticePath,
  kidsStakePath
} from '#shared/kids'

const webRoot = fileURLToPath(new URL('../../', import.meta.url))

describe('kids routes and helper', () => {
  it('builds every kids route under /kids', () => {
    const paths = [
      kidsHomePath(),
      kidsLearnPath(),
      kidsLessonPath('what-is-money'),
      kidsPracticePath(),
      kidsStakePath(),
      kidsBadgesPath(),
      kidsParentsPath()
    ]
    expect(paths).toEqual([
      '/kids',
      '/kids/learn',
      '/kids/learn/what-is-money',
      '/kids/practice',
      '/kids/practice/stake',
      '/kids/badges',
      '/kids/parents'
    ])
    for (const path of paths) expect(isKidsPath(path)).toBe(true)
    expect(isKidsPath('/learn')).toBe(false)
    expect(isKidsPath('/kids-other')).toBe(false)
    expect(isKidsPath('/kids/learn?x=1')).toBe(true)
  })

  it('lists the seven locales, collections and twenty lessons', () => {
    expect([...KIDS_LOCALES]).toEqual(['en', 'fa', 'fr', 'de', 'es', 'ja', 'ko'])
    expect(Object.keys(KIDS_COLLECTIONS)).toHaveLength(7)
    expect(isKidsLocale('fa')).toBe(true)
    expect(isKidsLocale('xx')).toBe(false)
    expect(KIDS_LESSON_SLUGS).toHaveLength(20)
    expect(new Set(KIDS_LESSON_SLUGS).size).toBe(20)
    expect(KIDS_CHAPTERS.map(chapter => chapter.number)).toEqual([1, 2, 3, 4, 5])
    expect(kidsChapterFor('what-is-a-fee')?.number).toBe(3)
    expect(kidsChapterFor('unknown')).toBeUndefined()
  })

  it('keeps the server meta copy in step with the English locale and the social card', () => {
    const english = JSON.parse(
      readFileSync(`${webRoot}i18n/locales/en.json`, 'utf8')
    ) as { kids: { meta: { title: string, description: string } } }
    expect(KIDS_META_TITLE).toBe(english.kids.meta.title)
    expect(KIDS_META_DESCRIPTION).toBe(english.kids.meta.description)
    expect(KIDS_OG_IMAGE_PATH).toBe('/og/kids.png')
    expect(existsSync(`${webRoot}public${KIDS_OG_IMAGE_PATH}`)).toBe(true)
  })
})

describe('kids lesson content', () => {
  it('has an answer for every question and stores lessons at their route', () => {
    expect(Object.keys(KIDS_ANSWERS)).toEqual(KIDS_LESSON_SLUGS)
    for (const answers of Object.values(KIDS_ANSWERS)) {
      expect(answers).toHaveLength(3)
      expect(answers.every(answer => [0, 1, 2].includes(answer))).toBe(true)
    }
    const config = readFileSync(`${webRoot}content.config.ts`, 'utf8')
    expect(config).toContain(`prefix: '${kidsLearnPath()}'`)
  })

  it('has all seven locale files for every lesson with matching question ids and no main-app links', () => {
    for (const locale of KIDS_LOCALES) {
      for (const slug of KIDS_LESSON_SLUGS) {
        const path = `${webRoot}content/${locale}/kids/${slug}.md`
        expect(existsSync(path), path).toBe(true)
        const text = readFileSync(path, 'utf8')
        // The adult guides live at /learn; kids lessons live at /kids/learn.
        expect(text, path).not.toMatch(/(?<!\/kids)\/learn/)
        const chapter = kidsChapterFor(slug)!
        expect(text, path).toContain(`\nchapter: ${chapter.number}\norder: ${chapter.lessons.indexOf(slug) + 1}\n`)
        const questions = text.split('\n---\n', 1)[0]!.split(/^ {2}- id: /m).slice(1)
        expect(questions.map(question => question.split('\n', 1)[0]), path)
          .toEqual([1, 2, 3].map(index => `${slug}-q${index}`))
        for (const question of questions) {
          const choices = [...question.matchAll(/^ {6}- (.+)$/gm)].map(match => match[1]!)
          expect(new Set(choices).size, `${path} ${question}`).toBe(3)
        }
        const targets = [...text.matchAll(/\]\(([^)]+)\)/g)].map(match => match[1]!)
        for (const target of targets) {
          if (target.startsWith('/')) expect(isKidsPath(target), target).toBe(true)
        }
      }
    }
  })

  it('keeps the same parent note keys in every locale', () => {
    const shape = (value: unknown): string[] =>
      value && typeof value === 'object'
        ? Object.keys(value).sort().flatMap(key => [
            key,
            ...shape((value as Record<string, unknown>)[key]).map(child => `${key}.${child}`)
          ])
        : []
    const english = JSON.parse(
      readFileSync(`${webRoot}i18n/locales/en.json`, 'utf8')
    ) as { kids: Record<string, unknown> }
    const expected = shape(english.kids)
    expect(expected).toContain('parents.title')
    expect(expected).toContain('testMoneyNote')
    for (const locale of KIDS_LOCALES) {
      const localeData = JSON.parse(
        readFileSync(`${webRoot}i18n/locales/${locale}.json`, 'utf8')
      ) as { kids?: Record<string, unknown> }
      expect(localeData.kids, locale).toBeDefined()
      expect(shape(localeData.kids), locale).toEqual(expected)
    }
  })
})
