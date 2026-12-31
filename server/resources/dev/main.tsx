import '../css/app.css'
import { createRoot } from 'react-dom/client'
import { loadTexts, setLocale } from '@/i18n'
import { Showcase } from './Showcase'

const params = new URLSearchParams(window.location.search)
const dark = params.get('theme') === 'dark'
document.documentElement.dataset.theme = dark ? 'dark' : 'light'
const locale = params.get('lang') === 'de' ? 'de' : 'en'
setLocale(locale)
await loadTexts(['richtext'], locale)
const root = document.getElementById('app')
if (root) {
  createRoot(root).render(
    <Showcase touch={params.get('density') === 'touch'} />,
  )
}
