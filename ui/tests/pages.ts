// The pages, built for a test: as they stand here, or as they were in a commit.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, renameSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { build, type Plugin } from 'vite'

const UI = resolve(import.meta.dirname, '..')
export const git = (...args: string[]) => execFileSync('git', args, { cwd: UI, maxBuffer: 1 << 28 })
/** Below the modules, so that the pages of then are built with them. */
export const kept = join(UI, 'node_modules', '.before')

export async function pagesOf(commit: string) {
  const [folder, dist] = [join(kept, commit), join(kept, commit, 'dist')]
  if (existsSync(dist)) return dist
  for (const name of git('ls-tree', '-r', '--name-only', commit).toString().trim().split('\n')) {
    if (!/^(src|public)\/|^index\.html$|^svelte\.config|^tsconfig/.test(name)) continue
    mkdirSync(join(folder, name, '..'), { recursive: true })
    writeFileSync(join(folder, name), git('show', `${commit}:./${name}`))
  }
  await pages(folder, join(folder, 'building'))
  renameSync(join(folder, 'building'), dist)
  return dist
}
const pages = async (root: string, outDir: string, plugins: Plugin[] = []) => (await build({ configFile: join(UI, 'vite.config.ts'), root, plugins, logLevel: 'error', build: { outDir, emptyOutDir: true } }), outDir)
/** Each file of tests builds into a folder of its own, since they run beside each other. */
export const pagesNow = (name: string, plugins?: Plugin[]) => pages(UI, join(kept, name), plugins)
