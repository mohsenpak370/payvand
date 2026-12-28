// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { computed } from 'vue'
import StarRating from './StarRating.vue'

beforeEach(() => {
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
})
afterEach(() => vi.unstubAllGlobals())

it('fills every star up to the chosen one in gold', async () => {
  const wrapper = mount(StarRating, { props: { modelValue: null } })
  const gold = () => wrapper.findAll('svg').map(star =>
    star.classes().includes('fill-current') && star.classes().includes('text-amber-400')
  )
  expect(gold()).toEqual([false, false, false, false, false])

  await wrapper.findAll('button')[2]!.trigger('click')
  expect(wrapper.emitted('update:modelValue')).toEqual([[3]])
  await wrapper.setProps({ modelValue: 3 })
  expect(gold()).toEqual([true, true, true, false, false])
})
