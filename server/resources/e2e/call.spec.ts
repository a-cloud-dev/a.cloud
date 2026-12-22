import { expect, test, type Browser, type BrowserContextOptions, type Locator, type Page } from '@playwright/test'

const executablePath = process.env.E2E_CHROMIUM

test.skip(process.env.E2E_REAL !== '1' || !process.env.LIVEKIT_URL, 'needs the real server and a LiveKit server in LIVEKIT_URL')
test.use({
  locale: 'en-US',
  launchOptions: {
    ...(executablePath ? { executablePath } : {}),
    args: ['--no-sandbox', '--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream', '--autoplay-policy=no-user-gesture-required'],
  },
})

const PASSWORD = 'another-long-password'
const unique = (label: string) => `${label}${Date.now().toString(36)}${Math.floor(Math.random() * 1000)}`

async function shoot(page: Page, name: string): Promise<void> {
  if (process.env.E2E_SHOTS) await page.screenshot({ path: `${process.env.E2E_SHOTS}/${name}.png` })
}

async function xsrf(page: Page): Promise<string> {
  const cookie = (await page.context().cookies()).find((entry) => entry.name === 'XSRF-TOKEN')
  if (!cookie) throw new Error('no XSRF cookie')
  return decodeURIComponent(cookie.value)
}

async function stranger(page: Page, browser: Browser, options: BrowserContextOptions = {}): Promise<Page> {
  const context = await browser.newContext({ baseURL: new URL(page.url()).origin, locale: 'en-US', viewport: { width: 1440, height: 900 }, storageState: { cookies: [], origins: [] }, ...options })
  return context.newPage()
}

async function plays(video: Locator): Promise<void> {
  await expect(video).toBeVisible()
  const time = () => video.evaluate((element) => (element instanceof HTMLVideoElement && element.videoWidth > 0 ? element.currentTime : 0))
  await expect.poll(time).toBeGreaterThan(0)
  const before = await time()
  await expect.poll(time).toBeGreaterThan(before)
}

async function startMeeting(page: Page): Promise<void> {
  await page.goto('/meet')
  await page.getByRole('main').getByRole('button', { name: 'New meeting' }).click()
  await expect(page).toHaveURL(/\/meet\/[a-z]+-[a-z]+-[a-z]+/)
}

async function admitGuest(host: Page, guest: Page, name: string): Promise<void> {
  await guest.goto(host.url())
  await guest.getByRole('textbox').fill(name)
  await guest.locator('button[type=submit]').click()
  await expect(host.getByText(`${name} wants to join`)).toBeVisible()
  await host.getByRole('button', { name: 'Admit' }).click()
}

