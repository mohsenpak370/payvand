import { describe, expect, it } from 'vitest'
import { REFRESH_ON_RETURN_GAP_MS, shouldRefreshOnReturn } from './refreshOnReturn'

describe('shouldRefreshOnReturn', () => {
  it('refreshes when the app comes back after a while', () => {
    expect(shouldRefreshOnReturn('visible', 10_000, 10_000 - REFRESH_ON_RETURN_GAP_MS)).toBe(true)
  })

  it('does nothing while hidden', () => {
    expect(shouldRefreshOnReturn('hidden', 100_000, 0)).toBe(false)
  })

  it('shares one refresh between quick returns', () => {
    expect(shouldRefreshOnReturn('visible', 10_000, 9_000)).toBe(false)
  })
})
