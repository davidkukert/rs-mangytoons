import { ADMIN_LOGIN, ADMIN_PASSWORD, E2E_PREFIX } from './env'
import { apiToken, gql } from './helpers'

/** Removes works, tags and genres created by the tests from the target database. */
export default async function teardown() {
  // set when several runs share the database: it would delete what the others use
  if (!ADMIN_PASSWORD || process.env.E2E_KEEP_DATA === '1') return
  const t = await apiToken(ADMIN_LOGIN, ADMIN_PASSWORD)
  const { works } = await gql<{ works: { nodes: { id: string, title: string, deletedAt: string | null }[] } }>(
    `query($s: String!) { works(filter: { search: $s, publicationStatuses: [DRAFT, PUBLISHED, ARCHIVED], includeDeleted: true }, first: 100) { nodes { id title deletedAt } } }`,
    { s: E2E_PREFIX }, t,
  )
  for (const w of works.nodes.filter(w => w.title.startsWith(E2E_PREFIX))) {
    if (!w.deletedAt) await gql('mutation($id: ID!) { deleteWork(id: $id) { id } }', { id: w.id }, t)
    await gql('mutation($id: ID!) { purgeWork(id: $id) }', { id: w.id }, t)
  }
  const { tags, genres } = await gql<{ tags: { id: string, name: string }[], genres: { id: string, name: string }[] }>(
    '{ tags { id name } genres { id name } }', {}, t,
  )
  for (const tag of tags.filter(x => x.name.startsWith('tag-e2e-'))) {
    await gql('mutation($id: ID!) { deleteTerm(kind: TAG, id: $id) { id } }', { id: tag.id }, t)
  }
  for (const genre of genres.filter(x => x.name.startsWith('genero-e2e-'))) {
    await gql('mutation($id: ID!) { deleteTerm(kind: GENRE, id: $id) { id } }', { id: genre.id }, t)
  }
}
