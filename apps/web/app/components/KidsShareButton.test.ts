// @vitest-environment happy-dom
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import KidsShareButton from './KidsShareButton.vue'

const UButton = defineComponent({
  props: { label: { type: String, default: '' }, block: Boolean },
  setup: props => () => h('button', { type: 'button' }, props.label)
})
const global = {
  stubs: { UButton },
  mocks: { $t: (key: string) => key }
}
const props = { title: 'Payvand Kids', text: 'Learn with me!', label: 'kids.share.cta' }
const kidsUrl = `${window.location.origin}/kids`

function stubShare(value: unknown) {
  Object.defineProperty(navigator, 'share', { value, configurable: true })
}

function stubClipboard(writeText: unknown) {
  Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true })
}

beforeEach(() => {
  stubShare(undefined)
  stubClipboard(vi.fn().mockResolvedValue(undefined))
})

describe('KidsShareButton', () => {
  it('uses the share sheet with the Payvand Kids link', async () => {
    const share = vi.fn().mockResolvedValue(undefined)
    stubShare(share)
    const wrapper = mount(KidsShareButton, { props, global })

    await wrapper.get('button').trigger('click')
    await flushPromises()

    expect(share).toHaveBeenCalledWith({ title: props.title, text: props.text, url: kidsUrl })
    expect(navigator.clipboard.writeText).not.toHaveBeenCalled()
  })

  it('copies the text and link when there is no share sheet', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined)
    stubClipboard(writeText)
    const wrapper = mount(KidsShareButton, { props, global })

    await wrapper.get('button').trigger('click')
    await flushPromises()

    expect(writeText).toHaveBeenCalledWith(`${props.text} ${kidsUrl}`)
    expect(wrapper.text()).toContain('kids.share.copied')
  })

  it('stays quiet when the child closes the share sheet', async () => {
    const share = vi.fn().mockRejectedValue(new DOMException('Aborted', 'AbortError'))
    stubShare(share)
    const wrapper = mount(KidsShareButton, { props, global })

    await wrapper.get('button').trigger('click')
    await flushPromises()

    expect(share).toHaveBeenCalled()
    expect(navigator.clipboard.writeText).not.toHaveBeenCalled()
    expect(wrapper.text()).not.toContain('kids.share.copied')
    expect(wrapper.text()).not.toContain('kids.share.failed')
  })

  it('says when copying the link fails', async () => {
    stubClipboard(vi.fn().mockRejectedValue(new Error('denied')))
    const wrapper = mount(KidsShareButton, { props, global })

    await wrapper.get('button').trigger('click')
    await flushPromises()

    expect(wrapper.text()).toContain('kids.share.failed')
  })
})
