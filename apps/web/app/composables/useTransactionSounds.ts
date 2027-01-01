/**
 * The two sounds a payment makes: a coin dropping when it goes through, and a
 * low womp when it does not. The message cards at the top of the screen have two
 * more: a pop for a notification and a marimba run for a new badge. Kids mode
 * adds a small bell for a passed lesson.
 *
 * They are the WAV files in public/sounds, decoded into an AudioBuffer once and
 * played back through one shared AudioContext. That context is the gesture a
 * browser needs before it will let audio play at all, so it is resumed on the
 * same tap that sends the payment; the files are decoded ahead of time, which
 * keeps the sound from waiting on a fetch that starts inside the click.
 *
 * A payment can also settle in a tab nobody is touching: the buyer taps "open
 * in wallet", pays in that app and comes back. The sheet unlocks the context on
 * its first tap or key press, and a sound the browser refused before that is
 * held for the next one instead of being dropped, so the coin still lands on
 * the page rather than only in the wallet app. The hold belongs to the screen
 * that earned it — the checkout drops it when its result is dismissed or it is
 * left — so a refused coin can never ring from a tap on another page.
 *
 * Whether they play is a browser preference like the currency: it follows this
 * device and is on until someone turns it off in settings.
 */
export const SOUND_STORAGE_KEY = 'payvand.sounds.v1'

const SOURCES = {
  success: '/sounds/success-coin.wav',
  failure: '/sounds/failure-womp.wav',
  notification: '/sounds/success-pop.wav',
  badge: '/sounds/success-marimba.wav',
  kidsPass: '/sounds/success-chime.wav'
} as const

type SoundName = keyof typeof SOURCES

/**
 * The files are peak-normalised, and a short percussive hit reads much louder
 * than the steady tones this replaced at the same peak, so it plays well below
 * full scale.
 */
const LEVEL = 0.45

/**
 * How long a refused sound waits for the page to be touched. A coin a minute
 * after the payment is still the payment's sound; one played out of a tap much
 * later than that would just be noise.
 */
const PENDING_MS = 60_000

/** How late a card's sound may start and still belong to the card. */
const NOTICE_LATE_MS = 1_500

/** One context for every sound: browsers cap how many a page may create. */
let context: AudioContext | null = null

function audio(): AudioContext | null {
  if (typeof window === 'undefined') return null
  if (!context) {
    const Ctor = window.AudioContext
      // Safari before 14 shipped it prefixed, and some webviews still do.
      ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext
    if (!Ctor) return null
    context = new Ctor()
  }
  // Muted until a gesture happened; the payment tap is usually the first one.
  if (context.state === 'suspended') void context.resume()
  return context
}

/**
 * Each file's bytes, fetched once. Kept apart from decoding because decoding
 * needs an AudioContext, and creating one before the page has been touched is
 * what Chrome warns about ("The AudioContext was not allowed to start").
 */
const fetched = new Map<SoundName, Promise<ArrayBuffer | null>>()

function fetchBytes(name: SoundName): Promise<ArrayBuffer | null> {
  const cached = fetched.get(name)
  if (cached) return cached
  const pending = fetch(SOURCES[name])
    .then((response) => {
      if (!response.ok) throw new Error(`sound ${name}: ${response.status}`)
      return response.arrayBuffer()
    })
    .catch(() => null)
  fetched.set(name, pending)
  return pending
}

/** Decoded once per file; the promise is cached so two payments share one decode. */
const decoded = new Map<SoundName, Promise<AudioBuffer | null>>()

function load(ctx: AudioContext, name: SoundName): Promise<AudioBuffer | null> {
  const cached = decoded.get(name)
  if (cached) return cached
  const pending = fetchBytes(name)
    .then(bytes => (bytes ? ctx.decodeAudioData(bytes) : null))
    .catch(() => null)
  decoded.set(name, pending)
  return pending
}

/**
 * A sound the browser would not start yet, waiting for a gesture it can play
 * from. Only one is kept: a second settlement replaces the first rather than
 * queueing a coin behind a womp.
 */
let pendingSound: { name: SoundName, until: number } | null = null

/**
 * Drops a held sound. The page that deferred it calls this when the result it
 * belongs to is gone, so the next tap elsewhere cannot play it.
 */
export function discardPendingTransactionSound() {
  pendingSound = null
}

function playBuffer(ctx: AudioContext, buffer: AudioBuffer) {
  const source = ctx.createBufferSource()
  const amp = ctx.createGain()
  amp.gain.value = LEVEL
  source.buffer = buffer
  source.connect(amp)
  amp.connect(ctx.destination)
  source.start()
}

/**
 * Plays the held sound. It is held by name because one refused before the page
 * was ever touched has no context to decode it with yet; usually the unlock
 * gesture has already decoded it and this resolves at once.
 */
async function flushPendingSound(ctx: AudioContext) {
  const held = pendingSound
  if (!held || ctx.state !== 'running') return
  if (Date.now() > held.until) {
    pendingSound = null
    return
  }
  const buffer = await load(ctx, held.name)
  // Discarded, replaced or turned off while it decoded.
  if (pendingSound !== held) return
  pendingSound = null
  if (buffer && ctx.state === 'running') playBuffer(ctx, buffer)
}

/**
 * Whether the page is known never to have been touched. Creating the context
 * then is what Chrome warns about, and it could not play anyway. Browsers
 * without `userActivation` answer false and keep the old path.
 */
