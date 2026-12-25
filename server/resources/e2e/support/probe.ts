import { existsSync } from 'node:fs'
import { join, resolve } from 'node:path'
import type { Page } from '@playwright/test'
import { install, openShelf, type Shelf } from './shelf'

const TARGET = process.env.CARGO_TARGET_DIR ?? resolve(import.meta.dirname, '../../../../target')
export const PROBE_PACKAGE = process.env.ACLOUD_PAGE_PACKAGE ?? join(TARGET, 'page-probe/plugin/target/acloud/page-probe-0.1.0.acpkg')

export async function openProbeShelf(): Promise<Shelf> {
  if (!existsSync(PROBE_PACKAGE)) throw new Error(`no plugin at ${PROBE_PACKAGE}: pnpm build:probe`)
  return openShelf('Page fixtures', 'component_http::pages::writes', { ACLOUD_PAGE_PACKAGE: PROBE_PACKAGE })
}

export async function installProbe(page: Page, shelf: Shelf): Promise<void> {
  await shelf.add(page)
  await shelf.trust(page)
  await install(page, 'page-probe')
}
