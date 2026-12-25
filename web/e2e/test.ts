import { spawn, type ChildProcess } from 'node:child_process'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test as base, expect, request, type APIRequestContext } from '@playwright/test'
import type { CreatedToken } from '../src/api/types'
import { root } from './paths'

export { expect }

export const account = { username: 'demo', password: 'demo demo demo' }

/** An AI with a token, which calls the same tools as over MCP. */
export class Agent {
  constructor(private readonly api: APIRequestContext) {}

  async call(tool: string, input: object): Promise<string> {
    const response = await this.api.post(`/api/v1/tools/${tool}`, { data: input })
    const text = await response.text()
    expect(response.ok(), `${tool}: ${text}`).toBe(true)
    return text
  }
}

/** One running Avarx with its own data, and a signed-in way to talk to it. */
export class Avarx {
  constructor(
    readonly url: string,
    readonly api: APIRequestContext,
  ) {}

  async post<T>(path: string, data: object): Promise<T> {
    const response = await this.api.post(`/api${path}`, { data })
    expect(response.ok(), await response.text()).toBe(true)
    return (response.status() === 204 ? undefined : await response.json()) as T
  }

  async agent(name = 'Claude'): Promise<Agent> {
    const { secret } = await this.post<CreatedToken>('/account/tokens', {
      name,
      access: 'write',
      sensitive: false,
    })
    const extraHTTPHeaders = { authorization: `Bearer ${secret}` }
    return new Agent(await request.newContext({ baseURL: this.url, extraHTTPHeaders }))
  }
}

async function startServer(data: string) {
  const child: ChildProcess = spawn(`${root}target/debug/avarx`, [], {
    // Outside the repository, so that its .env is never read.
    cwd: data,
    env: {
      PATH: process.env.PATH,
      TZ: 'UTC',
      NO_COLOR: '1',
      AVARX_BIND: '127.0.0.1:0',
      AVARX_DATA_DIR: data,
      AVARX_SETUP_CODE: 'TEST-CODE',
    },
    stdio: ['ignore', 'pipe', 'pipe'],
  })
  let log = ''
  const url = await new Promise<string>((resolve, reject) => {
    const read = (chunk: Buffer) => {
      log += chunk.toString()
      const address = /address=(\S+)/.exec(log)?.[1]
      if (address) resolve(`http://${address}`)
    }
    child.stdout?.on('data', read)
    child.stderr?.on('data', read)
    child.once('exit', (code) => reject(new Error(`Avarx stopped with ${code}:\n${log}`)))
  })
  const stop = () =>
    new Promise<void>((resolve) => {
      child.removeAllListeners('exit')
      child.once('exit', () => resolve())
      child.kill('SIGTERM')
      // Event streams of open pages keep a server from ending by itself.
      setTimeout(() => child.kill('SIGKILL'), 500).unref()
    })
  return { url, stop }
}

type Fixtures = {
  avarx: Avarx
  /** Fails the test on errors and warnings in the browser's console. */
  quietConsole: void
}

/** Every test gets a fresh server with its own data. */
export const test = base.extend<Fixtures>({
  // Playwright reads from the pattern which fixtures this one needs.
  // eslint-disable-next-line no-empty-pattern
  avarx: async ({}, use) => {
    const data = mkdtempSync(join(tmpdir(), 'avarx-e2e-'))
    const { url, stop } = await startServer(data)
    const api = await request.newContext({ baseURL: url })
    const avarx = new Avarx(url, api)
    await avarx.post('/setup', { code: 'TEST-CODE', ...account })
    await use(avarx)
    await api.dispose()
    await stop()
    rmSync(data, { recursive: true, force: true })
  },
  baseURL: async ({ avarx }, use) => use(avarx.url),
  storageState: async ({ avarx }, use) => use(await avarx.api.storageState()),
  quietConsole: [
    async ({ page }, use, info) => {
      const problems: string[] = []
      page.on('pageerror', (error) => problems.push(error.message))
      page.on('console', (message) => {
        if (!['error', 'warning'].includes(message.type())) return
        const { pathname } = new URL(message.location().url || 'http://-/')
        problems.push(message.text() + (pathname === '/' ? '' : ` (${pathname})`))
      })
      await use()
      // A test that provokes a refused request says so.
      const expected = info.annotations
        .filter(({ type }) => type === 'console')
        .map(({ description }) => description)
      const unexpected = problems
        .filter((problem) => !expected.some((part) => problem.includes(part ?? '')))
        .map((problem) => problem.split('\n').slice(0, 2).join(' '))
      expect([...new Set(unexpected)]).toEqual([])
    },
    { auto: true },
  ],
})

/** Marks a console message that belongs to what the test is about. */
export const expectConsole = (text: string) =>
  test.info().annotations.push({ type: 'console', description: text })
