import { Resvg } from '@resvg/resvg-wasm'
import satori from 'satori'

let wasmReady: Promise<void> | null = null

async function ensureWasm() {
  if (!wasmReady) {
    const { initWasm } = await import('@resvg/resvg-wasm')
    const storage = useStorage('assets:server')
    const raw = await storage.getItemRaw('resvg.wasm', 'buffer' as never)
    if (!raw) throw new Error('resvg.wasm asset missing')
    const u8 = raw instanceof Uint8Array ? raw : (Buffer.isBuffer(raw) ? new Uint8Array(raw) : new Uint8Array(raw as ArrayBuffer))
    const txt = new TextDecoder().decode(u8)
    let bin: Uint8Array
    const m = txt.match(/base64ToUint8Array\("([^"]+)"\)/)
    if (m && m[1]) {
      const b64 = m[1].replace(/\s+/g, '')
      bin = Uint8Array.from(atob(b64), c => c.charCodeAt(0))
    } else {
      bin = u8
    }
    wasmReady = initWasm(bin)
  }
  return wasmReady
}

async function loadFont(file: string): Promise<ArrayBuffer> {
  const storage = useStorage('assets:server')
  const raw = await storage.getItemRaw(file, 'buffer' as never)
  if (!raw) throw new Error(`${file} asset missing`)
  const u8 = raw instanceof Uint8Array ? raw : (Buffer.isBuffer(raw) ? new Uint8Array(raw) : new Uint8Array(raw as ArrayBuffer))
  const txt = new TextDecoder().decode(u8)
  let bin: Uint8Array
  const m = txt.match(/base64ToUint8Array\("([^"]+)"\)/)
  if (m && m[1]) {
    const b64 = m[1].replace(/\s+/g, '')
    bin = Uint8Array.from(atob(b64), c => c.charCodeAt(0))
  } else {
    bin = u8
  }
  return bin.buffer.slice(bin.byteOffset, bin.byteOffset + bin.byteLength) as ArrayBuffer
}

function isLatinOnly(name: string): boolean {
  return /^[\x20-\x7E]+$/.test(name)
}

export async function renderShopCard(shop: { name: string, description: string, currency: string, productCount: number }): Promise<Uint8Array> {
  await ensureWasm()
  const name = shop.name.trim()
  if (!name || name.length > 48 || !isLatinOnly(name)) {
    throw new Error('unsupported shop name for OG rendering')
  }

  const regular = await loadFont('og-font.ttf')
  const bold = await loadFont('og-font-bold.ttf')

  const svg = await satori(
    {
      type: 'div',
      props: {
        style: {
          width: '1200px',
          height: '630px',
          display: 'flex',
          flexDirection: 'column',
          justifyContent: 'space-between',
          padding: '72px',
          background: '#1e2a44',
          color: '#ffffff',
          fontFamily: 'Noto Sans'
        },
        children: [
          {
            type: 'div',
            props: {
              style: { fontSize: '64px', fontWeight: 700, lineHeight: 1.1, maxWidth: '1000px' },
              children: name
            }
          },
          {
            type: 'div',
            props: {
              style: { fontSize: '28px', opacity: 0.85, maxWidth: '1000px', lineHeight: 1.3 },
              children: shop.description.trim().slice(0, 140) || `${shop.productCount} items`
            }
          },
          {
            type: 'div',
            props: {
              style: { display: 'flex', justifyContent: 'space-between', alignItems: 'center', fontSize: '24px', opacity: 0.7 },
              children: [
                { type: 'div', props: { children: `Prices in ${shop.currency.toUpperCase()}` } },
                { type: 'div', props: { children: 'Payvand' } }
              ]
            }
          }
        ]
      }
    },
    {
      width: 1200,
      height: 630,
      fonts: [
        { name: 'Noto Sans', data: regular, weight: 400, style: 'normal' },
        { name: 'Noto Sans', data: bold, weight: 700, style: 'normal' }
      ]
    }
  )

  const resvg = new Resvg(svg, { fitTo: { mode: 'width', value: 1200 } })
  const png = resvg.render().asPng()
  return png
}

export async function staticCardBytes(): Promise<Uint8Array> {
  const storage = useStorage('assets:server')
  const raw = await storage.getItemRaw('og-static.png', 'buffer' as never)
  if (!raw) return new Uint8Array(0)
  const u8 = raw instanceof Uint8Array ? raw : (Buffer.isBuffer(raw) ? new Uint8Array(raw) : new Uint8Array(raw as ArrayBuffer))
  const txt = new TextDecoder().decode(u8)
  const m = txt.match(/base64ToUint8Array\("([^"]+)"\)/)
  if (m && m[1]) {
    const b64 = m[1].replace(/\s+/g, '')
    return Uint8Array.from(atob(b64), c => c.charCodeAt(0))
  }
  return u8
}
