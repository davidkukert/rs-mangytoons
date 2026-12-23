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

## Verificação em duas etapas

Opcional para cada conta. Precisa de `TWO_FACTOR_KEY` no servidor; sem ela,
`myTwoFactor.available` é `false` e ninguém consegue ligar.

| Operação | O que faz |
|----------|-----------|
| `myTwoFactor` | se o site oferece, se está ligada, quantos códigos de recuperação restam e se o painel exige |
| `startTwoFactor(password)` | chave nova e o endereço `otpauth:` para o QR; nada muda ainda |
| `confirmTwoFactor(code)` | liga com o primeiro código do aplicativo, encerra as **outras** sessões e devolve 10 códigos de recuperação, que não aparecem de novo |
| `renewRecoveryCodes(password, code)` | troca todos os códigos de recuperação |
| `disableTwoFactor(password, code)` | desliga; `CONFLICT` se o painel exige |
| `resetUserTwoFactor(userId)` | para quem perdeu o celular e os códigos: desliga, encerra as sessões, avisa por e-mail e registra na auditoria. `users.manage` (e `roles.manage` para contas da equipe) |

**Entrar:** `login` com a senha certa e sem código responde `TWO_FACTOR_REQUIRED`. Repita
com `code`: o código do aplicativo ou um de recuperação. Código errado: `BAD_USER_INPUT` no
campo `code`. Cada código vale uma vez, e o do aplicativo aceita 30 s de diferença no relógio.

**Painel:** com `setTwoFactorForStaff(true)`, quem tem cargo e ainda não ligou perde na hora
todas as permissões e vê `me.needsTwoFactor: true`; ao ligar, elas voltam. Só liga a
exigência quem já usa a própria. O único administrador sem celular e sem códigos volta com
`api reset-two-factor EMAIL`, no servidor.

**Aparelho novo:** `login` e `register` aceitam `device`, um nome aleatório que o
aplicativo guarda. Entrar em um que a conta nunca usou gera o evento `new_device` e um e-mail.
Sem `device`, o navegador faz esse papel. Contas antigas são comparadas com as sessões que já
tinham. O banco guarda só o *hash*, apagado depois de seis meses sem uso.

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
| `security.manage` | ✔ | | | |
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
| códigos da segunda etapa | 10/h por conta (zerado após acerto) |
| `register` | 10/h por IP |
| `requestPasswordReset` | 10/h por IP; 3/h por e-mail (excedente é descartado silenciosamente) |
| `resetPassword` | 20/h por IP |
| `refreshToken` | 120/h por IP |
| `changePassword` | 10/h por usuário |

Excesso retorna `RATE_LIMITED` com `extensions.retryAfter`.

## Eventos de segurança

`security_events` registra: cadastro, login com sucesso/falha/bloqueado, logout,
refresh, revogação de sessões, pedido/conclusão de reset, troca de senha, segunda etapa
(ligada, desligada, código de recuperação usado ou trocado), aparelho novo e rate limit. Os detalhes nunca contêm senhas ou tokens.

## E-mail

`MAILER=file` grava mensagens em `MAIL_OUTBOX_DIR` (`.dev-mail/`, ignorado pelo git) —
só em desenvolvimento. `MAILER=disabled` descarta mensagens. Um provedor SMTP/API
de e-mail é necessário antes de produção (ver fase 12).
