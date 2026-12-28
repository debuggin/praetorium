import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'

test('only store.ts asks the browser to keep something, since in a frame of another site that can be refused', () => {
  const src = join(import.meta.dirname, '..')
  const files = readdirSync(src, { recursive: true, encoding: 'utf8' }).filter((file) => /\.(ts|svelte)$/.test(file) && !/store(\.test)?\.ts$/.test(file))
  assert.ok(files.length > 100)
  assert.deepEqual(files.filter((file) => /\b(local|session)Storage\b/.test(readFileSync(join(src, file), 'utf8'))), [])
})