test('two people join a call, mute, present, write to each other and leave', async ({ page, browser }) => {
  await startMeeting(page)
  await plays(page.getByLabel('You', { exact: true }))
  await expect(page.getByRole('button', { name: 'Microphone', exact: true })).toBeVisible()
  await shoot(page, 'lobby')
  await page.getByRole('button', { name: 'Join now' }).click()
  await expect(page.getByRole('button', { name: 'Turn off microphone' })).toBeVisible()

  const guest = await stranger(page, browser)
  await admitGuest(page, guest, 'Grace Guest')
  await guest.getByRole('button', { name: 'Join now' }).click()
  await plays(page.locator('video[aria-label="Grace Guest"]'))
  await plays(guest.locator('video[aria-label="Ada Admin"]'))
  await shoot(page, 'call')

  await guest.getByRole('button', { name: 'Turn off microphone' }).click()
  await expect(guest.getByRole('button', { name: 'Turn on microphone' })).toBeVisible()
  await page.keyboard.press('p')
  const person = page.getByRole('complementary', { name: 'People' }).getByRole('listitem').filter({ hasText: 'Grace Guest' })
  await expect(person.locator('.text-destructive')).toBeVisible()
  await guest.keyboard.press('m')
  await expect(person.locator('.text-destructive')).toHaveCount(0)

  await guest.getByRole('button', { name: 'Raise hand' }).click()
  await expect(page.getByRole('img', { name: 'Hand raised' })).toBeVisible()
  await shoot(page, 'people')
  await guest.getByRole('button', { name: 'Lower hand' }).click()
  await expect(page.getByRole('img', { name: 'Hand raised' })).toHaveCount(0)

  await guest.getByRole('button', { name: 'Present now' }).click()
  await plays(page.locator('video[aria-label="Grace Guest is presenting"]'))

  await guest.getByRole('button', { name: 'Chat', exact: true }).click()
  await guest.getByRole('textbox', { name: 'Send a message' }).fill('Agenda: https://example.com/agenda')
  await guest.keyboard.press('Enter')
  const chatButton = page.getByRole('button', { name: /^Chat/ })
  await expect(chatButton.locator('..').getByText('1', { exact: true })).toBeVisible()
  await chatButton.click()
  const chat = page.getByRole('complementary', { name: 'Chat' })
  await expect(chat.getByRole('link', { name: 'https://example.com/agenda' })).toBeVisible()
  await chat.getByRole('textbox', { name: 'Send a message' }).fill('Thank you')
  await chat.getByRole('button', { name: 'Send message' }).click()
  await expect(guest.getByRole('complementary', { name: 'Chat' }).getByText('Thank you')).toBeVisible()
  await shoot(page, 'presenting-chat')
  const allowed = chat.getByRole('switch', { name: 'Participants can send messages' })
  await allowed.click()
  await expect(allowed).not.toBeChecked()

  await guest.getByRole('button', { name: 'Stop presenting' }).click()
  await expect(page.locator('video[aria-label="Grace Guest is presenting"]')).toHaveCount(0)
  await guest.getByRole('button', { name: 'Leave call' }).click()
  await expect(guest.getByRole('heading', { name: 'You left the meeting' })).toBeVisible()
  await expect(page.locator('video[aria-label="Grace Guest"]')).toHaveCount(0)
  await guest.getByRole('button', { name: 'Rejoin' }).click()
  await expect(guest.getByRole('button', { name: 'Join now' })).toBeVisible()
  await page.getByRole('button', { name: 'Leave call' }).click()
  await page.getByRole('button', { name: 'Back to Meet' }).click()
  await expect(page.getByRole('heading', { name: 'Video calls for everyone' })).toBeVisible()
  await guest.context().close()
})

