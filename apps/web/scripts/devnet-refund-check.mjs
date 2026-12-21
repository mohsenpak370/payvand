#!/usr/bin/env node
// Plan 0023 devnet smoke run: a seller refunds one settled shop payment in
// full and a second one in part, from the seller's own wallet to the buyer's.
// The API must confirm each transfer on chain before it records it, the buyer's
// balance must move by exactly the refunded amount, and the shop's history must
// show the `refunded` status (full) or `refunded_amount` on a `settled` row
// (partial). A personal, non-shop invoice is settled too, so the browser check
// can show the Refund button only on the shop's rows.
//
//   node scripts/devnet-refund-check.mjs --db /tmp/payvand-refund-smoke.db
//   node scripts/devnet-refund-check.mjs --api http://127.0.0.1:8787 --db /tmp/x.db
//
// The API must run with `SOLANA_CLUSTER=devnet` and a local SQLite database at
// `--db`: this script grants the new seller one subscription period there (so
// the shop routes accept it) without buying one on chain. Devnet only: it moves
// real devnet SOL from `--keypair` (the seller's linked wallet) and funds two
// throwaway buyer wallets from it.
import { createPrivateKey, randomBytes, sign as signBytes } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { readFile } from 'node:fs/promises'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import Database from 'better-sqlite3'
import {
  addSignersToTransactionMessage,
  address,
  appendTransactionMessageInstructions,
  createKeyPairSignerFromBytes,
  createSolanaRpc,
  createTransactionMessage,
  generateKeyPairSigner,
  getAddressEncoder,
  getBase58Decoder,
  getBase64EncodedWireTransaction,
  getProgramDerivedAddress,
  pipe,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners
} from '@vue-solana/nuxt/kit'
import { confirmTransactionSignature } from '@vue-solana/nuxt/core'

const SYSTEM_PROGRAM_ID = address('11111111111111111111111111111111')
const PKCS8_ED25519 = Buffer.from('302e020100300506032b657004220420', 'hex')
const LAMPORTS_PER_SOL = 1_000_000_000
const encoder = new TextEncoder()
const addressBytes = getAddressEncoder()

let API = ''
let AUTH = ''
let RPC = null
let CLUSTER = 'devnet'

function fail(message) {
  console.error(`FAIL ${message}`)
  process.exit(1)
}

function parseArgs(argv) {
  const args = {
    cluster: 'devnet',
    api: 'http://127.0.0.1:8787',
    keypair: join(homedir(), '.config/solana/id.json'),
    price: 20_000_000,
    rpc: ''
  }
  for (let i = 0; i < argv.length; i += 2) {
    const flag = argv[i]
    const value = argv[i + 1]
    if (!value || !flag.startsWith('--')) fail(`unexpected argument ${flag}; use --cluster, --api, --db, --keypair, --rpc, --price, --email, --password, --summary`)
    args[flag.slice(2)] = value
  }
  return args
}

function u64(value) {
  const out = new Uint8Array(8)
  new DataView(out.buffer).setBigUint64(0, BigInt(value), true)
  return out
}

function u32LengthPrefixed(text) {
  const body = encoder.encode(text)
  const out = new Uint8Array(4 + body.length)
  new DataView(out.buffer).setUint32(0, body.length, true)
  out.set(body, 4)
  return out
}

function concat(...parts) {
  const length = parts.reduce((sum, part) => sum + part.length, 0)
  const out = new Uint8Array(length)
  let at = 0
  for (const part of parts) {
    out.set(part, at)
    at += part.length
  }
  return out
}

function envValue(name) {
  try {
    const text = readFileSync(fileURLToPath(new URL('../.env', import.meta.url)), 'utf8')
    for (const line of text.split('\n')) {
      if (line.startsWith(`${name}=`)) return line.slice(name.length + 1).trim()
    }
  } catch {
    // No local .env: fall back to the public endpoint.
  }
  return ''
}

function programInstruction(idl, name, placements, args = new Uint8Array()) {
  const definition = idl.instructions.find(instruction => instruction.name === name)
  if (!definition) fail(`the IDL has no ${name} instruction`)
  const accounts = definition.accounts.flatMap(({ name: accountName, writable, signer, optional }) => {
    const resolved = placements[accountName]
    if (!resolved) {
      if (optional === true) return []
      fail(`${name} asks for an account this script cannot place: ${accountName}`)
    }
    return [{ address: resolved, role: (signer === true ? 2 : 0) + (writable === true ? 1 : 0) }]
  })
  return {
    programAddress: address(idl.address),
    accounts,
    data: concat(Uint8Array.from(definition.discriminator), args)
  }
}

