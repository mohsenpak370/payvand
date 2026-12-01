/**
 * How long a download's blob URL stays alive after the click.
 *
 * Safari reads the blob while the click is still unwinding: a URL revoked in
 * the same tick is already gone by the time it asks for the bytes, so it
 * cancels the download instead of saving it. Waiting is the whole fix, and a
 * minute costs one small object.
 */
const DOWNLOAD_URL_LIFETIME_MS = 60_000

/** Hands a blob to the browser as a file of the given name. */
export function downloadBlob(blob: Blob, fileName: string): void {
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = fileName
  document.body.append(link)
  link.click()
  link.remove()
  setTimeout(() => URL.revokeObjectURL(url), DOWNLOAD_URL_LIFETIME_MS)
}
