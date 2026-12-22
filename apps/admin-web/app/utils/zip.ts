import type { ArchiveEntry } from './import'

/**
 * Lists a ZIP/CBZ without extracting it: only the index at the end of the
 * file is read, and each image when it is about to be sent. Decompression is
 * the browser's own, without web workers (the production CSP allows neither
 * blob: scripts nor WebAssembly).
 */
export async function readArchive(file: Blob): Promise<ArchiveEntry[]> {
  const { BlobReader, BlobWriter, ZipReader, configure } = await import('@zip.js/zip.js/index-native.js')
  configure({ useWebWorkers: false })
  const entries = await new ZipReader(new BlobReader(file)).getEntries()
  const out: ArchiveEntry[] = []
  for (const e of entries) {
    if (e.directory) continue
    out.push({
      // some Windows tools write backslashes
      path: e.filename.replace(/\\/g, '/'),
      size: e.uncompressedSize,
      encrypted: e.encrypted,
      read: type => e.getData(new BlobWriter(type), { checkSignature: true }),
    })
  }
  return out
}
