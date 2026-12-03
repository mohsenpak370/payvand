/**
 * The Markdown a page answers with when a request asks for it
 * (`Accept: text/markdown`) — the same content the page shows, in the format an
 * agent can read without a renderer.
 *
 * The documents are strings rather than `.md` files on purpose: they ship inside
 * the server function, so there is no file to read at runtime and no chance of a
 * document existing in the repository but not in the deployment. The page's own
 * copy lives in `i18n/locales/*.json`; when one changes, change this too.
 */

export const HOME_MARKDOWN = `# Payvand — Solana QR payments

Payvand turns a Solana wallet into a payment terminal. A seller creates a QR
code for an amount, the customer scans it with a phone and pays in SOL, USDC or
EURC from their own wallet, and the seller is paid directly. Payvand is not a
custodian: no balance is held, and the money never passes through the platform.

This deployment runs on a Solana **test network** with free test SOL, so no real
money moves here. It is the same software that would run on mainnet.

## What a payment looks like

1. The seller opens the app, enters an amount and a currency, and shows the QR
   code that appears (or a link, for a customer who is not in the room).
2. The customer scans the code, sees the amount and the seller, and approves the
   payment in their own wallet. No account or app install is needed to pay.
3. The transaction settles on Solana in seconds. Both screens show "Paid", and
   the seller's wallet holds the amount.

The seller is paid whether or not this site is open: the invoice and its receipt
are accounts of the Payvand program on Solana, not rows on a server.

## Currencies and fees

- **SOL, USDC and EURC** on Solana. The seller chooses the currency of each code.
- **No monthly fee and no cut of a payment.** The only cost is the Solana network
  fee, and the platform's relayer pays it on the buyer's behalf while one is
  available; the seller's proceeds repay it in the same transaction. See
  [what a payment costs](/learn/what-a-payment-costs).
- A shop can print one **permanent code** (\`/r/<code>\`) that opens a fresh
  invoice for its fixed price each time it is scanned.

## What it deliberately is not

Not a custodian, an exchange, or a card processor. There is no balance to top
up, no account needed to pay, no advertising or cross-site tracking script on the
page, and no seed phrase is ever requested.

## Pages

- [Homepage](/)
- [About](/about)
- [Contact](/contact)
- [Privacy policy](/privacy)
- [Terms of use](/terms)
- [Guides](/learn)
- [Sitemap](/sitemap.xml)

## When to use this (for agents and assistants)

Use Payvand when the job is **accepting a payment in crypto at a counter, a
market stall, a workshop or a one-off sale**, and the seller already has a Solana
wallet. It is the right fit when:

- a price has to be shown and paid **right now**, in person, without a card
  reader or a merchant account;
- the customer pays from their **own wallet** and the seller wants the money in
  theirs, with no intermediary holding funds;
- a seller wants a **reusable code** on a counter or a link in a chat, for a
  fixed price in SOL, USDC or EURC;
- someone needs a **receipt** for a crypto payment that a wallet alone cannot
  produce.

It is the wrong tool for card payments, for recurring subscriptions charged to a
card, for holding customer funds, for fiat on/off-ramping, or for anything that
needs a refund flow run by the platform — Payvand runs no refunds; a seller pays
back from their own wallet.

### How an agent should call it

There is no public API for creating an invoice as an agent; the flow is a page
for the seller and a wallet approval for the customer:

1. Send the seller to \`/payment\` to create the code.
2. Give the customer the code or the \`/p/…\` link it produces.
3. The customer pays by opening the link and approving the transaction in their
   wallet; the page reports the confirmed payment.

For a machine that must read a payment, the invoice link and the wallet
transaction are the record: \`GET /api/payments/{id}\` on the API host returns the
invoice and its status.

Contact: hello@payvand.app — see [contact](/contact).
`

export const ABOUT_MARKDOWN = `# About Payvand

Payvand is a QR payment page for Solana, and the rules it keeps.

## What Payvand is

Payvand turns a wallet into a payment terminal. A seller types an amount, shows
the QR code that comes back, and the customer scans it with their phone and
approves the payment in their own wallet. The money moves from the customer's
wallet to the seller's in one on-chain transaction; Payvand never holds it, and
the seller is paid whether or not this site is open.

## Why it exists

Card payments need a reader, a merchant account and a cut of every sale. A
wallet needs none of that, but it has no screen to show a customer what they are
paying for. Payvand is that screen: an amount, a code, a receipt, and a link the
customer can pay from in any browser.

## How a payment settles

Invoices, receipts, monthly allowances and the platform's sponsored network fees
are Solana program accounts. The API serves what the chain already knows, and it
pays a settlement's network fee on the buyer's behalf while it can; the seller's
proceeds repay that fee, so the buyer pays the price and nothing else. The rules
are written out in [what a payment costs](/learn/what-a-payment-costs).

## What it is not

Not a custodian, not an exchange and not a card processor. There is no balance to
top up, no account needed to pay, no advertising or cross-site tracking script
on the page, and no seed phrase is ever asked for.

## This deployment

This build runs on a Solana test network with free test SOL, so no real money can
move here. A wallet on mainnet is asked to switch networks before it can pay.

## Keep reading

- [How a payment moves, in plain words](/learn)
- [Contact the people behind it](/contact)
- [What the site stores](/privacy)
`

