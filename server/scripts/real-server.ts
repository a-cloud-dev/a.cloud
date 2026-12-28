import { spawn, spawnSync, type ChildProcess } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, rmSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const ROOT = resolve(import.meta.dirname, '..')
const TARGET = process.env.CARGO_TARGET_DIR ?? resolve(ROOT, '../target')
const BINARY = process.env.ACLOUD_BIN ?? join(TARGET, 'debug/acloud')
const POSTGRES = process.env.DATABASE_URL ?? 'postgres://acloud@127.0.0.1:5499/postgres'
const READY_WITHIN_MS = 60_000
const ASK_EVERY_MS = 100

type Instance = { url: string; stop: () => Promise<void> }
export type RealServer = Instance & { databaseUrl: string; beside: () => Promise<Instance> }

export function sql(databaseUrl: string, statement: string): string {
  const result = spawnSync('psql', [databaseUrl, '-v', 'ON_ERROR_STOP=1', '-qAt'], { input: statement, encoding: 'utf8' })
  if (result.status !== 0) throw new Error(`psql: ${result.error?.message ?? result.stderr}`)
  return result.stdout.trim()
}

function databaseNamed(name: string): string {
  const url = new URL(POSTGRES)
  url.pathname = `/${name}`
  return url.href
}

async function freePort(): Promise<number> {
  const probe = createServer()
  await new Promise<void>((ready) => probe.listen(0, '127.0.0.1', ready))
  const address = probe.address()
  await new Promise((closed) => probe.close(closed))
  if (address === null || typeof address === 'string') throw new Error('no free port')
  return address.port
}

function prepareDirectory(): string {
  const work = mkdtempSync(join(tmpdir(), 'acloud-e2e-'))
  mkdirSync(join(work, 'data'))
  cpSync(join(ROOT, 'public'), join(work, 'public'), { recursive: true })
  cpSync(join(ROOT, 'resources', 'views'), join(work, 'resources', 'views'), { recursive: true })
  return work
}

function environment(work: string, databaseUrl: string, port: number): NodeJS.ProcessEnv {
<<<<<<< HEAD
  return { ...process.env, DATABASE_URL: databaseUrl, DATA_DIR: join(work, 'data'), APP_URL: `http://localhost:${port}`, READ_APP_STORE: 'false', SERVER_HOST: '127.0.0.1', SERVER_PORT: String(port) }
=======
  return { ...process.env, DATABASE_URL: databaseUrl, DATA_DIR: join(work, 'data'), APP_URL: `http://localhost:${port}`, SERVER_HOST: '127.0.0.1', SERVER_PORT: String(port), READ_APP_STORE: 'false' }
>>>>>>> origin/main
}

async function untilReady(url: string, child: ChildProcess, log: string): Promise<void> {
  const deadline = Date.now() + READY_WITHIN_MS
  while (Date.now() < deadline && child.exitCode === null) {
    const answer = await fetch(`${url}/up`).catch(() => null)
    if (answer?.ok) return
    await new Promise((resume) => setTimeout(resume, ASK_EVERY_MS))
  }
  child.kill('SIGKILL')
  throw new Error(`the server did not start: ${readFileSync(log, 'utf8')}`)
}

async function ended(child: ChildProcess): Promise<void> {
  if (child.exitCode !== null || child.signalCode !== null) return
  const exit = new Promise<void>((done) => child.once('exit', () => done()))
  child.kill('SIGTERM')
  const impatient = setTimeout(() => child.kill('SIGKILL'), 10_000)
  await exit
  clearTimeout(impatient)
}

async function startInstance(work: string, databaseUrl: string, port: number, logs: string): Promise<Instance> {
  const url = `http://localhost:${port}`
  mkdirSync(logs, { recursive: true })
  const log = join(logs, `server-${port}.log`)
  const output = openSync(log, 'w')
  const child = spawn(BINARY, ['serve'], { cwd: work, env: environment(work, databaseUrl, port), stdio: ['ignore', output, output] })
  const abandon = () => child.kill('SIGKILL')
  process.once('exit', abandon)
  await untilReady(url, child, log)
  return {
    url,
    stop: async () => {
      await ended(child)
      process.off('exit', abandon)
    },
  }
}

export async function startServer(logs: string): Promise<RealServer> {
  if (!existsSync(BINARY)) throw new Error(`no server program at ${BINARY}: cargo build -p acloud -p acloud-render -p acloud-extract`)
  if (!existsSync(join(ROOT, 'public/build/manifest.json'))) throw new Error('no frontend in public/build: pnpm build')
  const port = await freePort()
  const database = `browser_suite_${port}`
  const databaseUrl = databaseNamed(database)
  const drop = () => sql(POSTGRES, `DROP DATABASE IF EXISTS ${database} WITH (FORCE)`)
  drop()
  sql(POSTGRES, `CREATE DATABASE ${database}`)
  const work = prepareDirectory()
  const clear = () => {
    drop()
    rmSync(work, { recursive: true, force: true })
  }
  try {
    const migrated = spawnSync(BINARY, ['migrate', '--force'], { cwd: work, env: environment(work, databaseUrl, port), encoding: 'utf8' })
    if (migrated.status !== 0) throw new Error(`migrate failed: ${migrated.stdout}${migrated.stderr}`)
    const first = await startInstance(work, databaseUrl, port, logs)
    return {
      url: first.url,
      databaseUrl,
      beside: async () => startInstance(work, databaseUrl, await freePort(), logs),
      stop: async () => {
        await first.stop()
        clear()
      },
    }
  } catch (failure) {
    clear()
    throw failure
  }
}

if (import.meta.main) {
  const server = await startServer(tmpdir())
  console.log(`${server.url} on ${server.databaseUrl}`)
  for (const signal of ['SIGINT', 'SIGTERM'] as const) process.once(signal, () => void server.stop().then(() => process.exit(0)))
}
