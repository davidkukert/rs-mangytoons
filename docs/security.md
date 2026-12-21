# Segurança

Revisão da fase 11: o que está implementado, como é verificado e os riscos
conhecidos. Problemas novos devem ser registrados aqui (ou em issue) com a decisão
tomada.

## Autenticação e sessões

- Senhas com Argon2id. Mensagens de erro de login não revelam se a conta existe, e
  um *hash* fictício é verificado quando o usuário não existe, para igualar o tempo de
  resposta.
- *Access token* curto (`ACCESS_TOKEN_TTL_SECONDS`, padrão 15 min) e *refresh token*
  opaco e rotativo: cada uso gera um novo par e o anterior deixa de funcionar. No banco
  só ficam *hashes* SHA-256.
- Suspender ou banir uma conta, trocar a senha ou redefini-la encerra as sessões.
- Eventos de segurança (login, falhas, bloqueios por limite, troca e redefinição de
  senha) ficam em `security_events`, com IP e *user agent*.
- Tokens, senhas e segredos nunca vão para logs. `Debug` da configuração mascara
  chaves do S3 e `METRICS_TOKEN`.

**CSRF:** a API não usa cookies. O token vai no cabeçalho `Authorization`, que um site
de terceiros não consegue enviar, então CSRF não se aplica (ADR 0005). O custo dessa
escolha é que o token fica no `localStorage`, exposto a um eventual XSS. Mitigações:

- os frontends não usam `v-html` nem HTML vindo do usuário;
- CSP restritiva nos frontends, sem `unsafe-inline` (ver "Cabeçalhos e CORS"); as
  fontes são servidas pelo próprio app (`font-src 'self'`, sem CDN) e a galeria do
  design system (`/_ui`) não existe nas imagens de produção;
- *access token* de vida curta.

## Autorização

- Toda regra fica na camada de aplicação (`actor.require(Permission::…)`), antes de
  qualquer leitura ou validação, para não revelar se um registro existe nem expor
  detalhes de validação.
- `apps/api/tests/security.rs` percorre **todas** as consultas e mutações
  administrativas como anônimo (espera `UNAUTHENTICATED`) e como leitor (espera
  `FORBIDDEN`), e confere que nada mudou. Ao criar uma operação administrativa,
  acrescente-a a `admin_operations()`.
- Conteúdo não publicado, arquivado ou excluído é invisível para quem não tem
  permissão. As páginas de capítulos em rascunho não recebem URL assinada.
- O painel esconde o que o operador não pode usar, mas quem decide é a API.

## Entrada, limites e GraphQL

| Proteção | Valor |
|----------|-------|
| Corpo JSON | 1 MiB |
| Multipart | só para `media.upload`; `MAX_UPLOAD_REQUEST_BYTES` (padrão 256 MiB), `MEDIA_MAX_FILE_BYTES` por arquivo (padrão 20 MiB) |
| Profundidade / complexidade | 15 / 2000; `first` limitado a 100 |
| Introspecção e GraphiQL | desligados em produção |
| Timeout por requisição | 30 s (408) |
| Limite global | `RATE_LIMIT_PER_MINUTE` por IP em `/graphql` (padrão 600, 429 + `Retry-After`) |
| Limites por operação | login (IP e conta), cadastro, redefinição de senha, refresh, troca de senha |

- **Imagens:** são validadas pelo conteúdo (assinatura e dimensões), não pela
  extensão ou pelo `Content-Type` enviado:
  - formatos aceitos: JPEG, PNG, WebP e GIF;
  - cada lado entre 16 e 32 000 px;
  - no máximo 120 MP.

  O envio é tudo-ou-nada, e os objetos já gravados são removidos se o lote falhar.
- **Mídia:** fica num bucket privado e só é acessível por URL assinada (SigV4) e
  temporária. A chave do objeto não contém dado do usuário.
- **Identificação do cliente:** com `TRUST_PROXY=true`, o IP do cliente é a entrada
  **mais à direita** de `X-Forwarded-For`, a que o proxy confiável acrescentou.
  Entradas anteriores são controladas pelo cliente e não servem para driblar os
  limites (há teste para isso).
- **SQL:** sempre parametrizado (SQLx). Os filtros dinâmicos usam `QueryBuilder` com
  *bind*.

## Cabeçalhos e CORS

A API envia em todas as respostas:

- `Content-Security-Policy: default-src 'none'; frame-ancestors 'none'`. A exceção é
  o GraphiQL, que só existe em desenvolvimento.
