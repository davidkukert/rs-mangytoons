# 0005 — Frontends Nuxt (SPA) separados

## Contexto
Leitor e painel têm públicos, ritmos de deploy e requisitos de segurança
diferentes.

## Decisão
- Dois projetos Nuxt 4 + TypeScript independentes, renderizados como SPA
  (`ssr: false`) e servidos como arquivos estáticos.
- Cliente GraphQL leve próprio (`$fetch`), sem dependência de Apollo/urql.
- Sessão: access/refresh token no `localStorage` de cada app, enviados como
  `Authorization: Bearer`. Sem cookies de sessão, não há superfície de CSRF;
  o risco de XSS é mitigado com CSP, ausência de `v-html` com dados externos
  e tokens de acesso de vida curta.
- CSS próprio com variáveis (temas claro, escuro e sépia), sem framework de UI.

## Consequências
- Sem SSR, páginas públicas não são pré-renderizadas para SEO no MVP
  (evolução feita no [ADR 0009](0009-paginas-publicas-no-servidor.md): SSR opcional, apenas
  para rotas públicas do leitor).
