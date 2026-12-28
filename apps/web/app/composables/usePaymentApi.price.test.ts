import { describe, expect, it } from 'vitest'
import { formatPriceAmount } from './usePaymentApi'

describe('the price a buyer sees', () => {
  it('is every digit that is charged', () => {
    expect(formatPriceAmount(48_000_000, 9)).toBe('0.048')
    expect(formatPriceAmount(47_619_048, 9)).toBe('0.047619048')
    expect(formatPriceAmount(1, 9)).toBe('0.000000001')
    expect(formatPriceAmount(4_567_891, 6)).toBe('4.567891')
  })

  it('reads like money when it is short', () => {
    expect(formatPriceAmount(4_500_000, 6)).toBe('4.50')
    expect(formatPriceAmount(12_000_000, 6)).toBe('12')
    expect(formatPriceAmount(0, 6)).toBe('0')
  })
})
