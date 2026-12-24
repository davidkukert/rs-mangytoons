# Testes end-to-end

Playwright + axe-core contra os serviços **já em execução** (API, leitor e painel),
com o seed de desenvolvimento aplicado.

| Arquivo | Cobre |
|---------|-------|
| `tests/reader.spec.ts` | cadastro, catálogo, biblioteca e favorito, leitura vertical e paginada (RTL, aparência sépia, ajustes pelo atalho `S`), progresso salvo e retomado em outro dispositivo, marcas de lido e "continuar" na página da obra, histórico e perfil, estados de indisponível e erro |
| `tests/admin.spec.ts` | leitor barrado no painel; criação de obra, capa, capítulo, envio, reordenação e remoção de páginas, publicação, histórico, lixeira e restauração em massa; taxonomia, suspensão de conta e auditoria |
| `tests/admin-shell.spec.ts` | painel: barra lateral em grupos, recolhida e em gaveta no celular, trilha, pesquisa rápida (`Ctrl K`, Enter, páginas), tema escuro guardado, menu da conta; painel inicial (período, gráfico por teclado, tabela, link da lixeira, estado vazio com respostas alteradas); tabelas (ordenação pelo cabeçalho, densidade compartilhada, seleção e barra de ações); axe em cada estado |
| `tests/admin-editing.spec.ts` | formulário da obra (seções, prévia, seleção múltipla por teclado, criação rápida de tag, barra de salvar, descartar, aviso ao sair); editor de capítulo (fila com uma linha por arquivo, "Antes de publicar", reordenação por teclado com anúncios e Esc, substituir página, pré-visualização, agendar, cancelar o agendamento e publicar); axe |
| `tests/admin-import.spec.ts` | importação de 10 capítulos com 200 páginas de um ZIP e um CBZ: nomes deduzidos, arquivo corrompido, número repetido, um envio perdido e uma resposta perdida sem duplicar páginas, ordem de leitura, publicar e agendar com intervalo; axe |
| `tests/navigation.spec.ts` | tema escuro padrão, menu de tema por teclado e persistência, opção "Sistema"; busca com sugestões (setas, Enter, catálogo); navegação principal, rodapé, páginas "Sobre" e "Termos", link de pular para o conteúdo; capas com `srcset` das cópias da API, `fetchpriority` na capa principal, fundo com a menor cópia e anúncio da nova página; no celular, cabeçalho de até 56 px, barra inferior, conteúdo não escondido atrás dela e busca em diálogo (Esc em etapas) |
| `tests/discovery.spec.ts` | carrossel de destaques (botões, rotação automática com relógio simulado, pausa por foco e botão, parado com movimento reduzido), cartões (nome do link, selos), atalhos de gênero, CLS < 0,05 no início e no catálogo; catálogo com barra lateral, chips de filtros ativos, ordenação, lista, estado vazio e id de gênero inválido; gaveta de filtros no celular |
| `tests/work.spec.ts` | página da obra: selos, título alternativo, ações de visitante, sem métricas zeradas, autoria e tags levando ao catálogo filtrado, "Obras parecidas" (com troca de gênero), lista de capítulos (ordem, ir para capítulo, busca vazia, data completa), compartilhar copiando o link, layout no celular e obra inexistente |
| `tests/notifications.spec.ts` | capítulos novos: sino vazio e com contagem, painel por teclado e a 320 px, página agrupada por dia, abrir o primeiro não lido, aviso lido ao ler o capítulo, marcar tudo, silenciar a obra; axe |
| `tests/ratings.spec.ts` | avaliar só depois de ler um capítulo, dar nota por teclado a 320 px, mudar e remover, ordenar por nota; aba "Desempenho" do painel no celular e no computador; axe |
| `tests/showcase.spec.ts` | destaques, coleção e aviso criados no painel a 320 px e vistos no início do leitor; fechar o aviso; axe |
| `tests/comments.spec.ts` | comentar, responder, denunciar, palavra proibida, moderar, suspender e desligar; 320 px e axe |
| `tests/coins.spec.ts` | moedas (exige `PAYMENTS=pretend` na API): pacote e preço por obra no painel, tornar pago um capítulo já publicado, comprar, liberar com confirmação, preço que muda no meio, extrato, moedas da equipe e devolução quando a obra sai; 320 px e axe |
| `tests/donations.spec.ts` | doações (exige `DONATIONS=pretend` na API): ligar no painel, doar sem conta e sem sair do site, recarregar no meio, agradecimento, e o site sem assinaturas nem moedas; 320 px e axe |
| `tests/groups.spec.ts` | grupos: criar no painel a 320 px, link errado, imagem, creditar vários capítulos, nome no leitor, suspender; axe nos três temas |
| `tests/copyright.spec.ts` | direitos autorais (exige `MAILER=file` na API): pedido sem conta a 320 px, link do e-mail, tirar do ar no painel, publicar recusado, contestar, pôr de volta; axe nos três temas |
| `tests/reports.spec.ts` | relatar um problema no leitor a 320 px, resolver no painel e receber o aviso no sino; axe |
| `tests/ads.spec.ts` | anúncios próprios no painel: erros do formulário, imagens fora da medida, prévia, pausar, mudar e desligar todos; no leitor, cada lugar, sem mover a página, fim do capítulo, somas, assinante sem anúncios, CSV; rede do Google simulada: painel, aceite, recusa, mudar de ideia e páginas sem o código dela; 320 px e axe |
| `tests/sources.spec.ts` | fontes públicas de dados (exige `WORK_SOURCES=pretend` na API): ligar, buscar por nome e link, fonte fora do ar, preencher uma obra nova com a capa, comparar e atualizar uma existente, crédito no leitor; 320 px e axe |
| `tests/pwa.spec.ts` | leitor instalável: manifesto, service worker no controle, só arquivos estáticos da própria origem no cache (sem API nem mídia assinada) e casca do app sem rede. Os outros testes rodam com `serviceWorkers: 'block'` |
| `tests/viewer.spec.ts` | visualizador: escuro por padrão mesmo com o site claro (e o tema do site volta ao sair), dica das zonas de toque, barras que somem com o relógio simulado e voltam com Tab e `M`, ajuda `?`, "Página inteira" cabendo em 1366×768 e 390×844, página dupla (ordem RTL) e volta para página única no celular, fim do capítulo, avanço automático com contagem e "Tentar novamente" numa página que falhou; axe em cada estado |
| `tests/account.spec.ts` | entrar (erros por campo com foco, mostrar/ocultar senha, credenciais erradas), cadastro (validação igual à da API, medidor de força), recuperação de senha e link inválido, telas de conta sem rolagem lateral no celular; biblioteca (contagens nas seções e nos chips, ordenação, filtro, estados vazios, chips no celular), histórico agrupado por dia e apagado após confirmação; perfil (nome, troca de senha com erros claros, tema do site, sessões e "sair de todos" com confirmação); axe em cada tela |
| `tests/accessibility.spec.ts` | axe (WCAG 2.1 A/AA, violações sérias ou críticas) nas páginas principais dos dois frontends, nos três temas, no visualizador e sem rolagem horizontal em telas pequenas e a 200%/400% de zoom; galeria do design system (`/_ui`) e suas sobreposições nos três temas, quando o leitor foi gerado com `NUXT_UI_GALLERY=1` |

