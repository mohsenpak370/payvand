import { beforeEach, expect, it } from 'vitest'
import {
  clearAccountCache,
  dropAccountCache,
  patchAccountCache,
  peekAccountCache,
  readThroughAccountCache
} from './accountCache'

function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { promise, resolve }
}

beforeEach(() => clearAccountCache())

it('keeps an answer through a lost connection but not a refusal', async () => {
  await readThroughAccountCache('a', async () => 1)
  await expect(readThroughAccountCache('a', () => Promise.reject(new Error('offline')))).rejects.toThrow()
  expect(peekAccountCache('a')).toBe(1)
  await expect(readThroughAccountCache('a', () => Promise.reject({ status: 401 }))).rejects.toBeDefined()
  expect(peekAccountCache('a')).toBeUndefined()
})

it('does not keep a read that a write or another account overtook', async () => {
  for (const overtake of [() => dropAccountCache('codes:'), () => clearAccountCache()]) {
    const slow = deferred<number>()
    const read = readThroughAccountCache('codes:s1', () => slow.promise)
    overtake()
    slow.resolve(1)
    await read
    expect(peekAccountCache('codes:s1')).toBeUndefined()
  }
})

it('patches and drops only the keys under a prefix', async () => {
  await readThroughAccountCache('codes:s1', async () => [1, 2])
  await readThroughAccountCache('other', async () => [1, 2])
  patchAccountCache<number[]>('codes:', list => list.filter(id => id !== 1))
  expect(peekAccountCache('codes:s1')).toEqual([2])
  dropAccountCache('codes:')
  expect(peekAccountCache('codes:s1')).toBeUndefined()
  expect(peekAccountCache('other')).toEqual([1, 2])
})
