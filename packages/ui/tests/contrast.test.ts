import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

/**
 * WCAG 2.2 contrast of the design tokens, in every theme.
 * Text pairs need 4.5:1 (AA); component boundaries and focus rings 3:1.
 */
const css = readFileSync(new URL('../app/assets/css/tokens.css', import.meta.url), 'utf8')

function block(selector: string): string {
  const start = css.indexOf(`${selector} {`)
  if (start < 0) throw new Error(`missing ${selector}`)
  return css.slice(start, css.indexOf('\n}', start))
}

function themes() {
  const light: Record<string, string> = {}
  const dark: Record<string, string> = {}
  for (const [, name, a, b] of block(':root').matchAll(/--([\w-]+): light-dark\((#[0-9a-f]+), (#[0-9a-f]+)\);/gi)) {
    light[name!] = a!
    dark[name!] = b!
  }
  const sepia = { ...light }
  for (const [, name, value] of block(':root[data-theme=\'sepia\']').matchAll(/--([\w-]+): (#[0-9a-f]+);/gi)) {
    sepia[name!] = value!
  }
  return { light, dark, sepia }
}

function luminance(hex: string): number {
  let h = hex.slice(1)
  if (h.length <= 4) h = [...h].map(c => c + c).join('')
  const [r, g, b] = [0, 2, 4].map((i) => {
    const c = Number.parseInt(h.slice(i, i + 2), 16) / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (hi! + 0.05) / (lo! + 0.05)
}

const TEXT: [string, string][] = [
  ['fg', 'bg'], ['fg', 'surface'], ['fg', 'surface-2'], ['fg', 'surface-3'],
  ['muted', 'bg'], ['muted', 'surface'], ['muted', 'surface-2'],
  ['subtle', 'bg'], ['subtle', 'surface'],
  ['accent-text', 'bg'], ['accent-text', 'surface'], ['accent-text', 'surface-2'], ['accent-fg', 'accent'], ['accent-fg', 'accent-hover'],
  ['accent-soft-fg', 'accent-soft'],
  ['danger', 'surface'], ['danger', 'danger-soft'], ['danger-fg', 'danger-solid'],
  ['ok', 'surface'], ['ok', 'ok-soft'],
  ['warn', 'surface'], ['warn', 'warn-soft'],
  ['info', 'surface'], ['info', 'info-soft'],
  ['bg', 'fg'], // tooltip
  ['sidebar-fg', 'sidebar'], ['sidebar-fg', 'sidebar-hover'], ['sidebar-active-fg', 'sidebar-active'],
]
const NON_TEXT: [string, string][] = [
  ['border-strong', 'surface'], ['border-strong', 'bg'],
  ['focus', 'bg'], ['focus', 'surface'],
  ['accent', 'surface'], ['accent', 'bg'],
]

describe('design token contrast', () => {
  for (const [theme, colors] of Object.entries(themes())) {
    it(`${theme}: text pairs reach 4.5:1`, () => {
      const failures = TEXT
        .map(([fg, bg]) => ({ pair: `${fg} on ${bg}`, ratio: contrast(colors[fg]!, colors[bg]!) }))
        .filter(r => r.ratio < 4.5)
        .map(r => `${r.pair}: ${r.ratio.toFixed(2)}`)
      expect(failures).toEqual([])
    })

    it(`${theme}: boundaries and focus reach 3:1`, () => {
      const failures = NON_TEXT
        .map(([fg, bg]) => ({ pair: `${fg} on ${bg}`, ratio: contrast(colors[fg]!, colors[bg]!) }))
        .filter(r => r.ratio < 3)
        .map(r => `${r.pair}: ${r.ratio.toFixed(2)}`)
      expect(failures).toEqual([])
    })
  }

  it('parses every color token in both schemes', () => {
    const { light, dark } = themes()
    expect(Object.keys(light).length).toBeGreaterThan(25)
    expect(Object.keys(dark)).toEqual(Object.keys(light))
  })
})
