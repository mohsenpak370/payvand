import { describe, expect, it } from 'vitest'
import { formatRoundedAmount } from './amountFormat'

describe('formatRoundedAmount', () => {
  it('rounds fractional amounts to two decimals', () => {
    expect(formatRoundedAmount(539.098481)).toBe('539.10')
    expect(formatRoundedAmount(1.005)).toBe('1.01')
    expect(formatRoundedAmount(0.1 + 0.2)).toBe('0.30')
  })

  it('keeps whole amounts whole', () => {
    expect(formatRoundedAmount(0)).toBe('0')
    expect(formatRoundedAmount(12)).toBe('12')
  })

  it('keeps the sign on negative amounts', () => {
    expect(formatRoundedAmount(-539.098481)).toBe('-539.10')
    expect(formatRoundedAmount(-0.0001)).toBe('0.00')
  })

  it('shows two zeros for tiny fractional amounts that round to zero', () => {
    expect(formatRoundedAmount(0.004)).toBe('0.00')
  })
})
