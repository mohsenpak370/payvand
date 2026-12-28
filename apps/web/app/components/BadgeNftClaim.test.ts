// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, onMounted, ref } from 'vue'
import { clearAccountCache } from '~/utils/accountCache'
import BadgeNftClaim from './BadgeNftClaim.vue'

const MINT = 'Mint1111111111111111111111111111111111111111'
const NFT = 'profile.progress.nft'

const button = defineComponent({
  props: { label: { type: String, default: '' }, to: { type: String, default: '' } },
  setup: (props, { attrs }) => () => h('button', { ...attrs, 'data-to': props.to }, props.label)
})
const label = defineComponent({
  props: { label: { type: String, default: '' } },
  setup: props => () => h('span', props.label)
})

const api = vi.fn()

function status(over: Record<string, unknown> = {}) {
  return { available: true, wallet_linked: true, cluster: 'devnet', claimed: [], ...over }
}

async function show() {
  const wrapper = mount(BadgeNftClaim, {
    props: { badge: 'first_sale' },
    global: { stubs: { UButton: button, UBadge: label }, mocks: { $t: (key: string) => key } }
  })
  await flushPromises()
  return wrapper
}

beforeEach(() => {
  clearAccountCache()
  api.mockReset()
  vi.stubGlobal('ref', ref)
  vi.stubGlobal('onMounted', onMounted)
  vi.stubGlobal('useRuntimeConfig', () => ({ public: { apiBase: '' } }))
  vi.stubGlobal('useI18n', () => ({ t: (key: string) => key }))
  vi.stubGlobal('authHeaders', () => ({ authorization: 'Bearer x' }))
  vi.stubGlobal('$fetch', api)
})
afterEach(() => vi.unstubAllGlobals())

describe('BadgeNftClaim', () => {
  it('says it cannot be sold and is public before the claim, then links to the NFT', async () => {
    api.mockResolvedValueOnce(status()).mockResolvedValueOnce({ badge: 'first_sale', mint: MINT })
    const wrapper = await show()
    expect(wrapper.text()).toContain(`${NFT}.notForSale`)
    expect(wrapper.text()).toContain(`${NFT}.public`)
    expect(wrapper.find('button').text()).toBe(`${NFT}.claim`)

    await wrapper.find('button').trigger('click')
    await flushPromises()
    expect(api).toHaveBeenLastCalledWith('/api/me/badge-nfts/first_sale', expect.objectContaining({ method: 'POST' }))
    expect(wrapper.text()).toContain(`${NFT}.claimed`)
    expect(wrapper.text()).toContain(`${NFT}.notForSale`)
    expect(wrapper.find('button').attributes('data-to'))
      .toBe(`https://explorer.solana.com/address/${MINT}?cluster=devnet`)

    // Opened again, it is claimed at once, before the API answers.
    api.mockReturnValueOnce(new Promise(() => {}))
    expect((await show()).text()).toContain(`${NFT}.claimed`)
  })

  it('keeps a claim made while an older read was still out', async () => {
    api.mockResolvedValueOnce(status())
    await show()
    let answerRead = (_: unknown) => {}
    api
      .mockReturnValueOnce(new Promise((resolve) => {
        answerRead = resolve
      }))
      .mockResolvedValueOnce({ badge: 'first_sale', mint: MINT })
    const wrapper = await show()
    await wrapper.find('button').trigger('click')
    await flushPromises()
    answerRead(status())
    await flushPromises()
    expect(wrapper.text()).toContain(`${NFT}.claimed`)
  })

  it('shows why a claim failed and can be tried again', async () => {
    api.mockResolvedValueOnce(status()).mockRejectedValueOnce({ data: { error: 'Earn this badge first.' } })
    const wrapper = await show()
    await wrapper.find('button').trigger('click')
    await flushPromises()
    expect(wrapper.find('[role="alert"]').text()).toBe('Earn this badge first.')
    expect(wrapper.find('button').text()).toBe(`${NFT}.claim`)
  })

  it('asks for a wallet first when none is linked', async () => {
    api.mockResolvedValueOnce(status({ wallet_linked: false }))
    const wrapper = await show()
    expect(wrapper.find('button').attributes('data-to')).toBe('/profile')
    await wrapper.find('button').trigger('click')
    expect(wrapper.emitted('leave')).toHaveLength(1)
    expect(api).toHaveBeenCalledTimes(1)
  })

  it('shows nothing where none are handed out or the read fails', async () => {
    api.mockResolvedValueOnce(status({ available: false }))
    expect((await show()).find('section').exists()).toBe(false)
    clearAccountCache()
    api.mockRejectedValueOnce(new Error('offline'))
    expect((await show()).find('section').exists()).toBe(false)
  })
})
