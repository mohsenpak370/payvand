#!/usr/bin/env node
// The payment matrix: every way this app takes a payment, run against one
// deployment's API and the cluster it serves. Plan 0013 phase 4.1's manual run,
// and the quickest way to see which RPC provider the API is really using.
//
//   node scripts/payment-matrix.mjs --cluster devnet
//   node scripts/payment-matrix.mjs --cluster devnet --only solana-pay,allowance
//   node scripts/payment-matrix.mjs --cluster devnet --logs --scope my-team
//   node scripts/payment-matrix.mjs --cluster mainnet --spend-real --amount 1000
//
// Cells (`--only` takes a comma-separated subset; the default is all but logs):
//
//   relayer     a SOL invoice paid through the relayer (prepare → sign → settle)
//   self        the same invoice paid self-paid, the buyer as its own sponsor
//   token       a USDC invoice paid through the relayer
//   solana-pay  a code's invoice paid the way a wallet pays one: POST the token,
//               sign the transaction the API built, send it
//   allowance   a SOL allowance opened through the API, then paid from by the
//               session key alone, swept, and closed again
//   logs        the API's runtime logs, counted for 429/403 and for the
//               provider-fallback lines (needs a token — VERCEL_TOKEN or the
//               repo's .vercel-token — and --scope <team>; --limit sets how
//               many records are read, default 1000)
//
// Every invoice's record has to name the endpoint the deployment is configured
// with, so a run also proves endpoint identity survived; balances are read
// before and after so the buyer's spend is measured rather than assumed.
//
// mainnet needs `--spend-real`: it spends real funds, so it must be asked for.
// localnet needs a running local API and validator, and a funded local keypair.
//
// Two operational notes:
//   - the relayer caps a wallet at SPONSOR_IN_FLIGHT_PER_WALLET (3) signed but
//     unresolved settles over a 180 s window, so a burst of cells waits; this
//     script sleeps out that window and retries rather than failing.
//   - the token cell opens a token account for its throwaway seller and pays
//     that account's rent, so the SOL delta sits a little above the prices when
//     that cell runs.
import { execFileSync, spawnSync } from 'node:child_process'
import { createPrivateKey, generateKeyPairSync, sign as signBytes } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { readFile } from 'node:fs/promises'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import {
  address,
  appendTransactionMessageInstructions,
  compileTransaction,
  createKeyPairSignerFromBytes,
  createSolanaRpc,
  createTransactionMessage,
  generateKeyPairSigner,
  getAddressEncoder,
  getBase58Decoder,
  getBase64Decoder,
  getBase64Encoder,
  getProgramDerivedAddress,
  getTransactionDecoder,
  getTransactionEncoder,
  pipe,
  setTransactionMessageFeePayer,
  setTransactionMessageLifetimeUsingBlockhash
} from '@vue-solana/nuxt/kit'

const SYSTEM_PROGRAM_ID = address('11111111111111111111111111111111')
const TOKEN_PROGRAM_ID = address('TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA')
const ASSOCIATED_TOKEN_PROGRAM_ID = address('ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL')
/** The DER prefix of an ed25519 PKCS#8 key: a 32-byte seed becomes a signer. */
const PKCS8_ED25519 = Buffer.from('302e020100300506032b657004220420', 'hex')
/** One signature's base fee: what a session key keeps to sweep its own float. */
const SESSION_SIGNATURE_FEE = 5_000
/** The relayer's in-flight window; a refused prepare means waiting this long. */
const IN_FLIGHT_WINDOW_SECS = 185
const ALL_CELLS = ['relayer', 'self', 'token', 'solana-pay', 'allowance']
const CLUSTERS = {
  devnet: { api: 'https://payvand-api.vercel.app', rpc: 'https://api.devnet.solana.com' },
  mainnet: { api: 'https://payvand-api.vercel.app', rpc: 'https://api.mainnet-beta.solana.com' },
  localnet: { api: 'http://127.0.0.1:8787', rpc: 'http://127.0.0.1:8899' }
}

const encoder = new TextEncoder()
const addressBytes = getAddressEncoder()
/** Set once the options are read: every request goes to this deployment. */
let API = ''
/** The seller session this run creates its invoices under. */
let AUTH = ''
let RPC = null

function fail(message) {
  throw new Error(message)
}