```bash
cd e2e && npm ci
npx playwright install chromium          # ou use o Edge/Chrome instalado:
export E2E_BROWSER_CHANNEL=msedge        # (opcional)
export E2E_ADMIN_LOGIN=admin@example.local
export E2E_ADMIN_PASSWORD=...            # senha do admin do seed (SEED_ADMIN_PASSWORD)
npm test
```

Variáveis:

- `E2E_READER_URL` (padrão `http://localhost:3000`);
- `E2E_ADMIN_URL` (padrão `http://localhost:3001`);
- `E2E_API_URL` (padrão `http://127.0.0.1:8787/graphql`);
- `E2E_ADMIN_LOGIN` e `E2E_ADMIN_PASSWORD`. Sem senha, os testes do painel são
  ignorados.
- `E2E_IGNORE_HTTPS_ERRORS=1` aceita certificados de uma CA privada (stack local ou
  de staging com `TLS=internal`). Junto com ela, use `NODE_TLS_REJECT_UNAUTHORIZED=0`
  para as chamadas diretas à API.

Contra uma stack de produção ou staging, sem o seed de desenvolvimento, rode só
`tests/admin.spec.ts`: ele cria o próprio conteúdo. Os demais testes dependem das
obras do seed.

Os dados criados (obras com título iniciado por `Obra E2E` e tags `tag-e2e-*`) são
removidos no final (`teardown.ts`). Ao rodar vários comandos ao mesmo tempo no mesmo
banco, use `E2E_KEEP_DATA=1`: senão o primeiro a terminar apaga as obras dos outros. As contas de leitor criadas pelos testes
continuam no banco local. O cadastro é limitado a 10 por hora por IP: em execuções
repetidas, reinicie a API para zerar os limites em memória.

