/**
 * Base58, the alphabet Solana uses for keys, signatures and the wallet deep
 * links. Kept here so the wallet code and its tests share one copy.
 */

const ALPHABET = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'

export function encodeBase58(bytes: Uint8Array): string {
  let zeros = 0
  while (zeros < bytes.length && bytes[zeros] === 0) zeros++
  let value = 0n
  for (const byte of bytes) value = value * 256n + BigInt(byte)
  let text = ''
  while (value > 0n) {
    text = ALPHABET[Number(value % 58n)] + text
    value /= 58n
  }
  return '1'.repeat(zeros) + text
}

export function decodeBase58(text: string): Uint8Array {
  let value = 0n
  for (const char of text) {
    const index = ALPHABET.indexOf(char)
    if (index < 0) throw new Error(`${char} is not a base58 character`)
    value = value * 58n + BigInt(index)
  }
  const bytes: number[] = []
  while (value > 0n) {
    bytes.unshift(Number(value % 256n))
    value /= 256n
  }
  let zeros = 0
  while (zeros < text.length && text[zeros] === '1') zeros++
  return new Uint8Array([...new Array<number>(zeros).fill(0), ...bytes])
}
