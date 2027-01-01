// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import KidsBadge from './KidsBadge.vue'

describe('KidsBadge', () => {
  it('shines on an unlocked badge, and turns off with reduced motion', () => {
    const wrapper = mount(KidsBadge, { props: { emoji: '👛', earned: true } })
    const shine = wrapper.get('[data-shine]')

    expect(shine.classes()).toContain('motion-reduce:hidden')
    expect(shine.classes()).toContain('before:animate-badge-shine')
    expect(wrapper.text()).toContain('👛')
  })

  it('keeps a locked badge gray and still', () => {
    const wrapper = mount(KidsBadge, { props: { emoji: '👛', earned: false } })

    expect(wrapper.find('[data-shine]').exists()).toBe(false)
    expect(wrapper.classes()).toContain('grayscale')
    expect(wrapper.classes()).toContain('opacity-50')
  })
})
