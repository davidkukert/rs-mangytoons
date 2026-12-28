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
- Reuso de refresh token: os *hashes* dos refresh tokens já trocados ficam em
  `session_refresh_history` até expirarem. Se um deles volta mais de 30 s depois da
  troca, alguém tem uma cópia: a sessão inteira (a família de tokens daquele login) é
  revogada, com evento `refresh_token_reused` em `security_events` e registro
  `session.refresh_reused` na auditoria. Dentro dos 30 s a tentativa só falha, sem
  revogar (duas abas renovando ao mesmo tempo); o cliente então adota a sessão que a
  outra aba gravou no `localStorage`. As outras sessões da conta continuam valendo.
- **Duas etapas** (TOTP, RFC 6238), opcional: o segredo fica cifrado (AES-256-GCM, preso à
  conta) com `TWO_FACTOR_KEY`, que não está no banco; os 10 códigos de recuperação, só como
  *hash* (80 bits cada). Cada código vale uma vez, e são 10 tentativas por hora por conta.
  Redefinir a senha por e-mail não desliga a segunda etapa. O painel pode exigi-la da equipe:
  sem ela, a conta fica sem permissão alguma, inclusive nas sessões já abertas.
- Entrar em um aparelho que a conta nunca usou avisa por e-mail.
- Suspender ou banir uma conta, trocar a senha ou redefini-la encerra as sessões.
- Eventos de segurança (login, falhas, bloqueios por limite, troca e redefinição de
  senha) ficam em `security_events`, com IP e *user agent*.
- Tokens, senhas e segredos nunca vão para logs. `Debug` da configuração mascara
  chaves do S3 e `METRICS_TOKEN`.

**CSRF:** a API não usa cookies. O token vai no cabeçalho `Authorization`, que um site
de terceiros não consegue enviar, então CSRF não se aplica (ADR 0005). O custo dessa
escolha é que o token fica no `localStorage`, exposto a um eventual XSS. Mitigações:

- os frontends não usam `v-html` nem HTML vindo do usuário;
- CSP restritiva nos frontends, sem `unsafe-inline` (menos onde a rede de anúncios entra) (ver "Cabeçalhos e CORS"); as
  fontes são servidas pelo próprio app (`font-src 'self'`, sem CDN) e a galeria do
  design system (`/_ui`) não existe nas imagens de produção;
- *access token* de vida curta.

## Autorização

- Toda regra fica na camada de aplicação (`actor.require(Permission::…)`), antes de
  qualquer leitura ou validação, para não revelar se um registro existe nem expor
  detalhes de validação.
- `apps/api/tests/all/security.rs` percorre **todas** as consultas e mutações
  administrativas como anônimo (espera `UNAUTHENTICATED`) e como leitor (espera
  `FORBIDDEN`), e confere que nada mudou. Ao criar uma operação administrativa,
  acrescente-a a `admin_operations()`.
- Conteúdo não publicado, arquivado ou excluído é invisível para quem não tem
  permissão. As páginas de capítulos em rascunho não recebem URL assinada.
- Obras adultas ficam fora do ar até alguém com `security.manage` liberá-las. Quem decide é
  um gatilho no banco (`works.off_air`), então nenhum caminho as publica por engano.
- O painel esconde o que o operador não pode usar, mas quem decide é a API.

## Entrada, limites e GraphQL

| Proteção | Valor |
|----------|-------|
| Corpo JSON | 1 MiB |
| Multipart | só para `media.upload`; `MAX_UPLOAD_REQUEST_BYTES` (padrão 256 MiB), `MEDIA_MAX_FILE_BYTES` por arquivo (padrão 20 MiB) |
| Profundidade / complexidade | 15 / 2000; `first` limitado a 100 |
| Introspecção e GraphiQL | desligados em produção |
| Timeout por requisição | 30 s (408). No multipart, já autenticado e com permissão: 60 s sem chegar nada, 30 min de envio e 95 s para responder |
| Limite global | `RATE_LIMIT_PER_MINUTE` por IP em `/graphql` (padrão 600, 429 + `Retry-After`) |
| Limites por operação | login (IP e conta), cadastro, redefinição de senha, refresh, troca de senha, segunda etapa (10 por hora por conta), comentários (10 a cada 5 minutos por conta), relatos e denúncias (20 por hora por conta) |

- **Imagens:** são validadas pelo conteúdo (assinatura e dimensões), não pela
  extensão ou pelo `Content-Type` enviado:
  - formatos aceitos: JPEG, PNG, WebP, GIF, AVIF, TIFF e BMP;
  - cada lado entre 16 e 32 000 px;
  - no máximo 120 MP.

  Depois são convertidas para WebP, uma por vez e com teto de memória. Os metadados da imagem convertida
  (como o local da foto) se perdem. O AVIF é lido por um decodificador em Rust que usa trechos em assembly
  (`rav1d`); o tamanho é conferido antes, e um arquivo danificado é recusado.

  O envio é tudo-ou-nada, e os objetos já gravados são removidos se o lote falhar.
