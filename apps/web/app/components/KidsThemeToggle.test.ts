// @vitest-environment happy-dom
import { mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'
import KidsThemeToggle from './KidsThemeToggle.vue'

const global = {
  mocks: { $t: (key: string) => key }
}

const preference = ref<'system' | 'light' | 'dark'>('system')
const systemDark = ref(false)
const colorMode = {
  get value() {
    return preference.value === 'system' ? (systemDark.value ? 'dark' : 'light') : preference.value
  },
  get preference() {
    return preference.value
  },
  set preference(next: 'system' | 'light' | 'dark') {
    preference.value = next
  }
}

beforeEach(() => {
  preference.value = 'system'
  systemDark.value = false
  vi.stubGlobal('useColorMode', () => colorMode)
})

describe('KidsThemeToggle', () => {
  it('switches from day to night and back', async () => {
    const wrapper = mount(KidsThemeToggle, { global })
    const toggle = wrapper.get('button')

    expect(toggle.attributes('role')).toBe('switch')
    expect(toggle.attributes('aria-label')).toBe('kids.theme.label')
    expect(toggle.attributes('aria-checked')).toBe('false')
    expect(toggle.text()).toContain('kids.theme.day')

    await toggle.trigger('click')
    expect(preference.value).toBe('dark')
    expect(toggle.attributes('aria-checked')).toBe('true')
    expect(toggle.text()).toContain('kids.theme.night')

    await toggle.trigger('click')
    expect(preference.value).toBe('light')
    expect(toggle.attributes('aria-checked')).toBe('false')
    expect(toggle.text()).toContain('kids.theme.day')
  })

  it('starts from the device theme when the preference is system', async () => {
    systemDark.value = true
    const wrapper = mount(KidsThemeToggle, { global })
    const toggle = wrapper.get('button')

    expect(toggle.attributes('aria-checked')).toBe('true')
    expect(toggle.text()).toContain('kids.theme.night')

    await toggle.trigger('click')
    expect(preference.value).toBe('light')
    expect(toggle.attributes('aria-checked')).toBe('false')
  })
})
