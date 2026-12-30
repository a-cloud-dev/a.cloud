import { existsSync } from 'node:fs'
import { join, resolve } from 'node:path'
import type { Page } from '@playwright/test'
import { install, openShelf, type Shelf } from './shelf'

const TARGET = process.env.CARGO_TARGET_DIR ?? resolve(import.meta.dirname, '../../../../target')
const PROBE_PACKAGE = process.env.ACLOUD_PAGE_PACKAGE ?? join(TARGET, 'page-probe/plugin/target/acloud/page-probe-0.1.0.acpkg')

const EDITIONS_PAGE = resolve(import.meta.dirname, '../../../public/build/plugin-fixtures/editions.js')

const builtPair = (name: string): string => join(TARGET, `page-probe/${name}/target/acloud/${name}-0.1.0.acpkg`)

const requireBuilt = (file: string, script: string): void => {
  if (!existsSync(file)) throw new Error(`${file} is missing: pnpm ${script}`)
}

export async function openEditions(title: string): Promise<Shelf> {
  requireBuilt(PROBE_PACKAGE, 'build:probe')
  requireBuilt(EDITIONS_PAGE, 'build:plugins')
  const shelf = await openShelf(title, 'component_http::surface::writes', { ACLOUD_PAGE_PACKAGE: PROBE_PACKAGE, ACLOUD_PAGE_BUNDLE: EDITIONS_PAGE })
  shelf.turnTo('0.1.0')
  return shelf
}

export async function openProbeShelf(): Promise<Shelf> {
  requireBuilt(PROBE_PACKAGE, 'build:probe')
  return openShelf('Page fixtures', 'component_http::pages::writes', { ACLOUD_PAGE_PACKAGE: PROBE_PACKAGE })
}

export async function installProbe(page: Page, shelf: Shelf): Promise<void> {
  await shelf.add(page)
  await shelf.trust(page)
  await install(page, 'page-probe')
}

export async function openPairShelf(): Promise<Shelf> {
  const letters = builtPair('letters')
  const planner = builtPair('planner')
  requireBuilt(letters, 'build:probe')
  requireBuilt(planner, 'build:probe')
  return openShelf('Two apps', 'component_http::pages::puts_the_two_apps', { ACLOUD_LETTERS_PACKAGE: letters, ACLOUD_PLANNER_PACKAGE: planner })
}