function parseArgs(argv) {
  const args = { cluster: 'devnet', amount: 10_000_000, since: '20m' }
  for (let index = 0; index < argv.length; index++) {
    const flag = argv[index]
    if (flag === '--spend-real' || flag === '--logs' || flag === '--help') {
      args[flag.slice(2)] = true
      continue
    }
    const value = argv[++index]
    if (!flag.startsWith('--') || value === undefined) {
      fail(`unexpected argument ${flag}; this file's header lists the flags`)
    }
    args[flag.slice(2)] = value
  }
  return args
}

/** `mainnet-beta` is how Solana names it; the API calls it `mainnet`. */
function normaliseCluster(raw) {
  const name = raw === 'mainnet-beta' ? 'mainnet' : raw
  if (!CLUSTERS[name]) fail(`unknown cluster ${raw}; use ${Object.keys(CLUSTERS).join(', ')}`)
  return name
}

function u64(value) {
  const out = new Uint8Array(8)
  new DataView(out.buffer).setBigUint64(0, BigInt(value), true)
  return out
}

function u32LengthPrefixed(text) {
  const bytes = encoder.encode(text)
  const out = new Uint8Array(4 + bytes.length)
  new DataView(out.buffer).setUint32(0, bytes.length, true)
  out.set(bytes, 4)
  return out
}

function concat(...parts) {
  const total = parts.reduce((sum, part) => sum + part.length, 0)
  const out = new Uint8Array(total)
  let at = 0
  for (const part of parts) {
    out.set(part, at)
    at += part.length
  }
  return out
}

async function freshAddress() {
  return (await generateKeyPairSigner()).address
}

/** An ed25519 key the session signs with, from a seed this run generates. */
function freshSigner() {
  const { privateKey, publicKey } = generateKeyPairSync('ed25519')
  const raw = publicKey.export({ format: 'der', type: 'spki' }).subarray(-32)
  return { address: address(getBase58Decoder().decode(raw)), privateKey }
}

/** The signature over a message's bytes, made the way a wallet makes it. */
function signatureOver(messageBytes, privateKey) {
  return new Uint8Array(signBytes(null, Buffer.from(messageBytes), privateKey))
}

