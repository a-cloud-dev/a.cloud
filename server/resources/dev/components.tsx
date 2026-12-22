import '../css/app.css'
import { createRoot } from 'react-dom/client'
import { setLocale } from '@/i18n'
import { SharedComponents } from './SharedComponents'

const params = new URLSearchParams(window.location.search)
const isGerman = params.get('lang') === 'de'
document.documentElement.dataset.theme = params.get('theme') === 'dark' ? 'dark' : 'light'
document.documentElement.lang = isGerman ? 'de' : 'en'
setLocale(isGerman ? 'de' : 'en')
const root = document.getElementById('app')
if (root) createRoot(root).render(<SharedComponents isGerman={isGerman} />)
