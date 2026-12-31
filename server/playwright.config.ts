import { defineConfig, devices } from '@playwright/test'
import { GALLERY } from './resources/e2e/support/gallery.ts'

const viewport = { width: 1440, height: 900 }
const executable = (path: string | undefined, args: string[] = []) => (path ? { launchOptions: { executablePath: path, args } } : {})

export default defineConfig({
  testDir: 'resources/e2e',
  testMatch: process.env.MEASURE ? '*.measure.ts' : '*.spec.ts',
  fullyParallel: false,
  workers: 2,
  retries: process.env.CI ? 1 : 0,
  forbidOnly: process.env.CI !== undefined,
  reporter: [['list']],
  timeout: 120_000,
  expect: { timeout: 20_000 },
  use: { trace: 'retain-on-failure', locale: 'en-US', viewport },
  projects: [
    { name: 'chromium', use: { ...devices['Desktop Chrome'], viewport, ...executable(process.env.E2E_CHROMIUM, ['--no-sandbox']) } },
    { name: 'firefox', use: { ...devices['Desktop Firefox'], viewport, ...executable(process.env.E2E_FIREFOX) } },
    { name: 'webkit', use: { ...devices['Desktop Safari'], viewport } },
  ],
  webServer: {
    command: 'pnpm exec vite preview -c vite.gallery.config.ts',
    url: `${GALLERY}/gallery.html`,
    reuseExistingServer: false,
    timeout: 60_000,
  },
})
