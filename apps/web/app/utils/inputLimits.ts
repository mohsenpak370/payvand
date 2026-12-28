/**
 * The longest text a field takes, for limits several fields share. The API
 * checks its own copies: these only stop a visitor before the request is sent.
 */

/** The longest email address the API accepts. */
export const MAX_EMAIL_LENGTH = 254

/** A search term. An admin searches by email address, so it fits one. */
export const MAX_SEARCH_LENGTH = MAX_EMAIL_LENGTH

/** A pasted payment code: the JSON behind a QR, far below this in practice. */
export const MAX_PAYMENT_CODE_LENGTH = 8192

/** A shop's or a payment's description, in characters. */
export const MAX_DESCRIPTION_LENGTH = 300

/** The on-chain note. In bytes, because that is what the program counts. */
export const MAX_MEMO_BYTES = 96
