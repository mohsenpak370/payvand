import { describe, expect, it } from 'vitest'
import { rememberedFirst } from './lastWallet'

const list = ['Phantom', 'Solflare', 'Backpack'].map(name => ({ name }))

describe('rememberedFirst', () => {
  it('moves the remembered wallet to the front and keeps the rest in order', () => {
    expect(rememberedFirst(list, 'Backpack').map(w => w.name)).toEqual(['Backpack', 'Phantom', 'Solflare'])
  })

  it('leaves the list alone when nothing, or an unknown wallet, is remembered', () => {
    expect(rememberedFirst(list, null)).toBe(list)
    expect(rememberedFirst(list, 'Glow')).toBe(list)
  })
})
