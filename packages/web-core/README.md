# web-core

Código compartilhado pelos frontends (`apps/reader-web` e `apps/admin-web`), sem
dependência de Vue/Nuxt:

- `graphql.ts` — cliente GraphQL sobre `fetch` e `ApiError`;
- `api-client.ts` — token Bearer com renovação automática (única e compartilhada);
- `session-store.ts` — persistência dos tokens no `localStorage` (ADR 0005);
- `format.ts` — rótulos pt-BR, datas relativas e mensagens de erro.

Os apps importam pelo alias `#web-core/<módulo>` (configurado em `nuxt.config.ts` e
`vitest.config.ts`). Os testes ficam em `tests/` e rodam com o Vitest do leitor; o lint
roda a partir dos dois apps.
