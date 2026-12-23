# Autenticação e autorização

## Tokens e sessões

| Token | Prefixo | Validade padrão | Uso |
|-------|---------|-----------------|-----|
| Access | `mta_` | 15 min (`ACCESS_TOKEN_TTL_SECONDS`) | `Authorization: Bearer <token>` |
| Refresh | `mtr_` | 30 dias (`REFRESH_TOKEN_TTL_SECONDS`) | apenas em `refreshToken` |
| Reset de senha | `mtp_` | 1 h (`PASSWORD_RESET_TTL_SECONDS`) | uso único, via e-mail |

- Tokens são opacos (256 bits aleatórios) e guardados **somente como SHA-256**.
- Cada `login`/`register` cria uma sessão (`sessions`). `refreshToken` rotaciona o par
  de tokens: o refresh anterior deixa de funcionar.
- Invalidação: `logout` (sessão atual), `logoutAll`, `revokeSession(id)`,
  troca/redefinição de senha (encerra as outras sessões / todas),
  suspensão/banimento da conta e `revokeUserSessions` (admin).
- Permissões são lidas do banco a cada requisição: mudanças de cargo valem
  imediatamente, sem novo login.
- Senhas: Argon2id (parâmetros padrão da crate `argon2`), mínimo 10 caracteres
  misturando letras com dígitos/símbolos.

### Token rejeitado

Se o header `Authorization` estiver presente mas o token não for aceito, a requisição
inteira falha com `UNAUTHENTICATED` e `extensions.reason`:

- `TOKEN_EXPIRED` — use `refreshToken` e repita a operação;
- `TOKEN_INVALID` — sessão revogada/inexistente; descarte os tokens.

## Fluxos

```graphql
mutation { register(input: { email: "ana@example.com", username: "ana", password: "senha-forte-123" }) {
  accessToken refreshToken accessTokenExpiresAt user { id username roles } } }

mutation { login(input: { login: "ana", password: "senha-forte-123" }) { accessToken refreshToken } }
mutation($t: String!) { refreshToken(refreshToken: $t) { accessToken refreshToken } }
mutation { logout }
mutation { requestPasswordReset(email: "ana@example.com") }   # sempre true
mutation($t: String!) { resetPassword(token: $t, newPassword: "outra-senha-456") }
query { me { id username permissions } mySessions { id current lastUsedAt userAgent } }
```

`login` retorna o mesmo erro para usuário inexistente e senha errada, e verifica um
hash fictício quando a conta não existe (evita enumeração por tempo de resposta).

## Cargos e permissões

| Permissão | admin | editor | moderator | reader |
|-----------|:-----:|:------:|:---------:|:------:|
| `admin.access` | ✔ | ✔ | ✔ | |
| `dashboard.read` | ✔ | ✔ | ✔ | |
| `works.manage` / `works.publish` | ✔ | ✔ | | |
| `taxonomy.manage` | ✔ | ✔ | | |
| `showcase.manage` | ✔ | ✔ | | |
| `reports.manage` | ✔ | ✔ | ✔ | |
| `comments.moderate` | ✔ | | ✔ | |
| `deliveries.manage` | ✔ | | | |
| `billing.manage` | ✔ | | | |
| `sources.manage` | ✔ | | | |
| `ads.manage` | ✔ | | | |
| `stats.view` | ✔ | | | |
| `chapters.manage` / `media.upload` | ✔ | ✔ | | |
| `users.read` / `users.manage` | ✔ | | ✔ | |
| `roles.manage` | ✔ | | | |
| `audit.read` | ✔ | ✔ | ✔ | |
| `content.purge` | ✔ | | | |

Políticas:

- **Público** (sem login): catálogo publicado, detalhes, capítulos publicados, `health`.
- **Usuário autenticado**: perfil, sessões, biblioteca, favoritos, progresso.
- **Administrativo**: exige a permissão específica; verificada na camada `application`.
- Proteções contra escalonamento: ninguém altera o próprio status por `updateUserStatus`;
  só quem tem `roles.manage` age sobre contas com `admin.access`; o cargo `admin`
  mantém todas as permissões e não pode perder seu último membro ativo; cargos de
  sistema não podem ser excluídos.
- Novas contas recebem o cargo `reader`.

Com `roles.manage`: `createRole`, `updateRole` e `deleteRole` cuidam dos cargos;
`assignRole` e `removeRole`, dos cargos de cada conta. Cada pessoa muda o próprio nome
de exibição e as preferências com `updateProfile`.

## Rate limiting (por processo)

| Operação | Limite |
|----------|--------|
| `login` | 30/15 min por IP e 10/15 min por conta (zerado após sucesso) |
| `register` | 10/h por IP |
| `requestPasswordReset` | 10/h por IP; 3/h por e-mail (excedente é descartado silenciosamente) |
| `resetPassword` | 20/h por IP |
| `refreshToken` | 120/h por IP |
| `changePassword` | 10/h por usuário |

Excesso retorna `RATE_LIMITED` com `extensions.retryAfter`.

## Eventos de segurança

`security_events` registra: cadastro, login com sucesso/falha/bloqueado, logout,
refresh, revogação de sessões, pedido/conclusão de reset, troca de senha e
rate limit. Os detalhes nunca contêm senhas ou tokens.

## E-mail

`MAILER=file` grava mensagens em `MAIL_OUTBOX_DIR` (`.dev-mail/`, ignorado pelo git) —
só em desenvolvimento. `MAILER=disabled` descarta mensagens. Um provedor SMTP/API
de e-mail é necessário antes de produção (ver fase 12).
