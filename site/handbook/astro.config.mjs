import { readFileSync } from 'node:fs'
import { defineConfig } from 'astro/config'
import starlight from '@astrojs/starlight'

const { base, address, parts } = JSON.parse(readFileSync(new URL('../../target/handbook.json', import.meta.url), 'utf8'))
const docs = base + 'docs/'

export default defineConfig({
  site: address,
  base: docs,
  trailingSlash: 'always',
  outDir: '../../target/site' + docs,
  integrations: [
    starlight({
      title: 'a.cloud Docs',
      disable404Route: true,
      logo: { src: '../assets/logo.svg' },
      favicon: 'logo.svg',
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/a-cloud-dev/a.cloud' }],
      customCss: ['./src/style.css'],
      components: { Search: './src/components/Search.astro' },
      sidebar: [
        { label: 'Overview', link: '/' },
        ...parts.map(part => ({
          label: part.title,
          collapsed: true,
          items: part.groups.map(group => ({
            label: group.title,
            collapsed: group.is_folded,
            items: group.pages.map(page => ({ label: page.title, link: page.url.slice(docs.length) })),
          })),
        })),
      ],
    }),
  ],
})
