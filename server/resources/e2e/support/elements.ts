import { resolve } from 'node:path'
import { expect, type Locator, type Page } from '@playwright/test'

export const SHOTS = resolve(import.meta.dirname, '../../../../artifacts/ui/elements')
export const DRAWN: Record<string, string> = { pages: '[role=treeitem][aria-current=page]', rows: '[data-slot=item]', facts: '[data-slot=section]', tabs: '[role=tab]', table: 'tbody tr[data-row]', timeline: '[role=treegrid] [role=row]', calendar: '[data-occ]', week: '[data-occ]', 'week-24': '[data-occ]', hidden: '[data-slot=item]', block: '[data-app-block]', rail: '[role=checkbox]', form: '.ProseMirror', beside: '[data-occ]', year: '[data-slot=year]', paper: '[data-occ]' }

export async function open(page: Page, name: string, width: number, theme = 'light') {
  await page.setViewportSize({ width, height: 900 })
  await page.goto(`/elements.html?case=${name}&theme=${theme}`)
  await expect(page.locator(DRAWN[name] ?? 'main').first()).toBeVisible()
}

export const box = async (locator: Locator) => {
  const found = await locator.boundingBox()
  if (!found) throw new Error('not on screen')
  return found
}
