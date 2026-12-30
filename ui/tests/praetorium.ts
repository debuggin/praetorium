// The server on the invented harbour, in a browser without a window. Build with `cargo build --example harbour`.
import { spawn, type ChildProcess } from 'node:child_process'
import { rmSync } from 'node:fs'
import { createServer, type AddressInfo } from 'node:net'
import { join, resolve } from 'node:path'
import { chromium, type Browser, type Frame, type Locator, type Page } from 'playwright-core'

const target = resolve(import.meta.dirname, '../../target')
const end = process.platform === 'win32' ? '.exe' : ''

/** The last scroll can come after the finger lifts. Listen before the stroke so an immediate stop counts too. */
export async function scroll(view: Page | Frame, list: Locator, stroke: () => Promise<unknown>) {
  const motion = await list.evaluateHandle((one) => {
    const motion = { ended: false }
    one.addEventListener('scrollend', () => (motion.ended = true), { once: true })
    return motion
  })
  await stroke()
  await view.waitForFunction((motion) => motion.ended, motion)
}

const freePort = () =>
  new Promise<number>((done) => {
    const server = createServer().listen(0, '127.0.0.1', () => {
      const { port } = server.address() as AddressInfo
      server.close(() => done(port))
    })
  })

/** Starts a program and waits until it has said something. */
function start(program: string, words: string[], says: string, env = {}) {
  const child = spawn(program, words, { windowsHide: true, env: { ...process.env, ...env } })
  return new Promise<ChildProcess>((done, failed) => {
    let said = ''
    const hear = (part: Buffer) => (said += part).includes(says) && done(child)
    child.stdout.on('data', hear)
    child.stderr.on('data', hear)
    child.on('error', failed)
    child.on('exit', (code) => failed(new Error(`${program} ended with ${code}: ${said}`)))
  })
}

export type Praetorium = { url: string; browser: Browser; open: (address: string) => Promise<Page>; stop: () => Promise<void> }

/** With `plugins` it has those of a folder, and the settings for them that are given for its port. */
export async function praetorium(plugins?: (port: number) => string): Promise<Praetorium> {
  const folder = join(target, `browser-${process.pid}`)
  let running: ChildProcess | undefined
  let browser: Browser | null = null
  const stop = async () => {
    await browser?.close()
    const child = running
    if (child && child.exitCode === null) await new Promise((gone) => (child.once('exit', gone), child.kill()))
    rmSync(folder, { recursive: true, force: true, maxRetries: 10 })
  }
  try {
    const port = await freePort()
    running = await start(join(target, `debug/examples/harbour${end}`), [folder, String(port)], 'Ctrl+C', plugins && { HARBOUR_PLUGINS: plugins(port) })
    // Another Chromium by its path, as for the older one that a program has within it.
    const { PRAETORIUM_BROWSER: executablePath } = process.env
    browser = await chromium.launch({ ...(executablePath ? { executablePath } : { channel: 'chrome' }), headless: true })
    const url = `http://127.0.0.1:${port}/`
    const context = await browser.newContext({ viewport: { width: 1900, height: 1100 }, permissions: ['clipboard-read', 'clipboard-write'] })
    const open = async (address: string) => {
      const page = await context.newPage()
      await page.goto(url + address)
      await page.locator('main .place > *').first().waitFor()
      await page.waitForTimeout(600)
      return page
    }
    return { url, browser, open, stop }
  } catch (e) {
    await stop()
    throw e
  }
}