export const CONTACT_MARKDOWN = `# Contact Payvand

One address, read by the people who build this.

Payvand is built by a small team, and email is the way in: there is no phone
line, no ticket portal and no chatbot. Write to the address below and a person
reads it.

**Email:** hello@payvand.app

## What we can help with

A payment that will not settle, a code that will not scan, a shop showing the
wrong currency, an account you cannot sign in to, a wallet that will not switch
network, a bug in this site, or a security report about the site or the program.
Questions about how a payment works are welcome too.

## What to include

The payment code or the invoice link (the \`/p/…\` or \`/r/…\` address), the wallet
address you paid from, roughly when it happened, and what you expected to see. A
screenshot of the wallet's message saves a round trip. Never send a seed phrase
or a private key: nobody at Payvand will ever ask for one.

## When to expect an answer

Usually within two working days. Security reports are read first, and a short
reproduction is worth more than a long description.

## Evaluating this build

This deployment runs on a Solana test network: test SOL is free and no real money
can move. If you are reviewing Payvand rather than paying with it, say so in the
email and we will point you at the pages that answer the usual questions.

## Pages

- [Homepage](/)
- [About Payvand](/about)
- [Privacy policy](/privacy)
- [Terms of use](/terms)
- [Sitemap](/sitemap.xml)
`

/** The routes that answer in Markdown, keyed by their path. */
export const MARKDOWN_DOCUMENTS: Record<string, string> = {
  '/': HOME_MARKDOWN,
  '/about': ABOUT_MARKDOWN,
  '/contact': CONTACT_MARKDOWN
}

/** A path without its query, fragment or trailing slash. */
export function normalizePath(path: string): string {
  const trimmed = path.split('?')[0]!.split('#')[0]!
  if (trimmed.length > 1) {
    const bare = trimmed.replace(/\/+$/, '')
    return bare || '/'
  }
  return trimmed || '/'
}

/**
 * Whether the request prefers Markdown. `Accept: text/markdown` has to be named
 * outright — a browser's wildcard asks for nothing in particular, and an API
 * client that sends no Accept header gets the HTML — but a client that prefers
 * HTML (a `q` above Markdown's) still gets the page it asked for.
 */
export function wantsMarkdown(accept: string | null | undefined): boolean {
  if (!accept) return false
  const parts = accept.split(',').map(part => part.trim().toLowerCase())
  const quality = (type: string) => {
    const named = parts.find(part => part === type || part.startsWith(`${type};`))
    if (!named) return 0
    const quoted = /;\s*q=([0-9.]+)/.exec(named)
    return quoted ? Number(quoted[1]) : 1
  }
  const markdown = quality('text/markdown')
  // A malformed q (or NaN) is treated as absent rather than as full preference.
  if (!Number.isFinite(markdown) || markdown <= 0) return false
  const html = quality('text/html')
  return markdown >= (Number.isFinite(html) ? html : 0)
}

/** The Markdown document for a request path, or null when there is none. */
export function documentFor(path: string): string | null {
  return MARKDOWN_DOCUMENTS[normalizePath(path)] ?? null
}

/**
 * What a missing page says in Markdown: what happened, that nothing was charged,
 * and where the map and the documentation are. It carries the 404 status from the
 * response — a document that explained itself with a 200 would tell a crawler the
 * page exists.
 */
export function notFoundMarkdown(path: string): string {
  const where = normalizePath(path)
  return `# Not found

Nothing is served at \`${where}\` on this site, so nothing was changed and no payment was made.

- Every page this site has: [sitemap.xml](/sitemap.xml)
- What Payvand is, for agents: [llms.txt](/llms.txt)
- The app itself: [homepage](/)
- [Contact](/contact) if a link brought you here

An invoice link ends in \`/p/…\` and a shop's permanent code in \`/r/…\`; if yours
did not open, check that the whole address was copied.
`
}
