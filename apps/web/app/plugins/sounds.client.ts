import {
  SOUND_STORAGE_KEY,
  preloadTransactionSounds,
  unlockTransactionSounds
} from '~/composables/useTransactionSounds'

/**
 * Restores the choice made on the settings page. Sounds are on by default, so
 * only a deliberate "off" needs carrying over to the next visit.
 */
export default defineNuxtPlugin(() => {
  const soundsEnabled = useState<boolean>('sounds-enabled', () => true)
  try {
    const stored = localStorage.getItem(SOUND_STORAGE_KEY)
    if (stored === 'on') soundsEnabled.value = true
    else if (stored === 'off') soundsEnabled.value = false
  } catch {
    // No storage (private mode, embedded webview): keep the default.
  }
  // Fetch both files now, so the first payment is not waiting on a fetch.
  if (soundsEnabled.value) preloadTransactionSounds()
  // A payment can settle while nobody is touching the page — the buyer paid in
  // their wallet app and is on the way back — so the context is created and
  // unlocked on the first tap, before the settlement needs it, and the files
  // are decoded then.
  unlockTransactionSounds(() => soundsEnabled.value)
})