- **Mídia:** fica num bucket privado e só é acessível por URL assinada (SigV4) e
  temporária. A chave do objeto não contém dado do usuário.
- **Identificação do cliente:** com `TRUST_PROXY=true`, o IP do cliente é a entrada
  **mais à direita** de `X-Forwarded-For`, a que o proxy confiável acrescentou.
  Entradas anteriores são controladas pelo cliente e não servem para driblar os
  limites (há teste para isso).
- **Textos de leitores** (comentários e relatos): texto puro, nunca HTML, sem links
  clicáveis e sem caracteres de controle ou de inversão de direção. Excluir um
  comentário apaga o texto, que também não vai para a auditoria.
- **SQL:** sempre parametrizado (SQLx). Os filtros dinâmicos usam `QueryBuilder` com
  *bind*.

## Push e e-mail

- O endereço de push vem do navegador, e a API só aceita os dos serviços conhecidos
  (`is_push_service`): sem isso, alguém a faria chamar endereços internos (SSRF).
- O conteúdo do push é cifrado para o navegador (RFC 8291). A inscrição é da sessão e
  acaba com ela.
- O resumo só vai para um endereço confirmado. O código de confirmação é guardado como
  hash e vale por poucos dias. Os códigos dos links vêm depois de `#`, fora dos
  registros dos servidores.
- Os erros mostrados no painel não têm o endereço de quem receberia.

## Pagamentos e dados pessoais

- O pagamento acontece na página do provedor: nenhum dado bancário passa por aqui.
- `POST /payments/notice` exige a assinatura do Mercado Pago. Mesmo assim, o aviso só diz
  qual pagamento mudou; valor, situação e pedido são lidos do provedor.
- As páginas de um capítulo de assinante não recebem URL assinada para quem não pode ler.
- `PAYMENTS=pretend` e `DONATIONS=pretend` são recusados em produção.
- A página de doação do LivePix abre num quadro com `sandbox`, sem poder tirar a pessoa do site. A
  API só aceita endereços de `https://checkout.livepix.gg/`, o único de fora liberado na política
  do leitor. No aplicativo, essa página não tem acesso às funções nativas.
- Doações não deixam registro no banco. Cada IP tem limite de doações iniciadas e de conferências.
- Fontes públicas de dados: o endereço da capa nunca vem do navegador. A API o lê da
  própria fonte, só aceita o servidor de imagens dela, por HTTPS e sem seguir
  redirecionamentos, e limita tamanho e tempo. A imagem só é guardada se for enviada com a
  obra, com as mesmas verificações de qualquer envio.
- Anúncios próprios: o link só pode ser do site ou `https://`, e a imagem passa pelas
  verificações de qualquer envio, sem animação. O sistema não analisa o que ela mostra: a
  confirmação de quem cadastra fica na auditoria.
- A escolha do anúncio não usa nada sobre a pessoa, só o lugar e o gênero da obra (ECA
  Digital, Lei 15.211/2025). A assinatura só decide se há anúncio. Os resultados são somas;
  o IP serve para limitar repetições, só na memória, e não é gravado com elas.
- `CLOUDFLARE_SCRIPTS=on` aceita no leitor os scripts que o Cloudflare acrescenta, por um nonce de
  cada visita e o endereço do Web Analytics. As páginas abertas por links com código secreto
  (senha, convite, e-mails, direitos autorais) e o painel continuam fechados para eles.
- Rede de anúncios (Google AdSense), desligada até alguém ligar no painel **e** definir
  `ADSENSE_CLIENT` no leitor. O Google só aceita uma CSP com nonce, não uma lista de
  endereços; por isso, no início, no catálogo e nas páginas de obras, ela passa a permitir o
  código do Google e o que ele carregar. As outras páginas continuam com a CSP fechada, e
  o leitor não leva o código para elas. **Risco que fica:** nessas três páginas, o código de
  terceiros alcança o que o site guarda no navegador, inclusive a sessão de quem entrou.
  Só carrega para quem aceitou, nunca para assinantes. Detalhes em
  [`operations/ads.md`](operations/ads.md).
- A-ADS, desligada até alguém ligar no painel. O banner é uma página deles
  (`https://acceptable.a-ads.com`), num quadro com `sandbox` sem `allow-top-navigation` nem `allow-downloads`: por
  ser outra origem, não alcança a sessão (guardada na do leitor) nem leva a página para outro lugar. A CSP só tem
  esse endereço em `frame-src`: nenhum código deles roda na página. Eles recebem o endereço do site, sem a página
  (`referrerpolicy`). No aplicativo, quadros não chamam o código nativo, e nenhuma janela ou outro aplicativo abre
  sem um toque. **Risco que fica:** o conteúdo do anúncio e o site para onde ele leva.
- Tags das páginas (`/share/*` na API): mostram só o que um visitante sem conta veria. Os
  textos são escapados, e os dados estruturados não podem fechar a tag `<script>`. O nginx não
  repassa cookies nem cabeçalhos do visitante, e não interpreta o que a API responde.
