import type { ConsoleMessage, Page } from '@playwright/test'

const NOTHING_PRESSED = 'nothing is pressed'
const ANSWERED = 'answered '

export const tellsWithoutLooking = (page: Page): Promise<unknown> =>
  page.addInitScript(
    ([idle, answered]) => {
      if (window === top) {
        setInterval(() => navigator.userActivation?.isActive === true || console.debug(idle), 100)
        return
      }
      const told = new MutationObserver((changes) => {
        const output = changes.map(({ target }) => target).findLast((target) => target instanceof HTMLOutputElement)
        if (output) console.debug(`${answered}${output.textContent}`)
      })
      told.observe(document, { childList: true, subtree: true })
    },
    [NOTHING_PRESSED, ANSWERED] as const,
  )

const isIdle = (message: ConsoleMessage): boolean => message.text() === NOTHING_PRESSED

export async function clickIsOver(page: Page): Promise<void> {
  for (const _ of ['one that was on its way', 'one that is new']) await page.waitForEvent('console', isIdle)
}

export async function nextAnswer(page: Page): Promise<string> {
  const message = await page.waitForEvent('console', (one) => one.text().startsWith(ANSWERED) && one.text() !== ANSWERED)
  return message.text().slice(ANSWERED.length)
}
