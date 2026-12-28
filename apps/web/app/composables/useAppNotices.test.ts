import { ref } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

let module: typeof import('./useAppNotices')

beforeEach(async () => {
  vi.resetModules()
  vi.useFakeTimers()
  vi.stubGlobal('ref', ref)
  module = await import('./useAppNotices')
})

afterEach(() => {
  vi.clearAllTimers()
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

function notice(title: string) {
  return {
    kicker: 'Kicker',
    title,
    body: 'Body',
    to: '/notifications'
  }
}

describe('top-right message cards', () => {
  it('closes a card after six seconds', async () => {
    const { notices, push } = module.useAppNotices()
    push(notice('First'))

    await vi.advanceTimersByTimeAsync(5_999)
    expect(notices.value).toHaveLength(1)
    await vi.advanceTimersByTimeAsync(1)
    expect(notices.value).toHaveLength(0)
  })

  it('closes a card at once and cancels its timer when dismissed', async () => {
    const { notices, push, dismiss } = module.useAppNotices()
    push(notice('First'))
    const id = notices.value[0]!.id

    dismiss(id)
    expect(notices.value).toHaveLength(0)
    await vi.advanceTimersByTimeAsync(6_000)
    expect(notices.value).toHaveLength(0)
  })

  it('keeps at most four cards and drops the oldest one', async () => {
    const { notices, push } = module.useAppNotices()
    for (const title of ['1', '2', '3', '4', '5']) push(notice(title))

    expect(notices.value.map(item => item.title)).toEqual(['2', '3', '4', '5'])
    await vi.advanceTimersByTimeAsync(6_000)
    expect(notices.value).toHaveLength(0)
  })

  it('clears every card and timer for a new account', async () => {
    const { notices, push, clear } = module.useAppNotices()
    push(notice('First'))
    push(notice('Second'))

    clear()
    expect(notices.value).toHaveLength(0)
    await vi.advanceTimersByTimeAsync(6_000)
    expect(notices.value).toHaveLength(0)
  })
})
