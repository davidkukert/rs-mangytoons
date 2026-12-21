# Painel administrativo (apps/admin-web)

SPA Nuxt (`ssr: false`, porta 3001) que usa **somente** a API GraphQL, como o leitor.
Toda regra de permissão é aplicada pela API; o painel apenas esconde o que o operador
não pode usar.

## Acesso

- Só entra quem tem a permissão `admin.access`. Contas sem ela são desconectadas no
  login ("Esta conta não tem acesso ao painel.").
- O menu lateral e o middleware global (`app/middleware/access.global.ts`) usam o mapa
  de `app/utils/navigation.ts`: cada seção exige uma das permissões listadas; uma
  rota sem permissão leva a `/sem-acesso`, e a página inicial redireciona para a
  primeira seção permitida.
- A sessão do painel é independente da do leitor (origens diferentes) e usa o mesmo
  cliente com renovação automática de token (`packages/web-core`).

## Seções

| Rota | Permissão | Conteúdo |
|------|-----------|----------|
| `/` | `dashboard.read` | totais (obras, capítulos, páginas, mídia, usuários, sessões), atividade diária (7–90 dias) e obras mais lidas — query `adminDashboard` |
| `/obras` | `works.manage` ou `chapters.manage` | busca, filtros por tipo e publicação, ordenação, lixeira, paginação por cursor e ações em massa (`bulkWorkAction`) com confirmação e relatório por item |
| `/obras/nova`, `/obras/:id` | idem | formulário completo (taxonomias e criadores), capa, publicar/despublicar/arquivar/lixeira/restaurar, exclusão definitiva (`content.purge`, exige digitar o slug); abas de volumes e capítulos (criação, ordem de leitura) e histórico de auditoria |
| `/obras/:id/capitulos/:capitulo` | `chapters.manage` | dados do capítulo, publicação, envio de páginas, reordenação (botões ou arrastar) e remoção em lote |
| `/criadores` | `taxonomy.manage` | autores e artistas: busca, criação, edição, exclusão e restauração |
| `/taxonomias` | `taxonomy.manage` | gêneros, categorias e tags em abas |
| `/usuarios`, `/usuarios/:id` | `users.read` | busca e filtros; detalhe com cargos (`roles.manage`), situação da conta com motivo e encerramento de sessões (`users.manage`), sessões e eventos de segurança |
| `/cargos` | `roles.manage` | cargos e suas permissões; remover permissões ou excluir um cargo pede confirmação |
| `/auditoria` | `audit.read` | registros filtráveis por entidade, ação e ID, com diferenças `antes → depois` |

## Envio de páginas

- Aceita JPEG, PNG, WebP e GIF de até 20 MB cada. A verificação no navegador é só
  uma conveniência: a API valida o conteúdo real (assinatura e dimensões).
- Os arquivos são ordenados pelo nome em ordem natural (`2.png` antes de `10.png`) e
  enviados em lotes de até 20 arquivos / 60 MB (abaixo de `MAX_UPLOAD_REQUEST_BYTES`)
  pela especificação *GraphQL multipart request*, com barra de progresso (XHR).
- Cada lote é tudo-ou-nada na API. Se um lote falhar, os já enviados permanecem e a
  fila mantém o restante para tentar de novo.
- Antes de cada envio o token é renovado se estiver perto de expirar.

## Organização

- `app/utils/` — lógica pura testada em `tests/unit`: navegação/permissões, upload
  (campos multipart, ordenação, validação, lotes), reordenação e formatação.
- `app/composables/` — `useApi`/`useSession`, `useAsync`, `usePagedList` (cursor),
  `useConfirm` (diálogo de confirmação), `useToast`/`withFeedback`, `useUpload`.
- `app/components/` — `ConfirmDialog` (`<dialog>` modal; ações irreversíveis exigem
  digitar um texto), `ToastHost` (região `aria-live`), `StateBlock` (carregando, erro
  com nova tentativa, vazio), `WorkForm`, `MultiPicker`, `NamedEditor`,
  `AuditChanges`, badges.
- `app/graphql/` — documentos e tipos das operações usadas.

## Desenvolvimento

```bash
scripts/dev-api.sh            # API em http://127.0.0.1:8787
scripts/dev-admin.sh          # painel em http://localhost:3001
cd apps/admin-web && npm run lint && npm run typecheck && npm test
```

O seed cria `admin@example.local` com o cargo administrador; a senha é exibida uma
única vez (ou defina `SEED_ADMIN_PASSWORD` antes do seed).
