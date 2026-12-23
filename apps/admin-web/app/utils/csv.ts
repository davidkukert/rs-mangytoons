type Cell = string | number

/** A title with `=` at the start would run as a formula in the spreadsheet. */
function cell(v: Cell): string {
  if (typeof v === 'number') return String(v)
  const text = /^[=+\-@\t\r]/.test(v) ? `'${v}` : v
  return /[;"\r\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text
}

/** For spreadsheets in Portuguese: `;` between columns, and the mark that keeps the accents. */
export function toCsv(header: string[], rows: Cell[][]): string {
  return `\uFEFF${[header, ...rows].map(r => r.map(cell).join(';')).join('\r\n')}\r\n`
}

export function downloadCsv(name: string, csv: string) {
  const url = URL.createObjectURL(new Blob([csv], { type: 'text/csv;charset=utf-8' }))
  Object.assign(document.createElement('a'), { href: url, download: `${name}.csv` }).click()
  setTimeout(() => URL.revokeObjectURL(url), 10_000)
}
