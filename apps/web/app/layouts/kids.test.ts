// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { computed, defineComponent, h, nextTick, ref, watch, type Ref } from 'vue'
import KidsConfetti from '../components/KidsConfetti.vue'
import KidsLayout from './kids.vue'

const sounds = vi.hoisted(() => ({
  enabled: null as unknown as { value: boolean },
  setEnabled: vi.fn(),
  playNotice: vi.fn()
}))
vi.mock('~/composables/useTransactionSounds', () => ({
  useTransactionSounds: () => ({
    enabled: sounds.enabled,
    setEnabled: sounds.setEnabled,
    playNotice: sounds.playNotice
  })
}))

const UButton = defineComponent({
  props: { label: { type: String, default: '' } },
  setup: props => () => h('button', { type: 'button' }, props.label)
})
const UContainer = { template: '<div><slot /></div>' }
const UModal = defineComponent({
  props: { open: Boolean, title: { type: String, default: '' }, description: { type: String, default: '' } },
  emits: ['update:open'],
  setup: (props, { slots }) => () => h('div', { 'data-modal': props.title }, [slots.body?.(), slots.footer?.()])
})
const USelect = defineComponent({
  props: { modelValue: { type: String, default: '' }, items: { type: Array, default: () => [] } },
  emits: ['update:modelValue'],
  setup: () => () => h('div')
})
const NuxtLink = defineComponent({
  props: { to: { type: [String, Object], default: '' } },
  setup: (props, { slots }) => () => h('a', { href: String(props.to) }, slots.default?.())
})

const global = {
  components: { KidsConfetti },
  stubs: { NuxtLink, UButton, UContainer, UModal, USelect, UAlert: true, UIcon: true, KidsBadge: true, KidsShareButton: true, KidsThemeToggle: true },
  mocks: { $t: (key: string, params?: { badge?: string }) => params?.badge ? `${key}:${params.badge}` : key }
}

const originalMatchMedia = window.matchMedia

function setReducedMotion(reduce: boolean) {
  Object.defineProperty(window, 'matchMedia', {
    configurable: true,
    value: vi.fn(() => ({ matches: reduce }))
  })
}

let reward: Ref<{ points: number, badges: string[], level: null } | null>

beforeEach(() => {
  reward = ref(null)
  sounds.enabled = ref(true)
  sounds.setEnabled.mockReset().mockImplementation((next: boolean) => {
    sounds.enabled.value = next
  })
  sounds.playNotice.mockReset()
  setReducedMotion(false)
  vi.stubGlobal('computed', computed)
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('watch', watch)
  vi.stubGlobal('useI18n', () => ({
    t: (key: string) => key,
    locale: ref('en'),
    locales: ref([{ code: 'en', name: 'English' }]),
    setLocale: vi.fn()
  }))
  vi.stubGlobal('useRoute', () => ({ path: '/kids' }))
  vi.stubGlobal('useKidsMode', () => ({
    profile: ref({ nickname: 'Sam', currency: 'usdc' }),
    points: ref(0),
    level: computed(() => ({ level: { key: 'newcomer' }, next: null })),
    reward,
    exitAsked: ref(false),
    exit: vi.fn()
  }))
  vi.stubGlobal('useKidsLessons', () => ({
    badgeLook: (badge: string) => ({ emoji: '🏅', title: badge })
  }))
  vi.stubGlobal('navigateTo', vi.fn())
})

afterEach(() => {
  Object.defineProperty(window, 'matchMedia', { configurable: true, value: originalMatchMedia })
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

function soundButton(wrapper: ReturnType<typeof mount>) {
  return wrapper.findAll('button').find(entry => entry.text().startsWith('kids.sound.'))!
}

describe('the kids sound switch', () => {
  it('shows the sound state and toggles it both ways', async () => {
    const wrapper = mount(KidsLayout, { global })

    expect(soundButton(wrapper).text()).toBe('kids.sound.on')
    expect(soundButton(wrapper).attributes('aria-pressed')).toBe('true')

    await soundButton(wrapper).trigger('click')
    expect(sounds.setEnabled).toHaveBeenLastCalledWith(false)
    expect(soundButton(wrapper).text()).toBe('kids.sound.off')
    expect(soundButton(wrapper).attributes('aria-pressed')).toBe('false')

    await soundButton(wrapper).trigger('click')
    expect(sounds.setEnabled).toHaveBeenLastCalledWith(true)
    expect(soundButton(wrapper).text()).toBe('kids.sound.on')
  })
})

describe('the kids reward celebration', () => {
  it('shows confetti for a passed lesson, then clears it', async () => {
    vi.useFakeTimers()
    const wrapper = mount(KidsLayout, { global })

    reward.value = { points: 15, badges: ['lesson-what-is-money'], level: null }
    await nextTick()
    expect(wrapper.find('.kids-confetti').exists()).toBe(true)
    expect(sounds.playNotice).not.toHaveBeenCalled()

    vi.advanceTimersByTime(2_700)
    await flushPromises()
    expect(wrapper.find('.kids-confetti').exists()).toBe(false)
  })

  it('shows confetti and rings the marimba for a lab badge', async () => {
    vi.useFakeTimers()
    const wrapper = mount(KidsLayout, { global })

    reward.value = { points: 15, badges: ['lab-wallet-ready'], level: null }
    await nextTick()

    expect(wrapper.find('.kids-confetti').exists()).toBe(true)
    expect(sounds.playNotice).toHaveBeenCalledWith('badge')
  })

  it('keeps confetti off with reduced motion', async () => {
    setReducedMotion(true)
    const wrapper = mount(KidsLayout, { global })

    reward.value = { points: 15, badges: ['lesson-what-is-money'], level: null }
    await nextTick()
    await flushPromises()

    expect(wrapper.find('.kids-confetti').exists()).toBe(false)
  })
})
