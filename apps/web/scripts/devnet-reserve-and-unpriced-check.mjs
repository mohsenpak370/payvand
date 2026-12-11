#!/usr/bin/env node
// The two devnet checks plan 0021 owes on the deployed program:
//
// 1. A token settle in a mint the policy does not price is refused with
//    `MintNotPriced` (6024) before any transfer. It is simulated, so no failed
//    transaction is left on chain.
// 2. `withdraw_treasury` can be taken down to its reserve, and one lamport more
//    is refused with `TreasuryUnderfunded` (6014).
//
// It runs on either devnet build: the invoice is 8 bytes since contract plan
// 0021 task 6.1 and 262 before it, so the reserve is taken from the deployed
// program rather than assumed. The run puts the withdrawal back when it ends, so
// the pool can carry the next token settle without a hand top-up; the command
// for doing it by hand is printed too.
//
//   node scripts/devnet-reserve-and-unpriced-check.mjs --cluster devnet
//
// Run `node scripts/devnet-token-fee-check.mjs --relayer <key> --skip-self` after
// it: that is the sponsored token settle the drained treasury must still carry.
import { execFileSync } from 'node:child_process'
import { readFile } from 'node:fs/promises'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import {
  addSignersToTransactionMessage,
  address,
  appendTransactionMessageInstructions,
  createKeyPairSignerFromBytes,
  createSolanaRpc,
  createTransactionMessage,
  getAddressDecoder,
  getAddressEncoder,
  generateKeyPairSigner,
  getBase64EncodedWireTransaction,
  getProgramDerivedAddress,
  pipe,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  signTransactionMessageWithSigners
} from '@vue-solana/nuxt/kit'
import { confirmTransactionSignature, getClusterEndpoint, isSolanaError } from '@vue-solana/nuxt/core'

const TOKEN_PROGRAM_ID = address('TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA')
const ASSOCIATED_TOKEN_PROGRAM_ID = address('ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL')
const SYSTEM_PROGRAM_ID = address('11111111111111111111111111111111')
/** `PaymentError::MintNotPriced`: the invoice's mint is not one the policy prices. */
const MINT_NOT_PRICED = 6024
/** `PaymentError::TreasuryUnderfunded`: the withdrawal would eat the reserve. */
const TREASURY_UNDERFUNDED = 6014
/**
 * The two invoice spaces a build can allocate: `TOKEN_PAYMENT_SPACE` is 8 since
 * plan 0021 task 6.1 and was 262 before it. Which one is live is a property of
 * the deployed program, so the run asks the program (see `part 2`) instead of
 * assuming one.
 */
const INVOICE_SPACE_AFTER_6_1 = 8
const INVOICE_SPACE_BEFORE_6_1 = 262
/** `PAYMENT_RECEIPT_SPACE`, the marker the reserve also covers. */
const RECEIPT_SPACE = 48
const encoder = new TextEncoder()
const bytes = getAddressEncoder()
const addresses = getAddressDecoder()

function fail(message) {
  console.error(`error: ${message}`)
  process.exit(1)
}

