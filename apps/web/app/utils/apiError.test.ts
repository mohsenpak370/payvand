import { describe, expect, it } from 'vitest'
import { apiErrorMessage, isRpcTransportError } from './apiError'

/** What ofetch throws for a non-2xx answer: a request line, and the body in `data`. */
function fetchError(status: number, data?: unknown) {
  return Object.assign(new Error(`[POST] "https://api.example/api/sponsor/budget/settle": ${status}`), {
    name: 'FetchError',
    data
  })
}

describe('apiErrorMessage', () => {
  it('reads the API sentence from the body', () => {
    const error = fetchError(400, { error: 'The sponsored allowance was not accepted. Try again in a moment.' })
    expect(apiErrorMessage(error, 'fallback')).toBe(
      'The sponsored allowance was not accepted. Try again in a moment.'
    )
  })

  it('never shows the request line ofetch puts in its message', () => {
    expect(apiErrorMessage(fetchError(400), 'fallback')).toBe('fallback')
  })

  it('keeps a plain error message', () => {
    expect(apiErrorMessage(new Error('The wallet refused.'), 'fallback')).toBe('The wallet refused.')
  })
})

describe('isRpcTransportError', () => {
  it('recognises Kit’s HTTP transport error, a 429 most of the time', () => {
    const busy = Object.assign(new Error('Solana error #8100002; Decode this error by running …'), {
      context: { __code: 8100002, statusCode: 429 }
    })
    expect(isRpcTransportError(busy)).toBe(true)
    expect(isRpcTransportError(new Error('Solana error #8100002; Decode …'))).toBe(true)
  })

  it('leaves every other failure alone', () => {
    expect(isRpcTransportError(new Error('The wallet refused.'))).toBe(false)
    expect(isRpcTransportError({ context: { __code: 7050001 } })).toBe(false)
    expect(isRpcTransportError(null)).toBe(false)
  })
})
