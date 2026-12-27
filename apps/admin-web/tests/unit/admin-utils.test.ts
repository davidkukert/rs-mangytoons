import { describe, expect, it } from 'vitest'
import { allowedNav, homeFor, navSections, requiredFor, roleSummary, sectionFor } from '../../app/utils/navigation'
import { batchFiles, buildMultipartFields, canPreview, checkFiles, naturalCompare } from '../../app/utils/upload'
import { orderChanged } from '../../app/utils/reorder'
import { formatBytes } from '../../app/utils/format'

describe('navigation', () => {
  it('shows only permitted sections', () => {
    const editor = ['admin.access', 'dashboard.read', 'works.manage', 'chapters.manage', 'taxonomy.manage', 'audit.read']
    expect(allowedNav(editor).map(i => i.to)).toEqual(['/', '/obras', '/criadores', '/taxonomias', '/auditoria'])
    const moderator = ['admin.access', 'users.read', 'users.manage']
    expect(allowedNav(moderator).map(i => i.to)).toEqual(['/usuarios'])
    expect(homeFor(moderator)).toBe('/usuarios')
    expect(homeFor(['admin.access'])).toBe('/sem-acesso')
  })

  it('maps nested routes to their section permission', () => {
    expect(requiredFor('/obras/123/capitulos/9')).toEqual(['works.manage', 'chapters.manage'])
    expect(requiredFor('/usuarios/1')).toEqual(['users.read'])
    expect(requiredFor('/')).toEqual(['dashboard.read'])
    expect(requiredFor('/sem-acesso')).toBeNull()
    expect(requiredFor('/obrasx')).toBeNull()
  })
})

describe('uploads', () => {
  it('builds the multipart operations and map fields', () => {
    const f = new Blob(['x'])
    const { operations, map } = buildMultipartFields('mutation', { c: '1', files: [null, null] }, [
      { path: 'variables.files.0', file: f, name: 'a.png' },
      { path: 'variables.files.1', file: f, name: 'b.png' },
    ])
    expect(JSON.parse(operations)).toEqual({ query: 'mutation', variables: { c: '1', files: [null, null] } })
    expect(JSON.parse(map)).toEqual({ 0: ['variables.files.0'], 1: ['variables.files.1'] })
  })

  it('orders files naturally and flags invalid ones', () => {
    expect(['10.png', '2.png', 'page-1.png', 'page-01b.png'].sort(naturalCompare))
      .toEqual(['2.png', '10.png', 'page-1.png', 'page-01b.png'])
    const problems = checkFiles([
      { name: 'ok.png', size: 10, type: 'image/png' },
      { name: 'x.svg', size: 10, type: 'image/svg+xml' },
      { name: 'big.jpg', size: 30 * 1024 * 1024, type: 'image/jpeg' },
      { name: 'empty.webp', size: 0, type: 'image/webp' },
    ])
    expect(problems.map(p => p.name)).toEqual(['x.svg', 'big.jpg', 'empty.webp'])
  })

  it('takes what the API converts, even when the system does not know the type', () => {
    const file = (name: string, type: string) => ({ name, type, size: 10 })
    expect(checkFiles([file('a.avif', 'image/avif'), file('b.TIF', ''), file('c.bmp', 'image/bmp')])).toEqual([])
    expect(checkFiles([file('foto.heic', ''), file('semponto', '')]).map(p => p.name)).toEqual(['foto.heic', 'semponto'])
    expect(['a.png', 'b.TIFF'].map(name => canPreview({ name }))).toEqual([true, false])
  })

  it('batches by count and size keeping order', () => {
    const files = Array.from({ length: 45 }, (_, i) => ({ size: 1, i }))
    expect(batchFiles(files, 20).map(b => b.length)).toEqual([20, 20, 5])
    expect(batchFiles(files, 20).flat().map(f => f.i)).toEqual(files.map(f => f.i))
    expect(batchFiles([{ size: 40 }, { size: 40 }, { size: 10 }], 20, 60).map(b => b.length)).toEqual([1, 2])
    expect(batchFiles([])).toEqual([])
  })
})

describe('reorder helpers', () => {
  it('detects changes', () => {
    expect(orderChanged(['a', 'b'], ['a', 'b'])).toBe(false)
    expect(orderChanged(['b', 'a'], ['a', 'b'])).toBe(true)
    expect(orderChanged(['a'], ['a', 'b'])).toBe(true)
  })

  it('formats byte sizes', () => {
    expect(formatBytes(512)).toBe('512 B')
    expect(formatBytes(1536)).toBe('1.5 KB')
    expect(formatBytes(25 * 1024 * 1024)).toBe('25 MB')
  })
})

describe('sidebar sections and roles', () => {
  it('groups the allowed sections and leaves empty groups out', () => {
    const editor = ['dashboard.read', 'works.manage', 'taxonomy.manage', 'audit.read']
    expect(navSections(editor).map(s => [s.group, s.items.map(i => i.to)])).toEqual([
      [null, ['/']],
      ['Conteúdo', ['/obras', '/criadores', '/taxonomias']],
      ['Sistema', ['/auditoria']],
    ])
    expect(navSections(['users.read']).map(s => s.group)).toEqual(['Pessoas'])
  })

  it('finds the section of a page', () => {
    expect(sectionFor('/obras/123/capitulos/9')?.label).toBe('Obras')
    expect(sectionFor('/')?.label).toBe('Painel')
    expect(sectionFor('/nada')).toBeNull()
  })

  it('names roles for people', () => {
    expect(roleSummary(['reader', 'admin'])).toBe('Administrador')
    expect(roleSummary(['reader', 'moderator', 'editor'])).toBe('Editor, Moderador')
    expect(roleSummary(['reader'])).toBe('Leitor')
    expect(roleSummary(['curador'])).toBe('curador')
  })
})
