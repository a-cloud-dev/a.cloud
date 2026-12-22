export type PersonHit = { id: number; name: string }

export type PageHit = { id: string; href: string; title: string; emoji: string; detail: string }

export type FileHit = { id: string; name: string; mime: string; href: string; place: string }

export type IssueHit = { id: string; key: string; title: string; resolved: boolean; href: string; project: string }

type Search<Hit> = (query: string) => Promise<readonly Hit[]>

export type RichSources = { people: Search<PersonHit>; pages: Search<PageHit>; files: Search<FileHit>; issues: Search<IssueHit> }
