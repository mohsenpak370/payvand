/**
 * The few facts about the business that more than one machine-readable file
 * needs at once: the JSON-LD on the homepage, the `llms.txt` an agent reads,
 * and the Markdown copy of the pages.
 *
 * They live here, in `shared/`, because both sides of the app use them — the
 * pages that render them for people and the server routes that print them for
 * crawlers and agents — and a second copy is how two answers to "what is this
 * site" drift apart.
 */

export const SITE_NAME = 'Payvand'

/**
 * The address a person or an agent can write to. It is quoted in the contact
 * page, in the Organization schema and in `llms.txt`, so changing it is one
 * edit. It must be a mailbox someone actually reads: it is the contact an
 * assistant will hand to a customer.
 */
export const CONTACT_EMAIL = 'hello@payvand.app'

/** The country the service is run from; schema.org needs one in a PostalAddress. */
export const CONTACT_COUNTRY = 'IR'

/** The path a page is cited by: no trailing slash, except the home page. */
export function canonicalPath(path: string): string {
  return path.replace(/\/+$/, '') || '/'
}

/**
 * What the product is, in the words a buyer or an agent would search for. These
 * are the terms the structured data declares (`keywords` and `knowsAbout`), and
 * the homepage title carries the first one, so a search for the brand and the
 * product has something to match.
 */
export const PRODUCT_TERMS = [
  'Solana QR payments',
  'QR code payments',
  'USDC payments on Solana',
  'EURC payments',
  'crypto payment terminal'
] as const

/**
 * One sentence on what the site is, for the machine-readable files. It is not
 * marketing copy: an agent quotes this, so it says what happens and to whom.
 */
export const SITE_SUMMARY
  = 'Payvand turns a Solana wallet into a payment terminal: a seller creates a QR code for an amount, the customer scans it and pays in SOL, USDC or EURC from their own wallet, and the seller is paid directly.'
