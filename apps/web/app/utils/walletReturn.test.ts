import { describe, expect, it } from 'vitest'
import { splitWalletReturn } from './walletReturn'

describe('splitWalletReturn', () => {
  it('takes the session and its key out of the answer it posts', () => {
    expect(splitWalletReturn('?s=session-1&k=key-1&data=abc&nonce=def')).toEqual({
      sessionId: 'session-1',
      answerKey: 'key-1',
      answer: '?data=abc&nonce=def'
    })
  })

  it('keeps a refusal as the answer', () => {
    expect(splitWalletReturn('?errorCode=4001&errorMessage=User+rejected&s=a&k=b')?.answer)
      .toBe('?errorCode=4001&errorMessage=User+rejected')
  })

  it('is nothing without a session to answer', () => {
    expect(splitWalletReturn('?data=abc')).toBeNull()
  })
})
