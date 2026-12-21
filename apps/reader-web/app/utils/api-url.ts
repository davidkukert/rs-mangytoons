/** Derives the API base URL (without the /graphql suffix) from the GraphQL endpoint. */
export function apiBaseUrl(graphqlUrl: string): string {
  return graphqlUrl.replace(/\/graphql\/?$/, '')
}