Os testes não usam conteúdo real: todas as imagens são geradas na hora (gradientes PNG).

## Regressão visual

`visual/` compara capturas de tela com as referências em
`visual/__screenshots__/<mobile|tablet|desktop>/`:

- `gallery.visual.ts`: galeria do design system nos temas claro, escuro e sépia,
  diálogo, gaveta e menu abertos, e a galeria no painel (controles mais densos);
- `screens.visual.ts`: telas principais (leitor: início, catálogo, obra e
  catálogo em lista, gaveta de filtros (celular e tablet), capítulo (com as
  barras fixadas pelo mouse e a aparência do visualizador igual ao tema),
  ajustes de leitura, entrar e criar conta (com erros e medidor de força), sobre,
  sugestões da busca e menu de tema; painel: visão geral, obras e
  edição de obra) nos temas claro e escuro.

As telas usam **dados gravados** (`visual/fixtures/*.json` e
`visual/fixtures/media/`): as respostas da API e as imagens são servidas pelo
próprio Playwright, e o relógio da página fica parado no instante da gravação.
As capturas usam `prefers-reduced-motion: reduce`, então o carrossel do início
não gira. Assim, as capturas não dependem da API, de URLs assinadas nem da data atual.

Os testes rodam dentro da imagem oficial do Playwright (mesmo navegador e mesmas
fontes do sistema na máquina local e na CI). O script só usa `docker build` e
`docker cp`, sem bind mounts:

```bash
# os dois frontends gerados com a galeria
(cd apps/reader-web && NUXT_UI_GALLERY=1 npm run generate)
(cd apps/admin-web && NUXT_UI_GALLERY=1 npm run generate)

bash e2e/scripts/visual.sh             # compara (diferenças em e2e/visual/results)
bash e2e/scripts/visual.sh --update    # aceita as capturas novas
bash e2e/scripts/visual.sh -g reader   # argumentos extras do Playwright
```

Atualize as referências só depois de conferir as diferenças: cada fase do plano
de melhorias que muda o visual atualiza as capturas no mesmo commit.

Quando as consultas GraphQL de uma tela mudam, grave as fixtures de novo com a
stack de desenvolvimento no ar (API com o seed e os dois frontends):

```bash
cd e2e
E2E_VISUAL_RECORD=1 E2E_ADMIN_LOGIN=... E2E_ADMIN_PASSWORD=... \
  npx playwright test -c playwright.visual.config.ts --project record
```

O gravador troca tokens, e-mails e URLs de mídia antes de salvar. Use
`RATE_LIMIT_PER_MINUTE=0` na API se ela recusar requisições por limite. Para a suíte
inteira de uma vez, use também `TRUST_PROXY=true`: as contas criadas pelos testes
chegam de IPs próprios e não esgotam os limites de login e cadastro por IP.