function untouched(): boolean {
  if (!import.meta.client) return false
  const activation = (navigator as { userActivation?: { hasBeenActive: boolean } }).userActivation
  return activation?.hasBeenActive === false
}

/**
 * Both files fetched before the first payment needs them. Only the bytes: the
 * context is created, and the files decoded, on the page's first gesture (see
 * unlockTransactionSounds), so loading a page never starts audio.
 */
export function preloadTransactionSounds() {
  if (!import.meta.client) return
  for (const name of Object.keys(SOURCES) as SoundName[]) void fetchBytes(name)
}

/** Whether the one-time unlock listeners are still attached. */
let unlocking = false

/**
 * Resumes the context on the page's first tap, touch or key press, and plays
 * whatever it refused before that. Safari only starts an AudioContext from
 * inside a gesture handler, so a settlement that arrives afterwards — from the
 * poll, with no tap of its own — needs the context to have been resumed while
 * the buyer was still here.
 *
 * The listeners remove themselves once the context runs. Calling this again is
 * a no-op while they wait.
 */
export function unlockTransactionSounds(soundsEnabled: () => boolean = () => true) {
  if (!import.meta.client || unlocking) return
  unlocking = true
  const types = ['pointerdown', 'touchstart', 'keydown'] as const
  const unlock = () => {
    const ctx = audio()
    if (!ctx) return
    // Decode now, inside the gesture that created the context, so the first
    // payment still does not wait on it. Turned-off sounds stay undecoded.
    if (soundsEnabled()) {
      for (const name of Object.keys(SOURCES) as SoundName[]) void load(ctx, name)
    }
    void ctx.resume().then(() => {
      // Still refused: this gesture was not enough, so the listeners stay for
      // the next one.
      if (ctx.state !== 'running') return
      for (const type of types) window.removeEventListener(type, unlock, true)
      unlocking = false
      void flushPendingSound(ctx)
    })
  }
  for (const type of types) window.addEventListener(type, unlock, true)
}

export function useTransactionSounds() {
  const enabled = useState<boolean>('sounds-enabled', () => true)

  function setEnabled(next: boolean) {
    enabled.value = next
    // Turning sounds off drops one already held for the next tap.
    if (!next) pendingSound = null
    // Turned on after the unlock gesture skipped them: decode now, so the first
    // payment afterwards does not wait on it. Only into a context that already
    // exists; without one the unlock gesture still decodes them.
    if (next && context) {
      for (const name of Object.keys(SOURCES) as SoundName[]) void load(context, name)
    }
    try {
      localStorage.setItem(SOUND_STORAGE_KEY, next ? 'on' : 'off')
    } catch {
      // Private mode without storage: the choice still holds for this visit.
    }
  }

  /**
   * The hold lives in this module, but it belongs to a screen: dropping it when
   * that screen unmounts is what keeps a refused coin from following the buyer
   * to the next page.
   */
  if (getCurrentScope()) onScopeDispose(discardPendingTransactionSound)

  async function play(name: SoundName) {
    if (!enabled.value) return
    // Nobody has touched the page yet (the buyer paid in their wallet app and
    // has not tapped since): hold the sound for the unlock gesture rather than
    // create a context the browser would refuse to start.
    if (!context && untouched()) {
      pendingSound = { name, until: Date.now() + PENDING_MS }
      return
    }
    const ctx = audio()
    if (!ctx) return
    const buffer = await load(ctx, name)
    // Turned off, or unmounted into a context that closed, while decoding.
    if (!buffer || !enabled.value) return
    // A suspended context means no gesture has reached the page yet. Resuming
    // is allowed once the buyer has tapped anything, so try that first and keep
    // the sound for the next tap only when the browser still refuses.
    if (ctx.state !== 'running') {
      await ctx.resume().catch(() => {})
      if (!enabled.value) return
    }
    // Read after the resume: the state this started with no longer describes it.
    const state: AudioContextState = ctx.state
    if (state === 'closed') return
    if (state !== 'running') {
      pendingSound = { name, until: Date.now() + PENDING_MS }
      return
    }
    playBuffer(ctx, buffer)
  }

  /**
   * A card's sound plays with the card or not at all. It is never held for the
   * next tap: that slot is the payment's, and a pop out of an unrelated tap
   * would announce a card that has already closed.
   */
  async function playNotice(name: 'notification' | 'badge') {
    if (!enabled.value || (!context && untouched())) return
    const startedAt = Date.now()
    const ctx = audio()
    if (!ctx) return
    const buffer = await load(ctx, name)
    if (!buffer) return
    if (ctx.state !== 'running') await ctx.resume().catch(() => {})
    // Read after the resume, which may have waited for a much later gesture.
    const state: AudioContextState = ctx.state
    if (!enabled.value || state !== 'running' || Date.now() - startedAt > NOTICE_LATE_MS) return
    playBuffer(ctx, buffer)
  }

  /** A coin dropping — a payment settled. */
  function playSuccess() {
    void play('success')
  }

  /** The womp — softer than a buzz, still a no. */
  function playFailure() {
    void play('failure')
  }

  /** A small bell — a kids lesson exam passed. */
  function playKidsPass() {
    void play('kidsPass')
  }

  return { enabled, setEnabled, playSuccess, playFailure, playKidsPass, playNotice, discardPending: discardPendingTransactionSound }
}
