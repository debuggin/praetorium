// The program itself on the invented harbour, in a browser without a window. Both programs have to be built before:
// `cargo build --example harbour --bin officina`.
import { spawn, type ChildProcess } from 'node:child_process'
import { readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer, type AddressInfo } from 'node:net'
import { join, resolve } from 'node:path'
import { chromium, type Browser, type Page } from 'playwright-core'

const target = resolve(import.meta.dirname, '../../target')
const end = process.platform === 'win32' ? '.exe' : ''

const freePort = () =>
  new Promise<number>((done) => {
    const server = createServer().listen(0, '127.0.0.1', () => {
      const { port } = server.address() as AddressInfo
      server.close(() => done(port))
    })
  })

/** Starts a program and waits until it has said something. */
function start(program: string, words: string[], says: string, env = {}) {
  const child = spawn(program, words, { env: { ...process.env, ...env } })
  return new Promise<ChildProcess>((done, failed) => {
    let said = ''
    const hear = (part: Buffer) => (said += part).includes(says) && done(child)
    child.stdout.on('data', hear)
    child.stderr.on('data', hear)
    child.on('error', failed)
    child.on('exit', (code) => failed(new Error(`${program} ended with ${code}: ${said}`)))
  })
}

export type Officina = { url: string; browser: Browser; open: (address: string) => Promise<Page>; stop: () => Promise<void> }

export async function officina(): Promise<Officina> {
  const folder = join(target, `browser-${process.pid}`)
  const running: ChildProcess[] = []
  let browser: Browser | null = null
  const stop = async () => {
    await browser?.close()
    await Promise.all(running.reverse().map((child) => new Promise((gone) => (child.once('exit', gone), child.kill()))))
    rmSync(folder, { recursive: true, force: true, maxRetries: 10 })
  }
  try {
    running.push(await start(join(target, `debug/examples/harbour${end}`), [folder], 'Ctrl+C'))
    const data = join(folder, 'data')
    const settings = join(data, 'settings.toml')
    const port = await freePort()
    writeFileSync(settings, readFileSync(settings, 'utf8').replace(/^port = .*/m, `port = ${port}`))
    running.push(await start(join(target, `debug/officina${end}`), [], 'Ctrl+C', { OFFICINA_DATA: data }))
    browser = await chromium.launch({ channel: 'chrome', headless: true })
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
