// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { useKidsMode } from '~/composables/useKidsMode'
import KidsMoneyCard from './KidsMoneyCard.vue'

const WALLET = '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin'
const fetchMock = vi.fn()

const UButton = defineComponent({
  props: { to: { type: String, default: '' }, label: { type: String, default: '' } },
  setup: props => () => h(props.to ? 'a' : 'button', props.to ? { href: props.to } : {}, props.label)
})
const UAlert = defineComponent({
  props: { title: { type: String, default: '' } },
  setup: props => () => h('div', { role: 'alert' }, props.title)
})

function mountCard() {
  return mount(KidsMoneyCard, {
    props: { wallet: WALLET, currency: 'eurc' },
    global: {
      stubs: { UButton, UAlert, UCard: { template: '<div><slot /></div>' } },
      mocks: { $t: (key: string, params?: { coin?: string }) => params?.coin ? `${key}:${params.coin}` : key }
    }
  })
}
const press = (card: ReturnType<typeof mountCard>, label: string) =>
  card.findAll('button').find(button => button.text().startsWith(label))!.trigger('click')

beforeEach(() => {
  localStorage.clear()
  useKidsMode().load()
  useKidsMode().start({ nickname: 'Sam', currency: 'eurc' })
  fetchMock.mockReset().mockResolvedValue({ signature: 's' })
  vi.stubGlobal('$fetch', fetchMock)
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('appT', (key: string) => key)
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { apiBase: '' } }))
})
afterEach(() => vi.unstubAllGlobals())

describe('KidsMoneyCard', () => {
  it('says the daily limit is reached and still shows the other way', async () => {
    fetchMock.mockRejectedValueOnce(
      Object.assign(new Error('x'), { statusCode: 429, data: { code: 'kids_daily_limit' } })
    )
    const card = mountCard()
    await press(card, 'kids.airdrop.claim')
    await flushPromises()
    expect(card.text()).toContain('kids.airdrop.dailyLimit')
    expect(card.emitted('received')).toBeUndefined()
    expect(card.get('a').attributes('href')).toBe('https://faucet.circle.com/')
    expect(card.findAll('li')).toHaveLength(5)
  })

  it('replaces the button once the money is sent, also after a reload', async () => {
    const card = mountCard()
    await press(card, 'kids.airdrop.claim')
    await flushPromises()
    expect(card.emitted('received')).toHaveLength(1)
    expect(useKidsMode().progress.value.labs).toEqual(['airdrop-claimed'])
    const again = mountCard()
    await flushPromises()
    for (const shown of [card, again]) {
      expect(shown.text()).toContain('kids.airdrop.received')
      expect(shown.text()).not.toContain('kids.airdrop.claim')
    }
  })

  it('tells the page when the child leaves for Circle\'s faucet', async () => {
    const card = mountCard()
    await card.get('a').trigger('click')
    expect(card.emitted('faucet')).toHaveLength(1)
    expect(useKidsMode().progress.value.labs).toEqual([])
  })

  it('copies the whole address, and shows it when the clipboard is refused', async () => {
    const writeText = vi.fn(async () => {})
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
    const card = mountCard()
    await press(card, 'kids.faucet.copy')
    await flushPromises()
    expect(writeText).toHaveBeenCalledWith(WALLET)
    expect(card.text()).toContain('kids.faucet.copied')

    writeText.mockRejectedValueOnce(new Error('denied'))
    const refused = mountCard()
    await press(refused, 'kids.faucet.copy')
    await flushPromises()
    expect(refused.text()).not.toContain('kids.faucet.copied')
    expect(refused.text()).toContain(WALLET)
  })
})
