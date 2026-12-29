import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import ts from 'typescript'
import { cwd } from './lint.ts'

const EVERYTHING = '*'
const ENDINGS = ['', '.ts', '.tsx', '/index.ts', '/index.tsx']
const READING = ['resources', 'scripts', 'eslint']
const OWN = 'resources/js/'
const GENERATED = 'resources/js/types/api.ts'

type Use = { from: string; names: string[] }

const filesIn = (folder: string): string[] =>
  readdirSync(resolve(cwd, folder), { recursive: true, encoding: 'utf8' })
    .filter((name) => /\.tsx?$/.test(name))
    .map((name) => resolve(cwd, folder, name))

const textOf = (node: ts.Node | undefined): string | null => (node && ts.isStringLiteral(node) ? node.text : null)

const named = (elements: readonly (ts.ImportSpecifier | ts.ExportSpecifier)[]) => elements.map((one) => (one.propertyName ?? one.name).text)

function exportsOf(node: ts.Statement): string[] {
  if (ts.isExportDeclaration(node)) return node.exportClause && ts.isNamedExports(node.exportClause) ? node.exportClause.elements.map((one) => one.name.text) : []
  const kinds = ts.canHaveModifiers(node) ? (ts.getModifiers(node) ?? []).map((one) => one.kind) : []
  if (!kinds.includes(ts.SyntaxKind.ExportKeyword) || kinds.includes(ts.SyntaxKind.DefaultKeyword)) return []
  if (ts.isVariableStatement(node)) return node.declarationList.declarations.flatMap((one) => (ts.isIdentifier(one.name) ? [one.name.text] : []))
  const isNamed = ts.isFunctionDeclaration(node) || ts.isClassDeclaration(node) || ts.isTypeAliasDeclaration(node) || ts.isInterfaceDeclaration(node)
  return isNamed && node.name ? [node.name.text] : []
}

function importedBy(node: ts.ImportDeclaration): string[] {
  const bound = node.importClause?.namedBindings
  return bound ? (ts.isNamespaceImport(bound) ? [EVERYTHING] : named(bound.elements)) : []
}

function usesOf(file: ts.SourceFile): Use[] {
  const uses: Use[] = []
  const add = (from: string | null, names: string[]) => {
    if (from !== null) uses.push({ from, names })
  }
  const visit = (node: ts.Node): void => {
    if (ts.isImportDeclaration(node)) add(textOf(node.moduleSpecifier), importedBy(node))
    else if (ts.isExportDeclaration(node)) add(textOf(node.moduleSpecifier), node.exportClause && ts.isNamedExports(node.exportClause) ? named(node.exportClause.elements) : [EVERYTHING])
    else if (ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.ImportKeyword) add(textOf(node.arguments[0]), [EVERYTHING])
    else if (ts.isImportTypeNode(node) && ts.isLiteralTypeNode(node.argument)) add(textOf(node.argument.literal), [EVERYTHING])
    ts.forEachChild(node, visit)
  }
  visit(file)
  return uses
}

type Files = ReadonlyMap<string, ts.SourceFile>

const readFiles = (folders: readonly string[]): Files => new Map(folders.flatMap(filesIn).map((path) => [path, ts.createSourceFile(path, readFileSync(path, 'utf8'), ts.ScriptTarget.Latest)]))

function targetOf(files: Files, path: string, from: string): string | undefined {
  const base = from.startsWith('@/') ? resolve(cwd, 'resources/js', from.slice(2)) : from.startsWith('.') ? resolve(dirname(path), from) : null
  return base === null ? undefined : ENDINGS.map((ending) => base + ending).find((one) => files.has(one) && existsSync(one))
}

export function importsOfApp(): Map<string, string[]> {
  const files = readFiles([OWN])
  return new Map([...files].map(([path, file]) => [path.slice(resolve(cwd, OWN).length + 1), usesOf(file).flatMap(({ from }) => targetOf(files, path, from)?.slice(resolve(cwd, OWN).length + 1) ?? [])]))
}

export function unusedExports(): string[] {
  const files = readFiles(READING)
  const used = new Set<string>()
  for (const [path, file] of files) {
    for (const { from, names } of usesOf(file)) {
      const target = targetOf(files, path, from)
      if (target) for (const name of names) used.add(`${target} ${name}`)
    }
  }
  return [...files]
    .filter(([path]) => path.startsWith(resolve(cwd, OWN)) && !path.endsWith(GENERATED))
    .flatMap(([path, file]) => (used.has(`${path} ${EVERYTHING}`) ? [] : file.statements.flatMap(exportsOf).filter((name) => !used.has(`${path} ${name}`) && name !== 'default').map((name) => `${path.slice(cwd.length)} ${name}`)))
}
