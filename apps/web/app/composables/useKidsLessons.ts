import { KIDS_CHAPTERS, KIDS_COLLECTIONS, isKidsLocale } from '#shared/kids'
import { KIDS_LAB_EMOJI, type KidsLab } from '~/utils/kidsProgress'

/** The lessons' titles and pictures in the reader's language. */
export function useKidsLessons() {
  const { t, locale } = useI18n()
  const collection = computed(() => KIDS_COLLECTIONS[isKidsLocale(locale.value) ? locale.value : 'en'])

  const { data, error, refresh } = useAsyncData(
    () => `kids-lessons-${collection.value}`,
    () => queryCollection(collection.value).select('path', 'title', 'description', 'emoji').all()
  )
  const lessons = computed(() => new Map(
    (data.value ?? []).map(lesson => [lesson.path.split('/').pop()!, lesson])
  ))

  /** A badge's picture and name: `lesson-…`, `chapter-…` or `lab-…`. */
  function badgeLook(badge: string): { emoji: string, title: string } {
    const cut = badge.indexOf('-')
    const key = badge.slice(cut + 1)
    if (badge.startsWith('lesson-')) {
      const lesson = lessons.value.get(key)
      return { emoji: lesson?.emoji ?? '📘', title: lesson?.title ?? '' }
    }
    if (badge.startsWith('chapter-')) {
      const chapter = KIDS_CHAPTERS.find(entry => entry.key === key)
      return { emoji: chapter?.emoji ?? '🏅', title: t(`kids.chapters.${key}`) }
    }
    return { emoji: KIDS_LAB_EMOJI[key as KidsLab], title: t(`kids.labs.${key}`) }
  }

  return { collection, lessons, error, refresh, badgeLook }
}