- Com `PAGES_URL`, a CSP aceita estilos embutidos com um nonce novo a cada visita, que o nginx põe nas páginas
  prontas. Vale só para estilos: os scripts continuam por hash.
- Páginas desenhadas no servidor (serviço `pages`, opcional): sempre como as vê quem não tem conta. O nginx não
  repassa cookies nem token, só o IP, para o limite de pedidos. O cookie `mt_in` diz apenas que o navegador tem uma
  conta e não dá acesso a nada: forjá-lo só troca a página pronta pela SPA. Obras adultas não são desenhadas.
- Downloads: cada página passa pela API, que confere a assinatura e a permissão da obra.
  O prazo de 30 dias e a exclusão são feitos pelo navegador: impedem o uso comum, não
  quem altera o próprio navegador. Não há DRM.
- Vender capítulos de uma obra registra na auditoria quem confirmou a autorização do titular.
- O saldo de moedas não é um número guardado: é a soma de um extrato só de acréscimos. A conta é
  travada antes de gastar, então dois pedidos ao mesmo tempo não gastam as mesmas moedas, e o preço
  que a pessoa viu vai no pedido: se mudou, nada é gasto.
- Pedidos de direitos autorais dispensam conta. Só chegam à equipe depois do link enviado ao
  e-mail, com limite de 5 por hora por endereço de rede e 3 por e-mail; sem confirmação, são
  apagados em 3 dias. O e-mail não repete nada do que foi digitado. Nome, e-mail e provas só
  aparecem para `copyright.manage`; quem publicou vê apenas o número, a data e a decisão.
- O que sai do ar por direitos autorais não volta por engano: uma restrição do próprio banco
  recusa publicar ou agendar, por qualquer caminho, até uma nova decisão.
- `myData` nunca inclui *hashes*, tokens nem dados de outras pessoas. `deleteAccount` pede
  a senha.
- Eventos de segurança e sessões encerradas são apagados depois de seis meses.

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
| Reuso de refresh token dentro de 30 s | Uma cópia do token usada nos 30 s seguintes à troca legítima só falha, sem revogar a sessão (o mesmo caso de duas abas). Passado esse tempo, qualquer reuso revoga a sessão. Se o atacante usar a cópia **antes** do usuário, é o usuário quem dispara a revogação na próxima renovação: os dois perdem a sessão. |
| Auditoria de dependências | Na CI, `cargo audit` e `npm audit --omit=dev --audit-level=high` falham a build. Exceções ficam em `.cargo/audit.toml`, cada uma com justificativa; hoje não há nenhuma. O `tar` dos frontends é forçado para a versão 8 com `overrides` (a cadeia do Nuxt ainda pede a 7). O `minimatch` do `readdir-glob` (ReDoS, só em ferramentas de build) é forçado para a 11 do mesmo jeito; remover quando o `readdir-glob` atualizar. Avisos que não falham a build: `lru` 0.16 (*unsound* em `LruCache::pop`; vem pelo `dataloader` do async-graphql 7.2, a última versão estável, e o projeto não usa o cache LRU dele; resolve com o async-graphql 8) e `chrono` (sem manutenção; o SQLx só aceita `chrono` ou `time`, então trocar exige mudar os tipos de data de toda a API; reavaliar com o async-graphql 8). |
| Idade declarada | O site não confere a idade. A Lei 15.211/2025 (ECA Digital) não aceita a autodeclaração para conteúdo impróprio: não publique obras "Adulto" sem uma verificação de idade confiável, a definir com um advogado. |
| Varredura de conteúdo (malware ou imagens impróprias) | Fora do escopo: o conteúdo vem de operadores autorizados com `media.upload`. |

## Grupos de tradução

- Quem é de um grupo não tem permissão global. `repos::groups::seats` só devolve grupos ativos, e o líder
  sem verificação em duas etapas não recebe acesso; suspender o grupo, tirar a obra ou remover a pessoa
  vale no pedido seguinte.
- `lock_for_change` (`content.rs`) é o único caminho que altera um capítulo: confere de novo dentro da
  transação. Teste `groups::a_group_only_touches_its_own_drafts` tenta cada operação com outro grupo.
- A equipe do grupo vê nome e usuário uns dos outros, nunca o e-mail. O nome só aparece na página do grupo
  se a pessoa escolher.
- `chapter_declarations` só cresce: cada envio guarda quem declarou ter autorização, o texto exato, o grupo
  e o capítulo, e continua lá se algum deles for apagado. Suspender o grupo cancela os agendamentos dele.
- O limite de espaço é conferido com a linha do grupo travada, e conta os originais até a limpeza apagá-los.
- Uma retirada (`decideCopyrightClaim`) conta para cada grupo creditado (`group_strikes`), tira da revisão o
  que esperava e avisa os líderes sem dizer quem pediu. Pessoas do grupo não criam nem renumeram um capítulo
  para o número retirado, em nenhum idioma. Desfazer a retirada apaga a contagem.
