# Leitor (apps/reader-web)

SPA Nuxt (`ssr: false`) que conversa **somente** com a API GraphQL. Não acessa banco
nem storage diretamente: as imagens chegam como URLs assinadas e temporárias emitidas
pela API.

## Rotas

| Rota | Conteúdo |
|------|----------|
| `/` | continuar lendo, recomendados, novos capítulos, populares |
| `/catalogo` | busca e filtros (tipo, situação, gêneros, ordenação) sincronizados com a URL |
| `/obras/:slug` | detalhes, biblioteca/favorito, lista de capítulos com estado de leitura |
| `/ler/:capitulo` | visualizador (`?pagina=N` abre numa página) |
| `/biblioteca` | abas biblioteca (por status), favoritos e histórico — exige login |
| `/perfil` | estatísticas, nome, senha e sessões — exige login |
| `/entrar`, `/cadastro`, `/recuperar-senha`, `/redefinir-senha` (alias `/reset-password`) | conta |

## Organização

- `app/utils/` — núcleo sem dependência do Vue, coberto por testes unitários:
  - `graphql.ts`: cliente `fetch` e `ApiError` (`code`, `reason`, `fields`).
  - `api-client.ts`: anexa o token e renova com `refreshToken` quando ele expira
    (antes de expirar ou ao receber `TOKEN_EXPIRED`), uma única renovação compartilhada
    por requisições concorrentes. Falha de rede na renovação mantém a sessão; rejeição
    encerra a sessão.
  - `session-store.ts`: tokens no `localStorage` (ADR 0005).
  - `progress-saver.ts`: salvamento de progresso com debounce.
  - `reader.ts`: preferências do leitor, mapeamento de teclas/toques, pré-carregamento.
- `app/composables/` — estado compartilhado (`useSession`, `useApi`, `useTheme`,
  `useReaderSettings`, `useAsync`).
- `app/graphql/` — documentos GraphQL e tipos das respostas.

## Visualizador

- Modos: vertical (rolagem contínua), horizontal (rolagem lateral com encaixe) e
  página a página. Padrão vem de `readingDirection` da obra (`VERTICAL` → vertical,
  `RTL`/`LTR` → página a página na direção correspondente); o usuário pode mudar.
- Direção RTL/LTR inverte setas, toques laterais, gestos de deslizar e o controle de página.
- Ajuste à tela (padrão), à largura, à altura ou tamanho original; zoom de 50% a 300%;
  tela cheia (botão ou tecla `F`); temas claro, escuro e sépia.
- Navegação: setas, PageUp/PageDown, Home/End, toque nas laterais (centro mostra/oculta
  os controles), deslizar, controle deslizante de página e botões de capítulo.
- Pré-carregamento: apenas as próximas 2–3 páginas e a anterior (`pagesToPreload`);
  no modo vertical as demais usam `loading="lazy"`. O capítulo inteiro nunca é baixado
  de uma vez.
- Se uma imagem falhar (ex.: URL assinada expirada após muito tempo aberta), o leitor
  oferece recarregar, o que busca URLs novas.

## Progresso

1. Cada mudança de página registra `{ chapterId, pageNumber, completed, clientUpdatedAt }`
   com o horário **do momento da leitura**.
2. Após 1,5 s sem mudanças a última posição é enviada (`updateReadingProgress`).
3. Falhas transitórias são repetidas com backoff exponencial (até 60 s); a posição
   pendente fica no `localStorage` e é reenviada na próxima visita.
4. Ao sair do capítulo ou ocultar a aba, o envio é imediato (`keepalive`).
5. O servidor aplica "último a escrever vence" por `clientUpdatedAt`, então um
   dispositivo que estava offline não sobrescreve leitura mais recente de outro.

Ao abrir um capítulo, a leitura continua da página salva; capítulos concluídos abrem
do início e "Continuar" passa a apontar para o próximo capítulo.

## Acessibilidade

Link "pular para o conteúdo", landmarks, rótulos em todos os campos, foco visível,
`aria-live` para carregamento e status de salvamento, `aria-pressed`/`aria-expanded` nos
controles e respeito a `prefers-reduced-motion`. O cabeçalho `Referrer-Policy: no-referrer`
(meta) evita vazar URLs assinadas e tokens de redefinição.
