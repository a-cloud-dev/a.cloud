import type { Page } from '@playwright/test'

const skipsButtons = (page: Page) => process.platform === 'darwin' && page.context().browser()?.browserType().name() === 'webkit'

export const nextStop = (page: Page) => page.keyboard.press(skipsButtons(page) ? 'Alt+Tab' : 'Tab')

export const stopBefore = (page: Page) => page.keyboard.press(skipsButtons(page) ? 'Alt+Shift+Tab' : 'Shift+Tab')