async function pda(program, seeds) {
  const [found] = await getProgramDerivedAddress({ programAddress: program, seeds })
  return found
}

async function call(path, body, { method, raw = false } = {}) {
  const headers = {}
  if (AUTH) headers.authorization = `Bearer ${AUTH}`
  if (body !== undefined) headers['content-type'] = 'application/json'
  const response = await fetch(`${API}${path}`, {
    method: method ?? (body === undefined ? 'GET' : 'POST'),
    headers,
    body: body === undefined ? undefined : JSON.stringify(body)
  })
  const text = await response.text()
  if (!response.ok) {
    const error = new Error(`${path} answered ${response.status}: ${text.slice(0, 400)}`)
    error.status = response.status
    throw error
  }
  return raw ? text : JSON.parse(text)
}

async function lamports(who) {
  return Number((await RPC.getBalance(who, { commitment: 'confirmed' }).send()).value)
}

async function freshBuyer() {
  const signer = await generateKeyPairSigner()
  return signer
}

async function sendAdminTransfer(to, amountLamports) {
  const { value: lifetime } = await RPC.getLatestBlockhash().send()
  const message = addSignersToTransactionMessage(
    [ADMIN],
    pipe(
      createTransactionMessage({ version: 0 }),
      m => setTransactionMessageFeePayerSigner(ADMIN, m),
      m => setTransactionMessageLifetimeUsingBlockhash(lifetime, m),
      m => appendTransactionMessageInstructions([{
        programAddress: SYSTEM_PROGRAM_ID,
        accounts: [
          { address: ADMIN.address, role: 3 },
          { address: to, role: 1 }
        ],
        data: concat(new Uint8Array([2, 0, 0, 0]), u64(amountLamports))
      }], m)
    )
  )
  const signature = await RPC
    .sendTransaction(getBase64EncodedWireTransaction(await signTransactionMessageWithSigners(message)), { encoding: 'base64' })
    .send()
  try {
    await confirmTransactionSignature({ rpc: RPC }, signature, { timeoutMs: 108_000, pollIntervalMs: 1_200 })
  } catch (cause) {
    const reason = cause instanceof Error && cause.cause ? cause.cause : cause
    fail(`transfer failed: ${reason instanceof Error ? reason.message : JSON.stringify(reason)}`)
  }
  return signature
}

/** Signs the sign-in text the way a wallet does: plain ed25519 over the message. */
function siwsSignature(message, privateKey) {
  const bytes = new Uint8Array(signBytes(null, Buffer.from(message), privateKey))
  return getBase58Decoder().decode(bytes)
}

async function signUpAndLink() {
  const email = args.email ?? `refund-smoke-${Date.now().toString(36)}-${randomBytes(3).toString('hex')}@example.com`
  const password = args.password ?? `refund-${randomBytes(6).toString('hex')}-Aa1!`
  const account = await call('/api/auth/signup', { email, password })
  AUTH = account.token
  const userId = account.user.id

  const issued = await call('/api/auth/wallet/sign-in-input', { purpose: 'link', domain: 'localhost:3000' })
  const { domain, statement, uri, version, nonce } = issued.input
  const message = `${domain} wants you to sign in with your Solana account:\n${ADMIN.address}\n\n${statement}\n\nURI: ${uri}\nVersion: ${version}\nNonce: ${nonce}`
  const signature = siwsSignature(message, ADMIN_PRIVATE_KEY)
  await call('/api/auth/wallet/link', { address: ADMIN.address, signature, nonce })
  console.log(`account  ${email} (${userId})`)
  return { email, password, userId }
}

/** Grants one active subscription period in the local database, for the shop routes. */
function grantSubscription(userId) {
  const db = new Database(args.db)
  try {
    const now = Math.floor(Date.now() / 1000)
    db.prepare(
      'INSERT INTO subscriptions (id, user_id, currency, amount, payment_id, paid_at, expires_at) VALUES (?, ?, ?, ?, ?, ?, ?)'
    ).run(`smoke-${randomBytes(8).toString('hex')}`, userId, 'eurc', 1_700_000, `smoke-${randomBytes(8).toString('hex')}`, now, now + 30 * 86_400)
  } finally {
    db.close()
  }
}