test('microphone, camera and reactions chosen in the lobby and in the settings reach the call', async ({ page, browser }) => {
  await startMeeting(page)
  await page.getByRole('button', { name: 'Turn off camera' }).click()
  await expect(page.getByText('Camera is off')).toBeVisible()
  await page.getByRole('button', { name: 'Join now' }).click()
  await expect(page.getByRole('button', { name: 'Turn on camera' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Turn off microphone' })).toBeVisible()
  const guest = await stranger(page, browser)
  await admitGuest(page, guest, 'Grace Guest')
  await guest.getByRole('button', { name: 'Join now' }).click()
  await plays(page.locator('video[aria-label="Grace Guest"]'))
  await expect(guest.locator('video[aria-label="Ada Admin"]')).toHaveCount(0)
  await page.keyboard.press('v')
  await plays(guest.locator('video[aria-label="Ada Admin"]'))
  await guest.getByRole('button', { name: 'Send a reaction' }).click()
  await guest.getByRole('button', { name: '🎉' }).click()
  await expect(page.getByText('🎉')).toBeVisible()
  await page.getByRole('button', { name: 'Settings' }).click()
  const dialog = page.getByRole('dialog', { name: 'Audio and video settings' })
  const microphone = dialog.getByRole('button', { name: 'Microphone', exact: true })
  await microphone.click()
  await page.getByRole('menu').getByRole('menuitem').last().click()
  await expect(microphone).not.toHaveText('Default')
  await shoot(page, 'settings')
  await dialog.getByRole('button', { name: 'Done' }).click()
  await expect(page.getByRole('button', { name: 'Turn off microphone' })).toBeVisible()
  await guest.context().close()
})

test('a call fits a phone and speaks German', async ({ page, browser }) => {
  await startMeeting(page)
  await page.getByRole('button', { name: 'Join now' }).click()
  const guest = await stranger(page, browser, { locale: 'de-DE', viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, colorScheme: 'light' })
  await admitGuest(page, guest, 'Grete Gast')
  await expect(guest.getByRole('button', { name: 'Mikrofon ausschalten' })).toBeVisible()
  await shoot(guest, 'phone-lobby')
  await guest.getByRole('main').getByRole('button', { name: /teilnehmen/i }).click()
  await plays(guest.locator('video[aria-label="Ada Admin"]'))
  await shoot(guest, 'phone-call')
  expect(await guest.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true)
  for (const button of await guest.locator('footer').getByRole('button').all()) await expect(button).toBeInViewport({ ratio: 1 })
  await guest.context().close()
})

test('two members call each other from a chat room', async ({ page, browser }) => {
  const login = unique('cal').toLowerCase()
  await page.goto('/admin/users')
  await page.getByRole('button', { name: 'Add user' }).click()
  const create = page.getByRole('dialog', { name: 'Add user' })
  await create.getByLabel('Full name').fill(`Bea ${login}`)
  await create.getByLabel('Username').fill(login)
  await create.getByLabel('Password').fill(PASSWORD)
  await create.getByRole('button', { name: 'Create user' }).click()
  await expect(page.getByText(`Bea ${login}`).first()).toBeVisible()
  const headers = { Accept: 'application/json', 'X-XSRF-TOKEN': await xsrf(page) }
  const made = await page.request.post('/chat/rooms', { data: { name: `Room ${login}`, members: [login] }, headers, maxRedirects: 0 })
  const room = made.headers()['location']
  if (!room) throw new Error(`no room: ${made.status()}`)

  const other = await stranger(page, browser)
  await other.goto('/login')
  await other.getByLabel('Username or email').fill(login)
  await other.getByLabel('Password', { exact: true }).fill(PASSWORD)
  await other.getByRole('button', { name: 'Sign in', exact: true }).click()
  await other.waitForURL((url) => !url.pathname.includes('/login'))
  await other.goto(room)
  await other.getByRole('button', { name: 'Join', exact: true }).click()
  await expect(other.getByRole('textbox', { name: 'Message' })).toBeVisible()

  await page.goto('/files')
  await page.getByRole('button', { name: 'Apps' }).click()
  await page.getByRole('dialog', { name: 'Apps' }).getByRole('link', { name: 'Chat', exact: true }).click()
  await page.getByRole('link', { name: new RegExp(`Room ${login}`) }).first().click()
  await page.getByRole('button', { name: 'Video call', exact: true }).click()
  await expect(page.getByRole('button', { name: 'Mute' })).toBeVisible()
  await other.getByRole('button', { name: 'A call is running — join' }).click()
  await plays(page.locator(`video[aria-label="Bea ${login}"]`))
  await plays(other.locator('video[aria-label="Ada Admin"]'))
  await shoot(page, 'chat-call')
  await other.getByRole('button', { name: 'Mute' }).click()
  await expect(other.getByRole('button', { name: 'Unmute' })).toBeVisible()
  await other.getByRole('button', { name: 'Share screen' }).click()
  await plays(page.locator(`video[aria-label="Bea ${login} is presenting"]`))
  await other.getByRole('button', { name: 'Leave call' }).click()
  await expect(other.getByRole('button', { name: 'Video call', exact: true })).toBeEnabled()
  await expect(page.locator(`video[aria-label="Bea ${login}"]`)).toHaveCount(0)
  await page.getByRole('button', { name: 'Leave call' }).click()
  await expect(page.getByRole('textbox', { name: 'Message' })).toBeVisible()
  await other.context().close()
})