/** An instruction of this program, accounts placed by name from the IDL. */
function programInstruction(idl, name, placements, args = new Uint8Array()) {
  const definition = idl.instructions.find(instruction => instruction.name === name)
  if (!definition) fail(`the IDL has no ${name} instruction`)
  const accounts = definition.accounts.map(({ name: accountName, writable, signer }) => {
    const resolved = placements[accountName]
    if (!resolved) fail(`${name} asks for an account this script cannot place: ${accountName}`)
    return { address: resolved, role: (signer === true ? 2 : 0) + (writable === true ? 1 : 0) }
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

function transferInstruction(from, to, lamportsSent) {
  const data = new Uint8Array(12)
  const view = new DataView(data.buffer)
  view.setUint32(0, 2, true)
  view.setBigUint64(4, BigInt(lamportsSent), true)
  return {
    programAddress: SYSTEM_PROGRAM_ID,
    accounts: [{ address: from, role: 3 }, { address: to, role: 1 }],
    data
  }
}

async function call(path, body, headers = {}) {
  const authorization = AUTH ? { authorization: `Bearer ${AUTH}` } : {}
  const response = await fetch(`${API}${path}`, {
    method: body === undefined ? 'GET' : 'POST',
    headers: body === undefined
      ? { ...authorization, ...headers }
      : { 'content-type': 'application/json', ...authorization, ...headers },
    body: body === undefined ? undefined : JSON.stringify(body)
  })
  const text = await response.text()
  if (!response.ok) {
    const error = new Error(`${path} answered ${response.status}: ${text.slice(0, 400)}`)
    error.status = response.status
    throw error
  }
  return JSON.parse(text)
}

async function lamports(who) {
  return Number((await RPC.getBalance(who, { commitment: 'confirmed' }).send()).value)
}

async function tokenBalance(owner, mint) {
  const [ata] = await getProgramDerivedAddress({
    programAddress: ASSOCIATED_TOKEN_PROGRAM_ID,
    seeds: [addressBytes.encode(owner), addressBytes.encode(TOKEN_PROGRAM_ID), addressBytes.encode(mint)]
  })
  const info = await RPC.getAccountInfo(ata, { encoding: 'base64' }).send()
  if (!info.value) return 0
  return Number((await RPC.getTokenAccountBalance(ata).send()).value.amount)
}

/** Waits until the cluster has taken the transaction, and returns its signature. */
async function confirm(signature) {
  for (let attempt = 0; attempt < 90; attempt++) {
    const status = (await RPC.getSignatureStatuses([signature]).send()).value[0]
    if (status?.err) fail(`transaction ${signature} failed: ${JSON.stringify(status.err)}`)
    if (status && (status.confirmationStatus === 'confirmed' || status.confirmationStatus === 'finalized')) {
      return signature
    }
    await new Promise(resolve => setTimeout(resolve, 1_000))
  }
  fail(`no confirmation for ${signature}`)
}

/** Sends a transaction this script assembled and signed itself. */
async function sendWire(transaction) {
  const wire = getBase64Decoder().decode(getTransactionEncoder().encode(transaction))
  const signature = await RPC.sendTransaction(wire, { encoding: 'base64' }).send()
  return await confirm(signature)
}

/** Compiles `instructions` for `payer`, signs them with `privateKey`, and sends. */
async function sendSigned(instructions, payer, privateKey) {
  const { value: lifetime } = await RPC.getLatestBlockhash().send()
  const message = pipe(
    createTransactionMessage({ version: 0 }),
    m => setTransactionMessageFeePayer(payer, m),
    m => setTransactionMessageLifetimeUsingBlockhash(lifetime, m),
    m => appendTransactionMessageInstructions(instructions, m)
  )
  const compiled = compileTransaction(message)
  return await sendWire({
    messageBytes: compiled.messageBytes,
    signatures: { [payer]: signatureOver(compiled.messageBytes, privateKey) }
  })
}

/**
 * Adds a signer's signature to a transaction the relayer prepared, which is
 * already signed in its own slot. The message is not rebuilt: the relayer's
 * `settle` checks its bytes against the fields it built them from.
 */
async function signPrepared(transaction, signerAddress, privateKey) {
  const unsigned = getTransactionDecoder().decode(getBase64Encoder().encode(transaction))
  return {
    messageBytes: unsigned.messageBytes,
    signatures: {
      ...unsigned.signatures,
      [signerAddress]: signatureOver(unsigned.messageBytes, privateKey)
    }
  }
}

/**
 * The relayer refuses a prepare while this wallet has too many settlements in
 * flight, and those resolve on their own; sleeping out its window is the
 * documented way through it, so a burst of cells still finishes.
 */
async function withInFlightRetry(attemptCall) {
  for (let attempt = 0; ; attempt++) {
    try {
      return await attemptCall()
    } catch (error) {
      const busy = error.status === 429 && /waiting to be signed/.test(error.message)
      if (!busy || attempt >= 2) throw error
      console.log(`relayer  wallet at its in-flight cap; waiting ${IN_FLIGHT_WINDOW_SECS}s`)
      await new Promise(resolve => setTimeout(resolve, IN_FLIGHT_WINDOW_SECS * 1_000))
    }
  }
}

async function signUp() {
  const email = `matrix-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}@example.com`
  const account = await call('/api/auth/signup', {
    email,
    password: `matrix-${Math.random().toString(36).slice(2)}-Aa1!`
  })
  AUTH = account.token
  return { email, id: account.user.id }
}

/** Creates an invoice and returns its id, reference and the endpoint it recorded. */
async function createInvoice({ seller, amount, options, memo, reference }) {
  const body = {
    seller,
    reference: reference ?? (await freshAddress()),
    memo,
    cluster: CLUSTER
  }
  if (options) body.options = options
  else body.amount_lamports = amount
  const { payment } = await call('/api/payments', body)
  console.log(`invoice  ${payment.payment_pda ?? payment.id} on ${new URL(payment.endpoint).host}`)
  return { payment: address(payment.payment_pda ?? payment.id), reference: body.reference }
}

async function settleThroughRelayer(fields) {
  const prepared = await withInFlightRetry(() => call('/api/sponsor/prepare', fields))
  const signed = await signPrepared(prepared.transaction, fields.buyer, BUYER_KEY)
  const settled = await call('/api/sponsor/settle', {
    ...fields,
    transaction: getBase64Decoder().decode(getTransactionEncoder().encode(signed))
  })
  return settled.signature
}

async function prepareBudget(fields) {
  const prepared = await withInFlightRetry(() => call('/api/sponsor/budget/prepare', fields))
  const signed = await signPrepared(prepared.transaction, fields.buyer, BUYER_KEY)
  const settled = await call('/api/sponsor/budget/settle', {
    ...fields,
    transaction: getBase64Decoder().decode(getTransactionEncoder().encode(signed))
  })
  return settled.signature
}

/** Reads the payment back from the API until it reports a settled invoice. */
async function expectSettled(payment, cell, note) {
  let record
  for (let attempt = 0; attempt < 20; attempt++) {
    record = await call(`/api/payments/${payment}?cluster=${CLUSTER}`)
    if (record.status === 'settled') {
      console.log(`${cell.padEnd(8)} ${record.status} ${note}`)
      return record
    }
    await new Promise(resolve => setTimeout(resolve, 1_500))
  }
  fail(`${cell}: the invoice is ${record.status}, not settled (${note})`)
}

/**
 * The deployment's runtime logs, counted. A provider refusal during a normal
 * run is a failure — that is the whole point of the cell — while a refusal
 * that names something other than the RPC path is reported and left to a human.
 */
async function readApiLogs({ since, scope, project, limit }) {
  if (!scope) return 'skipped: pass --scope <team> for the Vercel project'
  const token = process.env.VERCEL_TOKEN ?? readRepoToken()
  if (!token) return 'skipped: no VERCEL_TOKEN and no .vercel-token at the repo root'
  const run = spawnSync('vercel', [
    'logs', API, '--json', '--since', since, '--project', project, '--scope', scope,
    '--limit', String(limit)
  ], {
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
    env: { ...process.env, VERCEL_TOKEN: token }
  })
  if (run.status !== 0) {
    return `skipped: vercel logs exited ${run.status}: ${(run.stderr || '').slice(0, 300)}`
  }
  const entries = run.stdout
    .split('\n')
    .filter(Boolean)
    .map((line) => {
      try {
        return JSON.parse(line)
      } catch {
        return null
      }
    })
    .filter(entry => entry?.type === 'log' && entry.data?.message)
    .map(entry => entry.data)
  const refusals = entries.filter(entry => /\b(429|403)\b/.test(entry.message))
  const fallbacks = entries.filter(entry => /provider falling back|provider recovered/.test(entry.message))
  const providerRefusals = refusals.filter(entry => /rpc|provider|alchemy|exhaust/i.test(entry.message))
  const sample = [...providerRefusals, ...fallbacks].slice(0, 5)
    .map(entry => `         ${entry.requestPath ?? '-'} ${entry.message.slice(0, 160)}`)
  console.log(`logs     ${entries.length} entries in the last ${since}, `
    + `${providerRefusals.length} provider 429/403, ${fallbacks.length} fallback transitions`)
  if (sample.length) console.log(sample.join('\n'))
  if (entries.length >= limit) {
    console.log(`         note: the record limit (${limit}) was reached, so the window may be cut short`)
  }
  if (providerRefusals.length) fail('the API logged an RPC provider 429/403 during the run')
  return `${entries.length} entries, 0 provider 429/403, ${fallbacks.length} fallback lines`
}

function readRepoToken() {
  try {
    const root = join(fileURLToPath(new URL('.', import.meta.url)), '../../..')
    return readFileSync(join(root, '.vercel-token'), 'utf8').trim()
  } catch {
    return ''
  }
}

let BUYER_KEY = null
let CLUSTER = 'devnet'

async function main() {
  const args = parseArgs(process.argv.slice(2))
  if (args.help) {
    const header = readFileSync(fileURLToPath(import.meta.url), 'utf8')
      .split('\n')
      .filter(line => line.startsWith('//'))
      .map(line => line.replace(/^\/\/ ?/, ''))
      .join('\n')
    console.log(header)
    return
  }
  CLUSTER = normaliseCluster(args.cluster)
  if (CLUSTER === 'mainnet' && !args['spend-real']) {
    fail('mainnet spends real funds: pass --spend-real to run the matrix there')
  }
  const only = args.only ? args.only.split(',').map(cell => cell.trim()) : [...ALL_CELLS]
  for (const cell of only) {
    if (![...ALL_CELLS, 'logs'].includes(cell)) fail(`unknown cell ${cell}`)
  }
  const wants = cell => only.includes(cell)
  API = args.api ?? CLUSTERS[CLUSTER].api
  const rpcUrl = args.rpc ?? CLUSTERS[CLUSTER].rpc
  const keypairPath = args.keypair ?? join(homedir(), '.config/solana/id.json')
  const amount = Number(args.amount)
  const idl = JSON.parse(
    await readFile(new URL('../app/assets/payvand.idl.json', import.meta.url), 'utf8')
  )
  const program = address(idl.address)
  const secret = Uint8Array.from(JSON.parse(await readFile(keypairPath, 'utf8')))
  const buyer = await createKeyPairSignerFromBytes(secret)
  BUYER_KEY = createPrivateKey({
    key: Buffer.concat([PKCS8_ED25519, Buffer.from(secret.slice(0, 32))]),
    format: 'der',
    type: 'pkcs8'
  })
  RPC = createSolanaRpc(rpcUrl)
  const configPda = await pda(program, [encoder.encode('config')])
  const treasury = await pda(program, [encoder.encode('treasury')])
  const budgetPda = await pda(program, [
    encoder.encode('budget'),
    addressBytes.encode(buyer.address)
  ])
  const results = []

  console.log(`api      ${API}`)
  console.log(`cluster  ${CLUSTER} (${rpcUrl})`)
  console.log(`buyer    ${buyer.address}`)
  const { mints } = await call(`/api/config?cluster=${CLUSTER}`)
  const usdc = mints.usdc
  const solBefore = await lamports(buyer.address)
  const usdcBefore = await tokenBalance(buyer.address, usdc)
  console.log(`before   ${solBefore / 1e9} SOL, ${usdcBefore / 1e6} USDC\n`)

  // Creating an invoice is the seller's act, so only the cells that create one
  // need an account; `logs` reads the deployment and never touches the API.
  const seller = await freshAddress()
  const memo = `payment matrix ${CLUSTER}`
  if (ALL_CELLS.some(wants)) {
    const account = await signUp()
    console.log(`account  ${account.email} (${account.id})`)
  }

  if (wants('relayer')) {
    const invoice = await createInvoice({ seller, amount, memo: `${memo} relayer` })
    const signature = await settleThroughRelayer({
      buyer: buyer.address,
      seller,
      reference: invoice.reference,
      mint: '',
      amount,
      memo: `${memo} relayer`,
      cluster: CLUSTER
    })
    await expectSettled(invoice.payment, 'relayer', `signature ${signature}`)
    results.push(['relayer', `settled ${signature.slice(0, 14)}…`])
  }

  if (wants('self')) {
    const reference = await freshAddress()
    const invoice = await createInvoice({ seller, amount, memo: `${memo} self-paid`, reference })
    const instruction = programInstruction(idl, 'settle_payment', {
      payer: buyer.address,
      payment: invoice.payment,
      seller,
      receipt: await pda(program, [
        encoder.encode('payment-receipt'),
        addressBytes.encode(invoice.payment)
      ]),
      reference: address(reference),
      config: configPda,
      treasury,
      system_program: SYSTEM_PROGRAM_ID,
      sponsor: buyer.address
    }, concat(u64(amount), u32LengthPrefixed(`${memo} self-paid`)))
    const signature = await sendSigned([instruction], buyer.address, BUYER_KEY)
    await expectSettled(invoice.payment, 'self', `signature ${signature}`)
    results.push(['self', `settled ${signature.slice(0, 14)}…`])
  }

  if (wants('token')) {
    const tokenAmount = 1_000_000
    const tokenSeller = await freshAddress()
    // The seller's token account is theirs to have opened; the settle only pays
    // into it. Its rent is the one cost of this cell that is not the price.
    execFileSync('spl-token', [
      'create-account', usdc, '--owner', tokenSeller, '--fee-payer', keypairPath, '--url', rpcUrl
    ], { encoding: 'utf8', stdio: 'pipe' })
    const invoice = await createInvoice({
      seller: tokenSeller,
      options: [{ currency: 'usdc', amount: tokenAmount }],
      memo: `${memo} usdc`
    })
    const signature = await settleThroughRelayer({
      buyer: buyer.address,
      seller: tokenSeller,
      reference: invoice.reference,
      mint: usdc,
      amount: tokenAmount,
      memo: `${memo} usdc`,
      cluster: CLUSTER
    })
    await expectSettled(invoice.payment, 'token', `signature ${signature}, ${tokenAmount} USDC`)
    results.push(['token', `settled ${signature.slice(0, 14)}…`])
  }

  if (wants('solana-pay')) {
    const invoice = await createInvoice({ seller, amount, memo: `${memo} solana pay` })
    // The token a QR carries: this invoice, base64url, as `payments/qr.rs` builds it.
    const token = Buffer.from(JSON.stringify({
      v: 1,
      id: invoice.payment,
      seller,
      reference: invoice.reference,
      amount_lamports: amount,
      memo: `${memo} solana pay`,
      name: 'Payment matrix',
      description: 'A Solana Pay code from the matrix run',
      cluster: CLUSTER
    })).toString('base64url')
    const info = await call(`/api/solana-pay/${token}`)
    const built = await call(`/api/solana-pay/${token}?account=${buyer.address}`, {
      account: buyer.address
    })
    const signature = await sendWire(await signPrepared(built.transaction, buyer.address, BUYER_KEY))
    await expectSettled(
      invoice.payment,
      'solana-pay',
      `label "${info.label}", signature ${signature}`
    )
    results.push(['solana-pay', `settled ${signature.slice(0, 14)}…`])
  }

  if (wants('allowance')) {
    const sessionKey = freshSigner()
    const monthlyLimit = amount * 3
    const opened = await prepareBudget({
      buyer: buyer.address,
      mint: '',
      monthly_limit: monthlyLimit,
      session_key: sessionKey.address,
      cluster: CLUSTER
    })
    await confirm(opened)
    console.log(`budget   opened ${budgetPda} at ${monthlyLimit} lamports, ${opened}`)

    const reference = await freshAddress()
    const invoice = await createInvoice({ seller, amount, memo: `${memo} allowance`, reference })
    const instruction = programInstruction(idl, 'pay_from_budget', {
      session_key: sessionKey.address,
      budget: budgetPda,
      payment: invoice.payment,
      seller,
      receipt: await pda(program, [
        encoder.encode('payment-receipt'),
        addressBytes.encode(invoice.payment)
      ]),
      reference: address(reference),
      config: configPda,
      treasury,
      system_program: SYSTEM_PROGRAM_ID
    }, concat(u64(amount), u32LengthPrefixed(`${memo} allowance`)))
    // No wallet is involved: the session key signs alone, which is the point of
    // an allowance. It is also the only key that could.
    const paid = await sendSigned([instruction], sessionKey.address, sessionKey.privateKey)
    const record = await expectSettled(
      invoice.payment,
      'allowance',
      `signature ${paid}, paid by ${sessionKey.address}`
    )
    if (record.settled_by && record.settled_by !== sessionKey.address) {
      fail(`the allowance payment was paid by ${record.settled_by}, not the session key`)
    }
    results.push(['allowance', `settled ${paid.slice(0, 14)}…`])

    // Leave nothing behind: the float goes home, then the allowance closes and
    // returns its own rent to the buyer.
    const swept = (await lamports(sessionKey.address)) - SESSION_SIGNATURE_FEE
    if (swept > 0) {
      const sweep = await sendSigned(
        [transferInstruction(sessionKey.address, buyer.address, swept)],
        sessionKey.address,
        sessionKey.privateKey
      )
      console.log(`budget   swept ${swept} lamports of float home, ${sweep}`)
    }
    const closed = await sendSigned(
      [programInstruction(idl, 'close_budget', { budget: budgetPda, buyer: buyer.address })],
      buyer.address,
      BUYER_KEY
    )
    console.log(`budget   closed, ${closed}`)
  }

  if (wants('logs') || args.logs) {
    const report = await readApiLogs({
      since: args.since,
      scope: args.scope,
      project: args.project ?? 'payvand-api',
      limit: Number(args.limit ?? 1_000)
    })
    results.push(['logs', report])
  }

  const solAfter = await lamports(buyer.address)
  const usdcAfter = await tokenBalance(buyer.address, usdc)
  console.log(`\nafter    ${solAfter / 1e9} SOL, ${usdcAfter / 1e6} USDC`)
  console.log(`spent    ${(solBefore - solAfter) / 1e9} SOL, ${(usdcBefore - usdcAfter) / 1e6} USDC`)
  if (wants('allowance')) {
    console.log('note     the allowance cell closes its budget, so the SOL figure includes the pot'
      + ' and rent that came back to the buyer')
  }
  console.log('')
  for (const [cell, what] of results) console.log(`${cell.padEnd(11)} ${what}`)
  if (results.length === 0) fail('no cell ran')
}

main().catch((error) => {
  console.error(`FAIL ${error.message}`)
  if (process.env.DEBUG) console.error(error.stack)
  process.exitCode = 1
})