/** Creates the shop and one product, returning the variant a buyer pays for. */
async function createShop() {
  const shop = await call('/api/shops', { name: 'Refund smoke shop', description: 'Plan 0023 devnet check', currency: 'sol' })
  const product = await call(`/api/shops/${shop.id}/products`, { name: 'Refund item', price_lamports: Number(args.price) })
  const variant = product.variants?.[0]?.id
  if (!variant) fail('the created product has no variant')
  console.log(`shop     ${shop.id}, product ${product.id}, variant ${variant}`)
  return { shopId: shop.id, variantId: variant }
}

/** Builds a shop invoice from the menu; the buyer pays what the shop priced. */
async function createShopInvoice(shopId, variantId) {
  const created = await call(`/api/shops/${shopId}/invoice`, {
    items: [{ variant_id: variantId, quantity: 1 }],
    cluster: CLUSTER
  })
  const payment = created.payment
  const amount = payment.options?.[0]?.amount ?? payment.amount_lamports
  return { paymentPda: payment.payment_pda ?? payment.id, reference: payment.reference, amount, memo: payment.memo }
}

async function createPersonalInvoice() {
  const reference = (await generateKeyPairSigner()).address
  const created = await call('/api/payments', {
    seller: ADMIN.address,
    reference,
    amount_lamports: 5_000_000,
    memo: 'Refund smoke personal',
    cluster: CLUSTER
  })
  const payment = created.payment
  const amount = payment.options?.[0]?.amount ?? payment.amount_lamports
  return { paymentPda: payment.payment_pda ?? payment.id, reference: payment.reference, amount, memo: payment.memo }
}

/** Pays an invoice from a throwaway buyer's own wallet, as its own sponsor. */
async function payInvoice(invoice, buyer, idl, program) {
  const configPda = await pda(program, [encoder.encode('config')])
  const treasury = await pda(program, [encoder.encode('treasury')])
  const receipt = await pda(program, [encoder.encode('payment-receipt'), addressBytes.encode(invoice.paymentPda)])
  const instruction = programInstruction(idl, 'settle_payment', {
    payer: buyer.address,
    payment: invoice.paymentPda,
    seller: ADMIN.address,
    receipt,
    reference: invoice.reference,
    config: configPda,
    treasury,
    system_program: SYSTEM_PROGRAM_ID,
    sponsor: buyer.address
  }, concat(u64(invoice.amount), u32LengthPrefixed(invoice.memo ?? '')))
  const { value: lifetime } = await RPC.getLatestBlockhash().send()
  const message = addSignersToTransactionMessage(
    [buyer],
    pipe(
      createTransactionMessage({ version: 0 }),
      m => setTransactionMessageFeePayerSigner(buyer, m),
      m => setTransactionMessageLifetimeUsingBlockhash(lifetime, m),
      m => appendTransactionMessageInstructions([instruction], m)
    )
  )
  const signature = await RPC
    .sendTransaction(getBase64EncodedWireTransaction(await signTransactionMessageWithSigners(message)), { encoding: 'base64' })
    .send()
  try {
    await confirmTransactionSignature({ rpc: RPC }, signature, { timeoutMs: 108_000, pollIntervalMs: 1_200 })
  } catch (cause) {
    const reason = cause instanceof Error && cause.cause ? cause.cause : cause
    fail(`settle failed: ${reason instanceof Error ? reason.message : JSON.stringify(reason)}`)
  }
  for (let attempt = 0; attempt < 20; attempt++) {
    const record = await call(`/api/payments/${invoice.paymentPda}?cluster=${CLUSTER}`)
    if (record.status === 'settled') {
      console.log(`settled  ${invoice.paymentPda} for ${invoice.amount} lamports, ${signature}`)
      return signature
    }
    await new Promise(resolve => setTimeout(resolve, 1_500))
  }
  fail(`invoice ${invoice.paymentPda} did not read back as settled`)
}

async function postRefund(shopId, invoice, amount, signature, note) {
  const response = await fetch(`${API}/api/shops/${shopId}/refunds`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'authorization': `Bearer ${AUTH}` },
    body: JSON.stringify({ invoice, amount, signature, note })
  })
  const text = await response.text()
  return { status: response.status, body: text ? JSON.parse(text) : null }
}

