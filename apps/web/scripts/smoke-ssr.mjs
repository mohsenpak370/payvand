#!/usr/bin/env node
// Smoke check for the production build's server rendering: starts the built
// Nitro server and fetches /r/{id} and /s/{id}, failing unless each answers
// 200 with its page markup. A module that fails to resolve during SSR answers
// 500 here, which is how the @noble/hashes split broke /r and /s in production.
//
//   pnpm build && pnpm smoke:ssr
//
// Exits 0 on success, 1 on any failure.

import { spawn } from 'node:child_process'
import { existsSync } from 'node:fs'
import { createServer } from 'node:net'
import { fileURLToPath } from 'node:url'

const serverEntry = fileURLToPath(new URL('../.output/server/index.mjs', import.meta.url))

function freePort() {
  return new Promise((resolve, reject) => {
    const server = createServer()
    server.once('error', reject)
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address()
      server.close(() => resolve(port))
    })
  })
}

function sleep(ms) {
  return new Promise(resolve => setTimeout(resolve, ms))
}

async function waitForServer(url, child, output) {
  const deadline = Date.now() + 30_000
  while (Date.now() < deadline) {
    if (child.exitCode !== null) {
      throw new Error(`server exited early (${child.exitCode})\n${output()}`)
    }
    try {
      const res = await fetch(url)
      await res.text()
      return
    } catch {
      await sleep(250)
    }
  }
  throw new Error(`server did not start in 30s\n${output()}`)
}

async function checkPage(base, path, marker, name) {
  const res = await fetch(`${base}${path}`)
  const html = await res.text()
  if (res.status !== 200) {
    throw new Error(`${name}: HTTP ${res.status} for ${path}`)
  }
  if (!marker.test(html)) {
    throw new Error(`${name}: ${path} answered 200 but did not render its markup`)
  }
  console.log(`smoke: OK — ${name} ${path} rendered (200)`)
}

async function main() {
  if (!existsSync(serverEntry)) {
    throw new Error(`built server not found at ${serverEntry}; run pnpm build first`)
  }

  const port = await freePort()
  const base = `http://127.0.0.1:${port}`
  let logs = ''
  const child = spawn(process.execPath, [serverEntry], {
    env: { ...process.env, PORT: String(port), HOST: '127.0.0.1' },
    stdio: ['ignore', 'pipe', 'pipe']
  })
  const collect = (chunk) => {
    logs += chunk
  }
  child.stdout.on('data', collect)
  child.stderr.on('data', collect)

  try {
    await waitForServer(base, child, () => logs)
    await checkPage(base, '/r/smoke-check', /data-reusable-state="loading"/, 'reusable code page')
    await checkPage(base, '/s/smoke-check', /data-shop-state="(?:loading|failure|menu)"/, 'shop page')
  } finally {
    if (child.exitCode === null) {
      child.kill()
      await new Promise(resolve => child.once('exit', resolve))
    }
  }
}

main().catch((err) => {
  console.error('smoke: FAIL —', err && err.message ? err.message : err)
  process.exit(1)
})
