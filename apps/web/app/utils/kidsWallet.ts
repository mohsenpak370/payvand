import {
  getAddressFromPublicKey,
  getTransactionDecoder,
  getTransactionEncoder,
  partiallySignTransaction,
  type Address,
  type Instruction
} from '@vue-solana/nuxt/kit'
import { preparedSettleMatches } from '~/composables/usePaymentProgram'

/**
 * The child's wallet: one key made in this browser and kept here, on devnet only
 * (plan 0035). It is a non-extractable WebCrypto key in IndexedDB, so nothing can
 * read it out. Unlike the allowance's session key there is no memory-only
 * fallback: test money comes once per device, and a key lost on reload would
 * take it along.
 */
const DATABASE_NAME = 'payvand.kids'
const STORE_NAME = 'wallet'
const KEY_NAME = 'main'

export interface KidsWallet {
  address: Address
  /**
   * Adds this wallet's signature to a settle the relayer prepared. It refuses
   * anything but `settle` paid by `relayer`, so the key can sign nothing else.
   */
  signSettle: (wire: ArrayLike<number>, relayer: Address, settle: Instruction) => Promise<ArrayLike<number>>
}

function openDatabase(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE_NAME, 1)
    request.onupgradeneeded = () => request.result.createObjectStore(STORE_NAME)
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
}

/** Runs one request and answers once its transaction is safely on disk. */
async function withStore<T>(
  mode: IDBTransactionMode,
  run: (store: IDBObjectStore) => IDBRequest<T>
): Promise<T> {
  const database = await openDatabase()
  try {
    return await new Promise<T>((resolve, reject) => {
      const transaction = database.transaction(STORE_NAME, mode)
      const request = run(transaction.objectStore(STORE_NAME))
      transaction.oncomplete = () => resolve(request.result)
      transaction.onabort = () => reject(transaction.error ?? request.error)
      transaction.onerror = () => reject(transaction.error ?? request.error)
    })
  } finally {
    database.close()
  }
}

const readKey = () =>
  withStore<CryptoKeyPair | undefined>('readonly', store => store.get(KEY_NAME))

/**
 * This browser's kids wallet, made on the first call. A read that fails throws
 * instead of making a new key over the old one, and `add` never replaces: when two
 * tabs start together, both end up with the key that was stored first.
 */
export async function openKidsWallet(): Promise<KidsWallet> {
  let keyPair = await readKey()
  if (!keyPair) {
    const made = await crypto.subtle.generateKey({ name: 'Ed25519' }, false, ['sign', 'verify']) as CryptoKeyPair
    try {
      await withStore('readwrite', store => store.add(made, KEY_NAME))
      keyPair = made
    } catch (cause) {
      keyPair = await readKey()
      if (!keyPair) throw cause
    }
  }
  const signer = keyPair
  return {
    address: await getAddressFromPublicKey(signer.publicKey),
    async signSettle(wire, relayer, settle) {
      if (!preparedSettleMatches(wire, relayer, settle)) {
        throw new Error('The prepared transaction is not this payment.')
      }
      const transaction = getTransactionDecoder().decode(new Uint8Array(wire))
      return getTransactionEncoder().encode(await partiallySignTransaction([signer], transaction))
    }
  }
}

/** Part of "Exit kids mode": resolves once the key is gone. */
export async function clearKidsWallet(): Promise<void> {
  await withStore('readwrite', store => store.delete(KEY_NAME))
}
