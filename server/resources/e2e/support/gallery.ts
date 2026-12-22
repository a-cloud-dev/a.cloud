import { execFileSync, spawn, type ChildProcess } from 'node:child_process'
import { resolve } from 'node:path'
import { expect } from '@playwright/test'

const ROOT = resolve(import.meta.dirname, '../../..')

export const GALLERY = 'http://127.0.0.1:4041'

export async function startGallery(): Promise<ChildProcess> {
  execFileSync('pnpm', ['exec', 'vite', 'build', '-c', 'vite.gallery.config.ts'], { cwd: ROOT, stdio: 'ignore' })
  const preview = spawn(process.execPath, ['node_modules/vite/bin/vite.js', 'preview', '-c', 'vite.gallery.config.ts'], { cwd: ROOT, stdio: 'ignore' })
  await expect.poll(async () => (await fetch(`${GALLERY}/gallery.html`).catch(() => null))?.ok ?? false, { timeout: 30_000 }).toBe(true)
  return preview
}

export function stopGallery(preview: ChildProcess | null): void {
  preview?.kill()
}
