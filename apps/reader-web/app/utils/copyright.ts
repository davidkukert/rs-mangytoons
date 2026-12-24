/** The slug in the address of a work: `https://site/obras/nome?x=1` → `nome`. */
export function workSlug(address: string): string | null {
  const text = address.trim()
  const slug = /\/obras\/([^/?#\s]+)/.exec(text)?.[1] ?? (/^[\w-]+$/.test(text) ? text : null)
  return slug ? slug.toLowerCase() : null
}
