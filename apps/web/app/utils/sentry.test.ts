import { describe, expect, it } from 'vitest'
import { scrubQuery } from './sentry'

describe('scrubQuery', () => {
  it('filters the wallet-shaped values it always did', () => {
    expect(scrubQuery('wallet=Abc&lang=en')).toBe('wallet=[Filtered]&lang=en')
    expect(scrubQuery('?email=a@b.c')).toBe('?email=[Filtered]')
  })

  it('filters a link or allowance ticket', () => {
    expect(scrubQuery('ticket=0123abcd')).toBe('ticket=[Filtered]')
  })

  it('filters what a wallet sends back to /wallet/return', () => {
    expect(scrubQuery('s=sid&k=answerkey&phantom_encryption_public_key=PK&nonce=N&data=D'))
      .toBe('s=[Filtered]&k=[Filtered]&phantom_encryption_public_key=[Filtered]&nonce=[Filtered]&data=[Filtered]')
  })

  it('leaves a parameter that only ends in a short name alone', () => {
    expect(scrubQuery('tabs=2&lang=en')).toBe('tabs=2&lang=en')
  })
})