- `Cache-Control: no-store`.
- `X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`,
  `Referrer-Policy: no-referrer` e `X-Request-Id`.
- `Strict-Transport-Security`, só em produção.

O CORS aceita apenas as origens de `CORS_ALLOWED_ORIGINS`, com os métodos `GET`,
`POST` e `OPTIONS` e os cabeçalhos `Authorization`, `Content-Type` e `X-Request-Id`.
Os frontends usam `referrer=no-referrer`. Em produção, o nginx de cada frontend
(`deploy/web/`) envia:

- `script-src 'self'` mais os *hashes* SHA-256 dos scripts inline que o Nuxt gera
  (import map e configuração), calculados na partida do contêiner depois da
  injeção de `API_URL`. Não há `unsafe-inline`;
- `connect-src` limitado à origem da API e `img-src` à de mídia;
- `object-src 'none'`, `base-uri 'self'`, `form-action 'self'` e
  `frame-ancestors 'none'`;
- `X-Content-Type-Options`, `X-Frame-Options`, `Referrer-Policy`,
  `Permissions-Policy` e `Cross-Origin-Opener-Policy`.

O Caddy termina o TLS e adiciona HSTS. Ele também bloqueia `/metrics` no domínio
público e, opcionalmente, restringe o painel a redes conhecidas
(`ADMIN_ALLOWED_IPS`). O domínio de mídia aceita apenas `GET` e `HEAD`.

## Segredos

- Só `.env.example` é versionado; `.env` e `.env.*` estão no `.gitignore`.
- Em produção, a configuração é validada na partida:
  - introspecção desligada;
  - sem criação automática de bucket;
  - comandos `seed` e `migrate-down` bloqueados.
- `METRICS_TOKEN` exige pelo menos 16 caracteres e é comparado em tempo constante.
  Sem ele, `/metrics` não existe em produção.

## Observabilidade

- Logs estruturados com `tracing`: JSON em produção, com `request_id`, método,
  rota, operação GraphQL, número de erros e duração.
- `/metrics` no formato Prometheus:
  - requisições por rota e classe de status, e histograma de latência;
  - operações GraphQL e operações com erro;
  - requisições recusadas pelo limite global;
  - conexões do pool, uptime e versão.
- `/health` (*liveness*) e `/ready` (banco e storage).
- Os erros devolvem `extensions.requestId` para correlacionar com os logs.

## Riscos conhecidos e decisões

| Risco | Situação |
|-------|----------|
| Limites de taxa em memória, por processo | Aceito para uma instância (ADR 0002). Com várias réplicas, o limite efetivo é multiplicado pelo número delas; a mitigação é mover os contadores para Redis antes de escalar horizontalmente (ver `docs/operations/deploy.md`). |
| Cache de taxonomias por processo | Outras réplicas veem mudanças em até 5 min. Aceitável para gêneros, categorias e tags. |
| Token no `localStorage` (XSS) | Aceito (ADR 0005), mitigado por CSP no proxy, ausência de HTML do usuário e token de vida curta. |
| `npm audit`: `minimatch` (moderado, ReDoS) em ferramentas de build do Nuxt (`nitropack`/`archiver`, `vue-tsc`) | Não chega ao pacote estático servido aos usuários e só processa padrões do próprio projeto. A correção exige atualização incompatível; reavaliar quando o Nuxt atualizar. O CI falha só com severidade `high` ou maior em dependências de produção. |
| `cargo audit` não roda localmente | O CI executa `rustsec/audit-check`. |
| Detecção de reutilização de refresh token | Não implementada: um refresh antigo apenas falha. Se um token roubado for usado antes do legítimo, a sessão continua com o atacante até expirar ou ser encerrada (o usuário vê a sessão em "Sessões" e pode encerrá-la). Candidata a melhoria: guardar o hash anterior e revogar a sessão ao detectar reuso. |
| Auditoria de dependências | Na CI, `cargo audit` e `npm audit --omit=dev --audit-level=high` falham a build. Exceções ficam em `.cargo/audit.toml`, cada uma com justificativa: hoje só pacotes do `Cargo.lock` que não são compilados (drivers MySQL/SQLite opcionais do SQLx). O `tar` dos frontends é forçado para a versão 8 com `overrides` (a cadeia do Nuxt ainda pede a 7). Avisos que não falham a build: `lru` 0.16 (*unsound*, fixado pelo async-graphql 7.2) e `chrono` (sem manutenção). |
| Varredura de conteúdo (malware ou imagens impróprias) | Fora do escopo: o conteúdo vem de operadores autorizados com `media.upload`. |