function parseArgs(argv) {
  const args = { cluster: 'devnet', keypair: join(homedir(), '.config/solana/id.json') }
  for (let i = 0; i < argv.length; i += 2) {
    const flag = argv[i]
    const value = argv[i + 1]
    if (!value || !flag.startsWith('--')) fail(`unexpected argument ${flag}; use --cluster, --keypair, --rpc`)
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

/** `system_program::transfer`: the pool is a plain system account. */
function transfer(from, to, lamports) {
  return {
    programAddress: SYSTEM_PROGRAM_ID,
    accounts: [
      { address: from, role: 3 },
      { address: to, role: 1 }
    ],
    data: concat(new Uint8Array([2, 0, 0, 0]), u64(lamports))
  }
}

function concat(...parts) {
  const length = parts.reduce((total, part) => total + part.length, 0)
  const out = new Uint8Array(length)
  let at = 0
  for (const part of parts) {
    out.set(part, at)
    at += part.length
  }
  return out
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

function describe(rejection) {
  if (!rejection) return 'no reason given'
  if (rejection instanceof Error) {
    const logs = rejection.context?.logs
    return `${rejection.message}${Array.isArray(logs) ? `\n  ${logs.join('\n  ')}` : ''}`
  }
  return JSON.stringify(rejection, (_key, value) => (typeof value === 'bigint' ? value.toString() : value))
}

/**
 * Runs `attempt` until it works, waiting out the public RPC's 429s first: a rate
 * limit says nothing about the transaction.
 */
async function retrying(label, attempt) {
  for (let tries = 1; ; tries += 1) {
    try {
      return await attempt()
    } catch (cause) {
      if (!/429|Too Many Requests/.test(describe(cause)) || tries === 4) throw cause
      console.log(`  rate limited on ${label}, retrying in ${tries * 15}s`)
      await new Promise(resolve => setTimeout(resolve, tries * 15_000))
    }
  }
}

async function main() {
  const args = parseArgs(process.argv.slice(2))
  const endpoint = args.rpc ?? getClusterEndpoint(args.cluster)
  if (!endpoint) fail(`--cluster ${args.cluster} has no public RPC: pass --rpc`)
  const rpc = createSolanaRpc(endpoint)

  const idlPath = fileURLToPath(new URL('../app/assets/payvand.idl.json', import.meta.url))
  const idl = JSON.parse(await readFile(idlPath, 'utf8'))
  const program = address(idl.address)
  const admin = await createKeyPairSignerFromBytes(Uint8Array.from(JSON.parse(await readFile(args.keypair, 'utf8'))))

  async function pda(seeds) {
    const [found] = await getProgramDerivedAddress({ programAddress: program, seeds })
    return found
  }

  async function ata(owner, mint) {
    const [found] = await getProgramDerivedAddress({
      programAddress: ASSOCIATED_TOKEN_PROGRAM_ID,
      seeds: [bytes.encode(owner), bytes.encode(TOKEN_PROGRAM_ID), bytes.encode(mint)]
    })
    return found
  }

  /** `spl-token`, for the mint and the accounts this run needs. */
  function token(command, ...rest) {
    const out = execFileSync('spl-token', [
      command,
      ...rest,
      '--url',
      endpoint,
      '--fee-payer',
      args.keypair,
      '--output',
      'json'
    ], { encoding: 'utf8', maxBuffer: 4 * 1024 * 1024 })
    return JSON.parse(out.slice(out.indexOf('{')))
  }

  const config = await pda([encoder.encode('config')])
  const treasury = await pda([encoder.encode('treasury')])

  const info = await retrying('config', () => rpc.getAccountInfo(config, { encoding: 'base64' }).send())
  if (!info.value) fail(`no config account at ${config}`)
  const raw = Uint8Array.from(atob(info.value.data[0]), char => char.charCodeAt(0))
  if (raw.length !== 184) fail(`config is ${raw.length} bytes: this check wants the v4 layout (184)`)
  const view = new DataView(raw.buffer, raw.byteOffset, raw.byteLength)
  const usdcMint = addresses.decode(raw.slice(76, 108))
  const networkFeeLamports = Number(view.getBigUint64(140, true))

  const lamports = async account => Number((await retrying('balance', () => rpc.getBalance(account).send())).value)
  const rent = async space => Number(await retrying('rent', () => rpc.getMinimumBalanceForRentExemption(space).send()))
  const sellerTokens = async account =>
    Number((await retrying('seller balance', () => rpc.getTokenAccountBalance(account).send())).value.amount)

  async function send(feePayer, signers, instructions) {
    const { value: lifetime } = await retrying('blockhash', () => rpc.getLatestBlockhash().send())
    const message = addSignersToTransactionMessage(
      signers,
      pipe(
        createTransactionMessage({ version: 0 }),
        m => setTransactionMessageFeePayerSigner(feePayer, m),
        m => setTransactionMessageLifetimeUsingBlockhash(lifetime, m),
        m => appendTransactionMessageInstructions(instructions, m)
      )
    )
    const wire = getBase64EncodedWireTransaction(await signTransactionMessageWithSigners(message))
    const signature = await retrying('send', () => rpc.sendTransaction(wire, { encoding: 'base64' }).send())
    await retrying('confirmation', () =>
      confirmTransactionSignature({ rpc }, signature, { timeoutMs: 108_000, pollIntervalMs: 1_200 })
    )
    return signature
  }

  /**
   * What a simulated instruction answers: the program's own error, as text, or
   * `null` when the program accepts it. `expectRefusal` is what turns an
   * acceptance into a failed run; a probe passes `false`.
   */
  async function simulate(name, instruction, { expectRefusal = true } = {}) {
    const { value: lifetime } = await retrying('blockhash', () => rpc.getLatestBlockhash().send())
    const message = pipe(
      createTransactionMessage({ version: 0 }),
      m => setTransactionMessageFeePayerSigner(admin, m),
      m => setTransactionMessageLifetimeUsingBlockhash(lifetime, m),
      m => appendTransactionMessageInstructions([instruction], m)
    )
    const wire = getBase64EncodedWireTransaction(await signTransactionMessageWithSigners(message))
    const simulation = await retrying('simulation', () =>
      rpc.simulateTransaction(wire, { encoding: 'base64', sigVerify: false, replaceRecentBlockhash: true }).send()
    )
    if (!simulation.value.err) {
      if (expectRefusal) fail(`${name} was accepted; this run expected a refusal`)
      return null
    }
    // A simulation reports `{ InstructionError: ['0', { Custom: '6024' }] }`,
    // and can carry a lamport count as a BigInt, which JSON cannot print.
    return JSON.stringify(simulation.value.err, (_key, value) => (typeof value === 'bigint' ? value.toString() : value))
  }

  const checks = []
  console.log(`cluster   ${args.cluster} (${endpoint})`)
  console.log(`program   ${program}`)
  console.log(`admin     ${admin.address}`)
  console.log(`policy    ${usdcMint} … network ${networkFeeLamports} lamports per signature`)

  // ---------------------------------------------------------------- part 1
  // A mint the policy does not name. Every account the settle validates still
  // has to exist, so the run opens them first; nothing is minted, because the
  // refusal comes before any balance is read.
  const unpricedMint = address(token('create-token', '--decimals', '6').commandOutput.address)
  const buyerTokens = await ata(admin.address, unpricedMint)
  token('create-account', unpricedMint, '--owner', admin.address)

  // Neither the seller nor the reference signs, so neither needs a keypair.
  const seller = (await generateKeyPairSigner()).address
  const sellerAccount = await ata(seller, unpricedMint)
  token('create-account', unpricedMint, '--owner', seller)

  const treasuryTokens = await ata(treasury, unpricedMint)
  const opened = await send(admin, [admin], [
    programInstruction(idl, 'open_treasury_token_account', {
      admin: admin.address,
      config,
      treasury,
      mint: unpricedMint,
      treasury_token_account: treasuryTokens,
      token_program: TOKEN_PROGRAM_ID,
      system_program: SYSTEM_PROGRAM_ID,
      associated_token_program: ASSOCIATED_TOKEN_PROGRAM_ID
    })
  ])
  console.log(`\nunpriced mint        ${unpricedMint}`)
  console.log(`  treasury account   ${treasuryTokens}  (${opened})`)

  const amount = 5_000_000
  const reference = (await generateKeyPairSigner()).address
  const payment = await pda([
    encoder.encode('token-payment'),
    bytes.encode(seller),
    bytes.encode(reference),
    bytes.encode(unpricedMint),
    u64(amount)
  ])
  const receipt = await pda([encoder.encode('payment-receipt'), bytes.encode(payment)])
  const sellerBefore = await sellerTokens(sellerAccount)

  const refusal = await simulate('a settle in an unpriced mint', programInstruction(idl, 'settle_token_payment', {
    payer: admin.address,
    payment,
    seller,
    seller_token_account: sellerAccount,
    payer_token_account: buyerTokens,
    mint: unpricedMint,
    receipt,
    reference,
    config,
    treasury,
    treasury_token_account: treasuryTokens,
    token_program: TOKEN_PROGRAM_ID,
    system_program: SYSTEM_PROGRAM_ID,
    sponsor: admin.address
  }, concat(u64(amount), u32LengthPrefixed('unpriced mint check'))))
  const sellerAfter = await sellerTokens(sellerAccount)

  console.log(`  refused with       ${refusal}`)
  console.log(`  seller tokens      ${sellerBefore} → ${sellerAfter}`)
  checks.push(['the unpriced settle is refused with MintNotPriced', refusal.includes(MINT_NOT_PRICED)])
  checks.push(['the refused settle moved no tokens', sellerBefore === 0 && sellerAfter === 0])

  // ---------------------------------------------------------------- part 2
  // Down to the reserve: both record rents, two signatures of network fee and
  // the treasury's own rent. One lamport more has to be refused.
  //
  // The invoice's size is the deployed program's, not this script's: an 8-byte
  // account since task 6.1, 262 before it. Ask it. A withdrawal that is legal
  // only at the smaller reserve is simulated; if the program answers
  // `TreasuryUnderfunded`, the larger invoice is the one it allocates.
  const rentReceipt = await rent(RECEIPT_SPACE)
  const rentTreasury = await rent(0)
  const reserveFor = async space =>
    (await rent(space)) + rentReceipt + networkFeeLamports * 2 + rentTreasury
  const withdraw = amount => programInstruction(idl, 'withdraw_treasury', {
    admin: admin.address,
    config,
    treasury,
    system_program: SYSTEM_PROGRAM_ID
  }, u64(amount))

  const before = await lamports(treasury)
  const reserveAfter = await reserveFor(INVOICE_SPACE_AFTER_6_1)
  const reserveBefore = await reserveFor(INVOICE_SPACE_BEFORE_6_1)
  if (before - reserveAfter <= 0) {
    fail(`the treasury holds ${before} lamports, at or below the ${reserveAfter}-lamport reserve of either build; fund it and rerun`)
  }

  // A withdrawal that only the smaller reserve allows: accepted means the
  // deployed program allocates the 8-byte invoice.
  const probe = await simulate('a withdrawal that only the 8-byte reserve allows', withdraw(before - reserveAfter), {
    expectRefusal: false
  })
  if (probe !== null && !probe.includes(String(TREASURY_UNDERFUNDED))) {
    fail(`the reserve probe was refused with ${probe}, not TreasuryUnderfunded; is the treasury the program's?`)
  }
  const invoiceSpace = probe === null ? INVOICE_SPACE_AFTER_6_1 : INVOICE_SPACE_BEFORE_6_1
  const reserve = invoiceSpace === INVOICE_SPACE_AFTER_6_1 ? reserveAfter : reserveBefore
  const rentInvoice = await rent(invoiceSpace)
  const available = before - reserve
  if (available <= 0) fail(`the treasury holds ${before}, at or below its ${reserve}-lamport reserve; fund it and rerun`)
  console.log(`\ndeployed build     invoice ${invoiceSpace} bytes, reserve ${reserve} lamports`)

  const overAsk = await simulate('a withdrawal one lamport past the reserve', withdraw(available + 1))
  const signature = await send(admin, [admin], [withdraw(available)])
  const after = await lamports(treasury)

  console.log(`\ntreasury reserve`)
  console.log(`  token invoice rent ${rentInvoice}  (${invoiceSpace} bytes)`)
  console.log(`  receipt rent       ${rentReceipt}`)
  console.log(`  network × 2        ${networkFeeLamports * 2}`)
  console.log(`  own rent           ${rentTreasury}`)
  console.log(`  reserve            ${reserve}`)
  console.log(`  balance            ${before} → ${after} (withdrew ${available})`)
  console.log(`  signature          ${signature}`)
  console.log(`  one more lamport   ${overAsk}`)
  checks.push(['a withdrawal past the reserve is refused with TreasuryUnderfunded', overAsk.includes(String(TREASURY_UNDERFUNDED))])
  checks.push(['the treasury is left at exactly its reserve', after === reserve])

  // ---------------------------------------------------------------- part 3
  // Back to where it started. A treasury left at its reserve meets the letter of
  // the guard and nothing more: the next token settle refunds out of it, so the
  // run that drained it puts the lamports back before it ends. The admin pays the
  // transfer's own fee, so the pool gets exactly what the withdrawal took.
  const byHand = `solana transfer ${treasury} ${available} --from ${args.keypair} --url ${endpoint} --fee-payer ${args.keypair}`
  let topUp = null
  try {
    topUp = await send(admin, [admin], [transfer(admin.address, treasury, available)])
  } catch (cause) {
    console.log(`\nthe top-up did not land: ${describe(cause)}`)
  }
  const restored = await lamports(treasury)

  console.log(`\ntreasury top-up`)
  console.log(`  transfer           ${available} lamports back to the pool`)
  console.log(`  balance            ${after} → ${restored}`)
  console.log(`  by hand            ${byHand}`)
  if (topUp) console.log(`  signature          ${topUp}`)
  checks.push(['the treasury holds its pre-run balance again', restored === before])

  for (const [label, ok] of checks) console.log(`${ok ? 'ok  ' : 'FAIL'} ${label}`)
  if (checks.some(([, ok]) => !ok)) process.exit(1)
  console.log('\nnext: node scripts/devnet-token-fee-check.mjs --cluster devnet --relayer ../../.secrets/sponsor.json --skip-self')
}

try {
  await main()
} catch (cause) {
  if (isSolanaError(cause)) console.error(describe(cause))
  else console.error(cause?.stack ?? describe(cause))
  process.exit(1)
}