async function main() {
  args = parseArgs(process.argv.slice(2))
  if (args.cluster !== 'devnet') fail('this check spends devnet SOL only: use --cluster devnet')
  if (!args.db) fail('--db must name the local SQLite file the API is using')
  CLUSTER = args.cluster
  API = args.api.replace(/\/+$/, '')
  const endpoint = args.rpc || envValue('SOLANA_RPC_URL_DEVNET') || 'https://api.devnet.solana.com'
  RPC = createSolanaRpc(endpoint)
  const rpcHost = new URL(endpoint).host
  console.log(`api      ${API}`)
  console.log(`rpc      ${rpcHost} (${CLUSTER})`)

  const idl = JSON.parse(await readFile(new URL('../app/assets/payvand.idl.json', import.meta.url), 'utf8'))
  const program = address(idl.address)
  const secret = Uint8Array.from(JSON.parse(await readFile(args.keypair, 'utf8')))
  ADMIN = await createKeyPairSignerFromBytes(secret)
  ADMIN_PRIVATE_KEY = createPrivateKey({
    key: Buffer.concat([PKCS8_ED25519, Buffer.from(secret.slice(0, 32))]),
    format: 'der',
    type: 'pkcs8'
  })
  console.log(`seller   ${ADMIN.address} (${(await lamports(ADMIN.address)) / LAMPORTS_PER_SOL} SOL)`)

  const seller = await signUpAndLink()
  grantSubscription(seller.userId)
  const { shopId, variantId } = await createShop()
  const price = Number(args.price)
  const half = Math.floor(price / 2)

  const buyerFull = await freshBuyer()
  const buyerPartial = await freshBuyer()
  for (const buyer of [buyerFull, buyerPartial]) {
    await sendAdminTransfer(buyer.address, 50_000_000)
  }
  console.log(`buyers   full ${buyerFull.address}, partial ${buyerPartial.address}`)

  const invoiceFull = await createShopInvoice(shopId, variantId)
  const invoicePartial = await createShopInvoice(shopId, variantId)
  const invoicePersonal = await createPersonalInvoice()
  await payInvoice(invoiceFull, buyerFull, idl, program)
  await payInvoice(invoicePartial, buyerPartial, idl, program)
  await payInvoice(invoicePersonal, buyerFull, idl, program)

  const results = []
  function check(label, ok, detail = '') {
    results.push({ label, ok })
    console.log(`${ok ? 'ok  ' : 'FAIL'} ${label}${detail ? ` — ${detail}` : ''}`)
  }

  // Full refund of the first shop payment.
  const fullBefore = await lamports(buyerFull.address)
  const fullSignature = await sendAdminTransfer(buyerFull.address, price)
  const fullRefund = await postRefund(shopId, invoiceFull.paymentPda, price, fullSignature, 'full refund smoke')
  check('full refund accepted', fullRefund.status === 200, `HTTP ${fullRefund.status}`)
  check('full refund reports nothing left', fullRefund.body?.refunded === price && fullRefund.body?.remaining === 0,
    `refunded ${fullRefund.body?.refunded}, remaining ${fullRefund.body?.remaining}`)
  const fullAfter = await lamports(buyerFull.address)
  check('buyer balance moved by the full refund', fullAfter - fullBefore === price, `${fullAfter - fullBefore} lamports`)

  // Partial refund of the second shop payment.
  const partialBefore = await lamports(buyerPartial.address)
  const partialSignature = await sendAdminTransfer(buyerPartial.address, half)
  const partialRefund = await postRefund(shopId, invoicePartial.paymentPda, half, partialSignature, 'partial refund smoke')
  check('partial refund accepted', partialRefund.status === 200, `HTTP ${partialRefund.status}`)
  check('partial refund reports the remainder', partialRefund.body?.refunded === half && partialRefund.body?.remaining === price - half,
    `refunded ${partialRefund.body?.refunded}, remaining ${partialRefund.body?.remaining}`)
  const partialAfter = await lamports(buyerPartial.address)
  check('buyer balance moved by the partial refund', partialAfter - partialBefore === half, `${partialAfter - partialBefore} lamports`)

  // A refund over what is left is refused before any chain read.
  const overAmount = price - half + 1
  const fakeSignature = getBase58Decoder().decode(new Uint8Array(randomBytes(64)))
  const overRefund = await postRefund(shopId, invoicePartial.paymentPda, overAmount, fakeSignature, 'over refund')
  check('over-refund refused', overRefund.status === 400, `HTTP ${overRefund.status}: ${overRefund.body?.error ?? ''}`)

  // The shop's history shows the refunds: a full one is `refunded`, a partial
  // one stays `settled` with its `refunded_amount`.
  const history = await call(`/api/shops/${shopId}/transactions`)
  const fullRow = history.items.find(item => item.id === invoiceFull.paymentPda)
  const partialRow = history.items.find(item => item.id === invoicePartial.paymentPda)
  check('full refund row status is refunded', fullRow?.status === 'refunded', `status ${fullRow?.status}`)
  check('full refund row shows the refunded amount', fullRow?.refunded_amount === price && fullRow?.refunded_at_unix > 0,
    `refunded_amount ${fullRow?.refunded_amount}`)
  check('full refund row is a shop payment', fullRow?.from_shop === true && fullRow?.shop_id === shopId)
  check('partial refund row stays settled', partialRow?.status === 'settled', `status ${partialRow?.status}`)
  check('partial refund row shows the refunded amount', partialRow?.refunded_amount === half && partialRow?.refunded_at_unix > 0,
    `refunded_amount ${partialRow?.refunded_amount}`)

  const csv = await call(`/api/shops/${shopId}/transactions.csv`, undefined, { raw: true })
  const [header, ...csvRows] = csv.trim().split('\n').map(csvFields)
  const statusAt = header.indexOf('status')
  const refundedUnitsAt = header.indexOf('refunded_base_units')
  const fullFields = csvRows.find(fields => fields[0] === invoiceFull.paymentPda) ?? []
  const partialFields = csvRows.find(fields => fields[0] === invoicePartial.paymentPda) ?? []
  check('CSV keeps the refund columns', refundedUnitsAt >= 0 && header.includes('refunded_at'), header.join(','))
  check('CSV marks the full refund', fullFields[statusAt] === 'refunded' && fullFields[refundedUnitsAt] === String(price),
    `status ${fullFields[statusAt]}, refunded ${fullFields[refundedUnitsAt]}`)
  check('CSV keeps the partial refund settled', partialFields[statusAt] === 'settled' && partialFields[refundedUnitsAt] === String(half),
    `status ${partialFields[statusAt]}, refunded ${partialFields[refundedUnitsAt]}`)

  // The profile feed carries the same rows for the browser check, including the
  // personal payment that must not offer a refund.
  const profile = await call(`/api/me/transactions?limit=100`)
  const personalRow = profile.items.find(item => item.id === invoicePersonal.paymentPda)
  check('personal payment is not a shop payment', personalRow?.from_shop === false || !personalRow?.shop_id,
    `from_shop ${personalRow?.from_shop}, shop_id ${personalRow?.shop_id}`)

  const summary = {
    api: API,
    cluster: CLUSTER,
    email: seller.email,
    password: seller.password,
    shopId,
    price,
    full: { invoice: invoiceFull.paymentPda, signature: fullSignature },
    partial: { invoice: invoicePartial.paymentPda, signature: partialSignature, refunded: half },
    personal: { invoice: invoicePersonal.paymentPda }
  }
  if (args.summary) {
    const { writeFile } = await import('node:fs/promises')
    await writeFile(args.summary, `${JSON.stringify(summary, null, 2)}\n`)
  }
  console.log('\nsummary')
  console.log(JSON.stringify(summary, null, 2))

  const failed = results.filter(result => !result.ok)
  if (failed.length) {
    fail(`${failed.length} check(s) failed: ${failed.map(result => result.label).join('; ')}`)
  }
  console.log(`\nOK — ${results.length} checks passed`)
}

function csvFields(line) {
  const fields = []
  let field = ''
  let quoted = false
  for (let i = 0; i < line.length; i++) {
    const char = line[i]
    if (quoted) {
      if (char === '"' && line[i + 1] === '"') {
        field += '"'
        i++
      } else if (char === '"') {
        quoted = false
      } else {
        field += char
      }
    } else if (char === '"') {
      quoted = true
    } else if (char === ',') {
      fields.push(field)
      field = ''
    } else {
      field += char
    }
  }
  fields.push(field)
  return fields
}

let ADMIN = null
let ADMIN_PRIVATE_KEY = null
let args = { price: 20_000_000 }

main().catch((error) => {
  console.error(`FAIL ${error.message}`)
  if (process.env.DEBUG) console.error(error.stack)
  process.exitCode = 1
})
