# Deploy, rollback e recuperação

Este guia cobre a implantação de produção (e de staging, com as mesmas regras) a
partir de [`deploy/`](../../deploy). O ambiente de desenvolvimento continua no
`compose.yaml` da raiz. Para rodar no Tifaploy, veja [`tifaploy.md`](tifaploy.md).

## Visão geral

```text
                 ┌────────────── host (Docker) ──────────────────────────┐
 Internet ─443─► │ proxy (Caddy: TLS, HSTS, compressão, logs JSON)       │
                 │   leitor.<domínio> ─► reader (nginx, SPA estática)    │
                 │   admin.<domínio>  ─► admin  (nginx, SPA; IPs opcionais)│
                 │   api.<domínio>    ─► api    (Rust, :8787)            │
                 │   media.<domínio>  ─► storage (S3, só GET/HEAD)        │
                 │ migrate (job único antes da API)                      │
                 │ postgres / storage  (perfis opcionais: auto-hospedados)│
                 │ prometheus (perfil "observability", alertas)          │
                 └───────────────────────────────────────────────────────┘
```

| Imagem | Origem | Observações |
|--------|--------|-------------|
| `mangytoons-api` | `apps/api/Dockerfile` | distroless, usuário sem privilégios, `api healthcheck` embutido; também executa `migrate`, `bootstrap-admin`, `media-gc` e `media-variants` |
| `mangytoons-reader` | `deploy/web/Dockerfile` (`APP=reader-web`) | nginx sem root; `API_URL` injetada na inicialização; CSP calculada a partir do HTML gerado; `MEDIA_ORIGIN` (se definida) entra na CSP e vira `preconnect` para as capas; `ADSENSE_CLIENT` (opcional) abre a CSP para o AdSense em três páginas e cria o `/ads.txt`; `API_INTERNAL_URL` (opcional, já definida no Compose) é o endereço interno da API, que dá as tags de cada página, o `sitemap.xml` e o `robots.txt` |
| `mangytoons-reader`, com `mangytoons-pages` | a mesma | serviço `pages`, opcional: desenha as páginas públicas (Node, sem privilégios, só leitura) |
| `mangytoons-admin` | `deploy/web/Dockerfile` (`APP=admin-web`) | igual ao leitor |

A **mesma imagem** roda em staging e produção. O que muda é só a configuração
(arquivos `deploy/.env` e `deploy/api.env`). As imagens são publicadas pelo
workflow [`release.yml`](../../.github/workflows/release.yml), que dispara em tags
`vX.Y.Z` (tags `X.Y.Z`, `X.Y` e `sha-…`) e em `main` (tag `main`, para staging).
Cada aplicação tem sua imagem e seu serviço: podem ser implantadas e revertidas
**independentemente**.

## Ambientes e configuração

| Arquivo | Uso |
|---------|-----|
| `.env.example` (raiz) | desenvolvimento; documenta todas as variáveis da API |
| `deploy/env/production.env.example` → `deploy/.env` | variáveis da stack: imagens, domínios, TLS, senhas dos serviços auto-hospedados |
| `deploy/env/api.production.env.example` → `deploy/api.env` | configuração da API em produção |
| `deploy/env/*staging*.env.example` | o mesmo para staging (`APP_ENV=staging`, domínios e bucket próprios) |

Regras aplicadas pela própria API quando `APP_ENV=production`:

- GraphiQL e introspecção ficam desligados;
- o bucket não é criado automaticamente;
- `MAILER=file` é recusado: use `smtp` (ou `disabled`, sem recuperação de senha);
- `/metrics` exige `METRICS_TOKEN`;
- logs saem em JSON.

Segredos (senhas do banco, chaves S3, SMTP, `METRICS_TOKEN`) ficam **apenas** em
`deploy/.env` e `deploy/api.env`. Esses arquivos estão no `.gitignore` e devem ter
permissão `600`. Para gerar valores, use `openssl rand -base64 32`.

**Push:** gere a chave uma vez, com `api generate-push-key`, e guarde a linha
`PUSH_PRIVATE_KEY=…` em `deploy/api.env`. Trocar a chave desliga o push em todos os
navegadores. A API precisa de saída HTTPS para os serviços de push (Google, Mozilla,
Apple e Microsoft). **E-mail:** com `MAILER=smtp`, confira pelo botão "Enviar teste
para mim", em "Envios" no painel. Configure SPF, DKIM e DMARC no domínio do remetente.

**Verificação em duas etapas** (opcional): gere a chave uma vez, com
`api generate-two-factor-key`, e guarde a linha `TWO_FACTOR_KEY=…` em `deploy/api.env` e
**fora do servidor também**: se ela se perder ou mudar, os códigos do aplicativo param de
funcionar e só os de recuperação entram. Administrador trancado para fora:
`docker compose run --rm migrate reset-two-factor EMAIL`.

**Fontes de dados das obras:** a API precisa de saída HTTPS para `graphql.anilist.co`,
`s4.anilist.co`, `api.mangaupdates.com` e `cdn.mangaupdates.com`. Todas começam desligadas;
leia as regras em "Fontes de dados", no painel, antes de ligar.

**Pagamentos:** `PAYMENTS=disabled` até você decidir vender. Com `mercadopago`, preencha:

1. Na sua conta do Mercado Pago, cadastre uma chave Pix. Em "Suas integrações", crie
   uma aplicação do tipo Checkout Pro.
2. Copie o *Access Token* para `MERCADO_PAGO_ACCESS_TOKEN`. Comece com as credenciais
   de teste, em staging.
3. Em "Webhooks", cadastre `https://<API_DOMAIN>/payments/notice` com o evento
   "Pagamentos" e copie a assinatura secreta para `MERCADO_PAGO_WEBHOOK_SECRET`.
4. `API_PUBLIC_URL` e `READER_PUBLIC_URL` precisam ser `https`.
5. No painel, em "Vendas e doações", ligue "Assinaturas, moedas e capítulos pagos", crie os
   planos e preencha quem vende (opcional). Desligado, nada disso aparece no site e todos leem
   todos os capítulos; para devolver uma compra antiga pelo painel, ligue de novo.

`PAYMENTS=pretend` mostra uma página de pagamento simulada e é recusado em produção.
**Antes da primeira cobrança real**, um advogado precisa aprovar os termos
(painel, "Páginas do site"), e um contador, os impostos.

**Doações:** `DONATIONS=livepix` recebe por Pix sem dar nada em troca (as regras do LivePix são
para gorjetas, não para vendas).

1. No painel do LivePix, crie uma aplicação com os escopos `payments:read` e `payments:write`.
2. Preencha `LIVEPIX_CLIENT_ID` e `LIVEPIX_CLIENT_SECRET` e reinicie a API. `API_PUBLIC_URL`
   precisa ser `https`.
3. No painel, em "Vendas e doações", ligue "Receber doações" e faça uma doação pequena de teste.

A API oficial só devolve o endereço da página de pagamento, que abre num quadro dentro do leitor
(`frame-src` da política de segurança). A API não guarda quem doou nem quanto: o histórico fica
no LivePix.

**Antes de ligar os anúncios** (painel, "Anúncios"), o advogado precisa aprovar também a
parte deles nos termos, e os leitores precisam de um aviso (painel, Vitrine, "Avisos"):
os termos prometem avisar antes de uma mudança importante. Para usar a rede do Google, siga
[`ads.md`](ads.md).

## Primeira implantação

1. **Host:** Linux com Docker Engine e o plugin Compose. Portas 80 e 443 abertas.
   Registros DNS A/AAAA de `READER_DOMAIN`, `ADMIN_DOMAIN`, `API_DOMAIN` e
   `MEDIA_DOMAIN` apontando para o host.
2. **Configuração:**
   ```bash
   cd deploy
   cp env/production.env.example .env
   cp env/api.production.env.example api.env
   chmod 600 .env api.env
   # preencha todos os valores
   ```
   `CORS_ALLOWED_ORIGINS` deve listar exatamente as origens do leitor e do painel, mais `https://localhost` se houver o aplicativo Android.
   `S3_PUBLIC_ENDPOINT` deve ser `https://<MEDIA_DOMAIN>`.
3. **Banco e storage.** Escolha uma das duas opções:
   - **Gerenciados (recomendado):** aponte `DATABASE_URL` (com `sslmode=require`) e
     `S3_ENDPOINT` para os serviços do provedor. Nesse caso, `S3_PUBLIC_ENDPOINT`
     pode ser o domínio público do bucket ou de uma CDN. Os perfis `db` e `storage`
     não são usados.
   - **Auto-hospedados:** use `--profile db --profile storage`. Crie o bucket uma
     vez:
     ```bash
     docker compose --profile storage up -d storage
     docker run --rm --network mangytoons-production_default \
       -e AWS_ACCESS_KEY_ID=... -e AWS_SECRET_ACCESS_KEY=... -e AWS_DEFAULT_REGION=us-east-1 \
       amazon/aws-cli:2.27.0 --endpoint-url http://storage:9000 s3 mb s3://mangytoons-media
     ```
4. **Subir a stack:**
   ```bash
   docker compose --profile db --profile storage up -d     # sem perfis com serviços gerenciados
   docker compose ps                                        # tudo "healthy"; migrate "exited (0)"
   ```
   O serviço `migrate` aplica as migrações pendentes e termina. A API só inicia
   depois que ele termina com sucesso.
5. **Primeiro administrador.** A senha é gerada e mostrada uma única vez:
   ```bash
   docker compose run --rm migrate bootstrap-admin ops@example.com
   ```
   Entre no painel, troque a senha e crie as contas da equipe com os cargos
   adequados. Contas de pessoas não devem ficar com o cargo `admin`.
6. **Smoke test:** veja abaixo.
7. **Observabilidade:** opcional, com `docker compose --profile observability up -d`.

### Páginas públicas desenhadas no servidor (opcional)

O serviço `pages` entrega início, catálogo e obras já prontos para quem não entrou na conta
([ADR 0009](../decisions/0009-paginas-publicas-no-servidor.md)). Usa a imagem do leitor e até 384 MB
de memória: confira antes com `free -m`. Ele nunca fica exposto; só o `reader` fala com ele.

1. Em `deploy/.env`, defina `PAGES_URL=http://pages:3000` e acrescente `pages` a `COMPOSE_PROFILES`,
   junto dos perfis já usados (ou some `--profile pages` ao comando de sempre).
2. `docker compose up -d`
3. `curl -sI https://leitor.example.com/ | grep -i x-mt-page` mostra `drawn`. Sem essa linha, o
   leitor está mandando a SPA: veja `docker compose logs pages`.

**Desligar:** esvazie `PAGES_URL` e rode `docker compose up -d reader`. O site volta à SPA; depois,
`docker compose stop pages`. Se o serviço cair sozinho, isso já acontece sem nenhuma ação.

O proxy da frente precisa mandar `X-Forwarded-For` ao leitor (o Caddy desta stack manda): é por ele
que o limite de pedidos da API vale para cada visitante, e não para todos juntos.

### Servidor que já tem um proxy nas portas 80 e 443

Deixe o `proxy` desta stack desligado e ligue os serviços a uma rede em comum com o proxy
existente (`docker network create mangytoons-edge`), com um `deploy/compose.override.yaml`:

```yaml
services:
  proxy: { profiles: [own-proxy] }
  api: { networks: { default: {}, edge: { aliases: [mangytoons-api] } } }
  reader: { networks: { default: {}, edge: { aliases: [mangytoons-reader] } } }
  admin: { networks: { default: {}, edge: { aliases: [mangytoons-admin] } } }
  storage: { networks: { default: {}, edge: { aliases: [mangytoons-storage] } } }
networks:
  edge: { name: mangytoons-edge, external: true }
```

No outro proxy, repita as regras do `deploy/Caddyfile` (`/metrics` bloqueado, imagens só com
GET e HEAD e só para o leitor, o painel e o aplicativo, `Host` sem alteração). Ele precisa acrescentar o endereço de quem acessa no fim de
`X-Forwarded-For`; atrás de uma CDN, sem isso, o limite de tentativas vale para todos juntos.

**Com o proxy do Cloudflare** (nuvem laranja), na API do outro proxy:

```caddyfile
# todas as faixas de https://www.cloudflare.com/ips/
@cloudflare remote_ip 173.245.48.0/20 103.21.244.0/22 ...
reverse_proxy @cloudflare mangytoons-api:8787 {
	header_up X-Forwarded-For {header.CF-Connecting-IP}
}
reverse_proxy mangytoons-api:8787
```

- SSL/TLS em **Full (strict)**, ou automático.
- **Bot Fight Mode** vale para o domínio todo e não aceita exceções. Em 2026-12-24 ele deixou
  passar acessos como os do aplicativo e os do Mercado Pago. Se um dia barrar algum (Segurança,
  "Eventos"), tire a API do proxy; pagamentos sem aviso são conferidos pela própria API.
- **Regra que bloqueia países:** libere `/.well-known/` (renovação do certificado e aplicativo),
  `/payments/notice` (Mercado Pago) e os robôs verificados (`cf.client.bot`).
- `CLOUDFLARE_SCRIPTS=on` no `.env` do deploy deixa funcionar no leitor a verificação contra robôs
  e o Web Analytics. O painel continua sem scripts de fora.
- Sem IPv6 na rede do Docker, apague os registros AAAA: por eles, todo visitante chega com o mesmo
  endereço interno.
- Deixe o domínio das imagens fora do proxy: os termos do CDN limitam sites que servem uma
  proporção grande de imagens, a não ser que elas estejam no R2.
- Confira as faixas de IP de tempos em tempos. Uma faixa que falte junta os visitantes dela
  num mesmo limite de tentativas.

## Migrações no deploy

- Nesta stack, as migrações são **sempre** executadas pelo job `migrate`, com a imagem da nova
  versão, antes da API subir. Elas rodam numa transação e falham sem aplicar nada
  pela metade. O SQLx registra o checksum de cada migração: uma migração já
  aplicada que tenha sido alterada impede a execução.
- Toda migração precisa ser **compatível com a versão anterior** da API
  (expand/contract). Por exemplo: adicionar coluna anulável ou índice e só remover
  colunas em uma versão seguinte. É isso que torna o rollback da aplicação seguro
  sem reverter o banco.
- **Antes de migrar em produção, faça um backup** (`deploy/scripts/backup.sh`).
- `migrate-down` é recusado em produção de propósito. Uma migração problemática se
  corrige com uma nova migração ou com a restauração do backup.

## Atualização (deploy de uma nova versão)

```bash
cd deploy
scripts/backup.sh                                   # 1. backup
sed -i 's/:0.12.2/:0.12.3/' .env                      # 2. novas tags (ou só a da app alterada)
docker compose pull                                 # 3. baixa as imagens
docker compose up -d                                # 4. migrate → api → frontends
docker compose ps && node scripts/smoke.mjs ...     # 5. verificação
```

Na primeira atualização para a 0.2, gere as cópias reduzidas das capas já
enviadas (as novas ganham cópias no envio; sem isso, as antigas só perdem o
`srcset`):

```bash
docker compose run --rm migrate media-variants
```

A 0.3 traz duas migrações aditivas e nenhuma variável de ambiente nova. Atualize a
API antes ou junto dos frontends, que usam campos novos dela. Num rollback para a
0.2, os capítulos agendados ficam como rascunho até a 0.3 voltar, e os que
passaram da hora saem assim que ela subir.

A 0.4 traz quatro migrações aditivas e nenhuma variável de ambiente nova. Atualize a
API antes ou junto dos frontends. Os comentários **vêm ligados**: para começar sem
eles, desligue em "Relatos", aba "Regras", logo depois do deploy. Num rollback para a
0.3, notas, vitrine, relatos e comentários ficam guardados e voltam com a 0.4.

A 0.5 traz nove migrações aditivas. Atualize a API antes ou junto dos frontends.
Antes de começar:

- **Guarde os eventos de segurança com mais de seis meses, se precisar deles:** são
  apagados na primeira hora.
- **Listas públicas vêm ligadas.** Para começar sem elas, desligue no painel, em
  "Relatos", aba "Regras", logo depois do deploy.
- **Push** (opcional): gere a chave com `docker compose run --rm migrate generate-push-key`
  e ponha em `PUSH_PRIVATE_KEY`. Não a troque depois: desligaria o push de todos.
- **Pagamentos** vêm desligados. Antes de ligar: conta no Mercado Pago, `MERCADO_PAGO_*`,
  `API_PUBLIC_URL`, dados de quem vende no painel e a aprovação dos termos por um
  advogado.
- **Aplicativo Android** (opcional): acrescente `https://localhost` a `CORS_ALLOWED_ORIGINS`.

Num rollback para a 0.4, listas, perfis, assinaturas e envios ficam guardados e voltam
com a 0.5. Enquanto isso, a 0.4 **não conhece o acesso antecipado**: capítulos só para
assinantes ficam abertos para todos.

A 0.6 traz migrações aditivas. Atualize a API antes ou junto dos frontends. Fontes de
dados, anúncios e a rede do Google vêm desligados:

- **Fontes:** leia o resumo das regras de cada uma no painel, em "Fontes de dados", antes de
  ligar. O AniList pede contato antes do uso em sites com biblioteca e listas.
- **Anúncios:** veja "Antes de ligar os anúncios", acima, e [`ads.md`](ads.md) para a rede.

Num rollback para a 0.5, anúncios e ligações com as fontes ficam guardados e voltam com
a 0.6.

A 0.7 traz quatro migrações aditivas. Atualize a API antes ou junto dos frontends:

- **Obras adultas publicadas saem do ar**, sem perder nada, até alguém liberá-las em
  "Segurança", no painel. Leia o aviso de lá antes.
- **Duas etapas** (opcional): gere `TWO_FACTOR_KEY`, como em "Verificação em duas etapas", acima.
- **Google:** envie `https://SEU-LEITOR/sitemap.xml` no Search Console.
- **Calendário:** ligue em cada obra que deva mostrar a data dos próximos capítulos.

Num rollback para a 0.6, tudo fica guardado e volta com a 0.7. Enquanto isso, a 0.6 **não
conhece as duas etapas nem a trava das obras adultas**: as contas entram só com a senha, e as
obras adultas publicadas voltam a aparecer. Se houver alguma, arquive-a antes de voltar.

A 0.8 deixa as páginas mais leves. As novas ganham cópias sozinhas; para as antigas, rode
quando o site estiver tranquilo (usa bastante processador, e pode ser interrompido e repetido):

```bash
docker compose run --rm migrate media-variants
```

As cópias ocupam mais espaço no armazenamento: até 60% a mais nas páginas medidas. Num
rollback para a 0.7, elas ficam guardadas, e o que for enviado nesse tempo entra no próximo
`media-variants`.

São três migrações aditivas: cópias das páginas, busca tolerante (usa a extensão
`fuzzystrmatch`, que já vem com o PostgreSQL; em banco gerenciado, confira se é permitida) e a
versão mínima do aplicativo. O Compose do leitor passa a montar a pasta `APP_DIR` (`./app`), onde
fica o aplicativo Android a oferecer. Vazia, nada muda no site.

A 0.12 traz uma migração aditiva. Atualize a API e os frontends juntos: o painel novo divide o envio de páginas
quando a API avisa que ele demorou demais. O aplicativo 0.11.0 já
instalado continua funcionando.

- **Imagens apagadas:** ao subir, a API apaga de vez do storage as excluídas há mais de 7 dias. **Faça o backup
  antes.** Para não apagar nada, ponha `MEDIA_GC_DAYS=0` em `api.env` antes de atualizar.
- **Backups:** o script novo vem com a pasta `deploy/`, não com as imagens. Confira se o disco dos backups aceita
  *hard links* ("Backups", abaixo).
- **Anúncios da A-ADS:** saem desligados, no site e no aplicativo. Não ligue antes de seguir
  [`ads.md`](ads.md).
- **Privacidade e termos:** se os textos do site foram editados no painel, eles continuam como estão. Antes de
  ligar a A-ADS, copie do texto original a parte "Anúncios da A-ADS" e a mudança em "Sites e links externos".
- **Imagens em WebP:** só as enviadas a partir de agora mudam, e o original não fica guardado. A conversão usa
  bastante processador durante o envio, uma imagem por vez, e pode levar até `UPLOAD_CONVERT_SECS` (opcional,
  padrão 60) por pedido.

Num rollback para a 0.11, as imagens convertidas continuam abrindo, e a configuração da A-ADS fica guardada e
volta com a 0.12. As imagens que a limpeza apagou só voltam do backup.

A 0.12.3 não traz migração nem variável obrigatória. Vale para ela o que está escrito da 0.12.2, abaixo: `reader` e
`pages` juntos, e o aplicativo continua na 0.12.0. O rollback para a 0.12.2 é só voltar as tags.

A 0.12.2 não traz migração nem variável obrigatória.

- **Páginas desenhadas no servidor:** com elas ligadas, `reader` e `pages` precisam estar na mesma versão. Atualize os
  dois juntos, senão as páginas podem abrir sem estilos.
- **Aplicativo:** não precisa de versão nova. O site continua oferecendo a 0.12.0. **Não ponha 0.12.2 como versão
  mínima no painel.**

O rollback para a 0.12.1 é só voltar as tags, também nos dois serviços juntos.

A 0.12.1 não traz migração nem variável obrigatória.

- **Páginas desenhadas no servidor:** saem desligadas. Para ligar depois, atualize também a pasta `deploy/` e siga
  "Páginas públicas desenhadas no servidor", acima.
- **Aplicativo:** não precisa de versão nova. O site continua oferecendo a 0.12.0, e ninguém recebe aviso de
  atualização. **Não ponha 0.12.1 como versão mínima no painel:** bloquearia todos, sem um aplicativo novo para baixar.
- **Privacidade:** o site passa a guardar o cookie `mt_in`, que diz apenas que o navegador tem uma conta, mesmo com
  as páginas desligadas. Se o texto do site foi editado no painel, copie essa menção do texto original.

O rollback para a 0.12.0 é só voltar as tags.

A 0.11 traz cinco migrações aditivas e nenhuma variável de ambiente nova. Atualize a API antes ou
junto dos frontends; o aplicativo 0.10.1 já instalado continua funcionando, sem as páginas dos grupos.

- **Nada muda para os leitores** até você criar o primeiro grupo, em "Grupos", no painel. O pedido de
  cadastro vem desligado ("Grupos", "Revisão").
- **Termos:** se o texto do site foi editado no painel, ele continua como está. Copie as seções "Grupos de
  tradução" e "Sites e links externos" do texto original antes de criar um grupo.
- **Comece com um grupo de confiança**, sem marcar "Grupo de confiança" no painel: assim você vê cada
  capítulo antes. O líder precisa da verificação em duas etapas (`TWO_FACTOR_KEY`).
- **Espaço:** cada grupo começa com 5 GB. Some os limites antes de abrir para vários.

Num rollback para a 0.10, grupos, créditos e envios ficam guardados e voltam com a 0.11. Enquanto isso, as
pessoas dos grupos não entram no painel, e os capítulos que elas agendaram saem na hora marcada.

A 0.10 traz duas migrações aditivas. As variáveis novas são opcionais; sem elas, o site só não
oferece doações. O aplicativo 0.9.0 já instalado continua funcionando, sem a página de doação.

- Com as vendas desligadas, **todos os capítulos pagos ficam grátis**. Quem já vende não precisa
  mudar nada: o botão continua como estava.
- Num rollback para a 0.9, os capítulos pagos voltam a fechar mesmo com as vendas desligadas, os
  textos editados no painel dão lugar aos originais, e o painel volta a exigir os dados de quem vende.

A 0.9 traz duas migrações aditivas e nenhuma variável de ambiente nova. Atualize a API antes ou
junto dos frontends; o aplicativo 0.8.1 já instalado continua funcionando.

- **Direitos autorais:** o formulário precisa do envio de e-mail (`MAILER=smtp`). Os pedidos
  chegam a quem tem a permissão "Ver e decidir pedidos de direitos autorais" (administradores).
- **Moedas** seguem o botão que liga as vendas, desligado de fábrica. Depois de ligar, crie os
  pacotes em "Assinaturas", aba "Moedas", e o preço em cada obra.

Num rollback para a 0.8, o que saiu do ar por direitos autorais continua fora. Mas a 0.8 **não
conhece as moedas**: capítulos pagos sem data abrem para todos, e, se já houver venda de moedas ou
obra sem prazo, as telas e a conferência de pagamentos dela falham. Nesse caso, corrija com uma
versão nova em vez de voltar.

O `docker compose up -d` recria apenas os serviços com imagem ou configuração
alterada. Para atualizar só o leitor, por exemplo, mude apenas `READER_IMAGE`.

## Rollback

1. Volte a tag da aplicação afetada em `deploy/.env` (por exemplo,
   `API_IMAGE=…:0.2.0`) e rode `docker compose up -d`. O job `migrate` da versão
   antiga não desfaz nada: as migrações novas continuam aplicadas, e a versão
   anterior funciona com elas porque toda migração precisa ser compatível com a
   versão anterior (seção "Migrações no deploy").
   **Exceção: voltar para a 0.2.0 ou anterior.** O `migrate` dessas versões recusa
   um banco com migrações mais novas, e a API não sobe. Pule esse job:
   `docker compose up -d --no-deps api`. Corrigido a partir da 0.3.0.
2. Execute o smoke test.
3. Só restaure o backup se a nova versão tiver corrompido dados. Isso causa perda
   do que foi gravado depois do backup. Veja "Recuperação".

Frontends não guardam estado. Reverter uma imagem do leitor ou do painel é imediato
e independente da API, desde que o contrato GraphQL usado continue existindo.
Mudanças de schema também seguem expand/contract.

## Smoke test

```bash
SMOKE_LOGIN=leitor-smoke SMOKE_PASSWORD=... node deploy/scripts/smoke.mjs \
  --api https://api.example.com --reader https://leitor.example.com --admin https://admin.example.com
```

O script verifica:

- `/health` e `/ready` (banco e storage);
- os cabeçalhos de segurança;
- que `/metrics` não fica exposto;
- que os dois frontends respondem: shell da SPA, `API_URL` substituída, CSP e
  assets;
- o catálogo;
- com uma conta de leitor dedicada: o login, o perfil e a leitura de um capítulo,
  incluindo o download da imagem assinada.

Se algo falhar, a saída de erro é diferente de zero. O script não imprime segredos.

## Backups

| O quê | Como | Frequência sugerida |
|-------|------|---------------------|
| Banco | `pg_dump` em formato custom (`database.dump`), verificado com `pg_restore --list` | diária, e antes de todo deploy |
| Mídia | cópia completa do bucket em `media/`; só as imagens novas são baixadas e ocupam espaço | diária |
| Integridade | `SHA256SUMS` de todos os arquivos | a cada backup |

```bash
deploy/scripts/backup.sh /srv/backups/mangytoons       # BACKUP_KEEP=14 por padrão
```

**Cópia fora do servidor:** `offsite.sh` envia o último backup do banco e as imagens novas para um
bucket privado compatível com S3 (Cloudflare R2, por exemplo), usado só para isso e com uma chave
que só alcance ele. Preencha `R2_ENDPOINT`, `R2_BUCKET`, `R2_ACCESS_KEY` e `R2_SECRET_KEY` num
arquivo com permissão `600`:

```bash
export OFFSITE_ENV=/srv/backups/offsite.env
deploy/scripts/offsite.sh push /srv/backups/mangytoons      # depois do backup.sh, todo dia
deploy/scripts/offsite.sh fetch /srv/volta                  # traz o mais novo de volta
deploy/scripts/restore-test.sh /srv/volta                   # e prova que ele restaura
```

**Espaço:** cada backup é uma pasta completa, que restaura sozinha, mas uma imagem que já estava no
anterior é um *hard link* para ela. Guardar 14 backups ocupa mais ou menos uma cópia das imagens, mais
as que foram apagadas nesse período. Os arquivos do anterior são conferidos por MD5 com o bucket, e um
que tenha se estragado é baixado de novo. Para isso:

- a pasta precisa estar num disco com *hard links* (ext4, xfs, btrfs); sem eles, cada backup volta a
  ocupar uma cópia inteira, e o script avisa;
- não edite arquivos dentro de um backup, porque os outros usam o mesmo arquivo. Apagar um backup
  inteiro é seguro;
- ao copiar a pasta para outra máquina, use `rsync -aH`, que preserva os links;
- os backups feitos até a 0.11 são cópias inteiras e saem conforme a retenção. Para liberar o espaço
  antes, rode uma vez `BACKUP_KEEP=3 deploy/scripts/backup.sh …`, que apaga os mais antigos.

A cópia externa guarda 30 dias (`OFFSITE_KEEP`). Imagens apagadas do site vão para `removed/` pelo mesmo tempo.
O bucket não recebe `deploy/.env` nem `deploy/api.env`: guarde-os à parte.

- Os scripts leem `deploy/api.env` e funcionam tanto com serviços gerenciados
  quanto com os auto-hospedados (entram na rede da stack quando ela existe).
  Precisam apenas de `bash`, Docker, `tar`, `sha256sum` e `openssl` no host.
- Copie os backups para **fora do host**, por exemplo um bucket em outra região,
  com retenção e versionamento.
- Com banco gerenciado, mantenha também o PITR do provedor. O `pg_dump` serve como
  cópia lógica independente.
- Os objetos de mídia são imutáveis: cada envio gera uma chave nova. Um bucket com
  versionamento já protege contra exclusões acidentais. A API apaga
  sozinha do storage, uma vez por dia e ao iniciar, as imagens excluídas há mais de
  `MEDIA_GC_DAYS` dias (padrão 7; `0` desliga). As de obras na lixeira não contam: só
  as removidas de vez. `docker compose run --rm migrate media-gc [DIAS]` faz o mesmo na hora.

### Teste de restauração

```bash
deploy/scripts/restore-test.sh /srv/backups/mangytoons/20261221T030000Z
```

O script restaura o dump num PostgreSQL temporário e descartável e compara a
contagem de linhas das tabelas principais com o banco em produção. Não altera a
produção. Rode-o **mensalmente** e depois de mudanças de versão do PostgreSQL.

## Recuperação

**Restauração completa** (perda do banco ou do bucket, ou dados corrompidos):

```bash
cd deploy
docker compose stop api                           # sem escritas durante a restauração
scripts/restore.sh /srv/backups/mangytoons/<carimbo>   # pede confirmação ("restore")
docker compose up -d                              # migrate aplica migrações mais novas que o backup
node scripts/smoke.mjs ...
```

- O banco é restaurado numa única transação (`--single-transaction --clean`). Se
  falhar, nada muda.
- Depois de restaurar, as sessões e tokens de redefinição gravados após o backup
  deixam de existir: os usuários precisam entrar de novo.
- **Novo host:** instale o Docker, copie `deploy/` com `.env` e `api.env` (de um
  cofre de segredos), suba com os perfis `db` e `storage`, crie o bucket e rode
  `restore.sh`.

## Observabilidade

- **Health checks:**
  - `GET /health` (processo) e `GET /ready` (banco e storage), usados pelo Docker
    (`api healthcheck`) e pelo Caddy (`health_uri`);
  - `/healthz` nos frontends.
- **Logs:**
  - JSON em produção (API e Caddy), rotacionados pelo Docker (10 MB × 5 por
    serviço). Para centralizar, use um coletor que leia os logs do Docker (Loki,
    Vector, Fluent Bit…);
  - a API registra método, rota, status, latência e o `request_id` também
    devolvido no cabeçalho `x-request-id`;
  - tokens, senhas e corpos de e-mail nunca são registrados.
- **Métricas:**
  - perfil `observability`: Prometheus coleta `/metrics` pela rede interna, com o
    token em um *secret*. `/metrics` não é exposto pelo proxy;
  - lista de métricas em [`docs/api/README.md`](../api/README.md#métricas).
- **Alertas:** [`deploy/observability/alerts.yml`](../../deploy/observability/alerts.yml)
  define estes alertas:
  - API fora do ar;
  - mais de 2% de 5xx;
  - mais de 10% de operações GraphQL com erro;
  - p95 acima de 1 s;
  - pico de requisições bloqueadas pelo limite de taxa;
  - pool do banco esgotado;
  - capítulo agendado que não pôde ser publicado;
  - tarefa de publicação agendada parada há mais de 5 min;
  - reinício da API.

  Essas regras precisam do perfil `observability` e de um Alertmanager (ou o equivalente do seu
  provedor) para chegar a alguém. Num servidor pequeno, prefira os alertas no Telegram, abaixo.

### Alertas no Telegram

[`alerts.sh`](../../deploy/scripts/alerts.sh) roda pelo cron a cada 5 minutos e não usa contêiner nem
banco. Avisa quando algo quebra, lembra uma vez por dia enquanto continuar e avisa quando resolve:

- site, painel, API (com banco e storage) ou imagens fora do ar, vistos pelo endereço público;
- serviço do Docker parado com erro, reiniciando sem parar ou *unhealthy*;
- disco acima de 85% ou menos de 7% de memória livre;
- backup, ou cópia fora do servidor, com mais de 26 horas;
- com `METRICS_TOKEN` em `api.env`, o que as regras do Prometheus veem: erros 5xx, lentidão, erros de
  GraphQL, limite de pedidos, conexões do banco, capítulo agendado e reinício da API.

Um problema só vira alerta se continuar 45 segundos depois. Às 9h chega um resumo sem som: **um dia sem
ele quer dizer que o servidor inteiro parou**, o que nenhum programa dentro dele consegue avisar. As mensagens
levam só nomes de serviços e números, nunca logs, endereços IP ou dados de leitores.

Para ligar:

1. No Telegram, abra o [@BotFather](https://t.me/BotFather), envie `/newbot` e escolha um nome e um usuário
   terminado em `bot`. Ele mostra o token, que é uma senha: não o envie a ninguém.
2. No servidor, rode `deploy/scripts/alerts.sh setup`, cole o token e abra o endereço que aparecer. O script
   descobre o seu chat, guarda tudo em `deploy/alerts.env` (permissão `600`, fora do git) e envia um teste.
3. Em `deploy/alerts.env`, preencha `BACKUP_DIR` com a pasta dos backups. Confira com
   `deploy/scripts/alerts.sh status`, que mostra o que ele vê e não envia nada.
4. Crie `/etc/cron.d/mangytoons-alerts`, com o caminho do repositório no servidor:

   ```cron
   */5 * * * * root /opt/rs-mangytoons/deploy/scripts/alerts.sh check 2>&1 | logger -t mangytoons-alerts
   ```

Para parar, apague esse arquivo. Se o token vazar, envie `/revoke` ao @BotFather e rode `setup` de novo.
Ao desligar um serviço de propósito, use `docker compose rm -sf SERVIÇO`: só parado, ele pode virar alerta.

### Incidentes

| Sintoma | Verificar |
|---------|-----------|
| `ApiDown` / 502 no proxy | `docker compose ps`, `docker compose logs api --tail 200`; `/ready` mostra se o banco ou o storage caiu |
| `migrate` falhou | `docker compose logs migrate`; corrija com uma nova versão ou volte a tag. A API antiga continua no ar |
| Imagens não carregam | `S3_PUBLIC_ENDPOINT`, DNS e TLS de `MEDIA_DOMAIN`; relógio do host (as URLs assinadas dependem da hora) |
| Muitos 429 | ataque ou `RATE_LIMIT_PER_MINUTE` baixo demais; com `TRUST_PROXY=true`, confirme que o proxy é o único a definir `X-Forwarded-For` |

## Escala e limites conhecidos

- Os limites de taxa e o cache de taxonomias vivem **na memória de cada processo**
  (ver [`docs/security.md`](../security.md)). Com várias réplicas da API, cada uma
  tem seus próprios contadores. Para escalar horizontalmente, mova-os para um
  armazenamento compartilhado, como Redis.
- A API é *stateless* fora desses pontos, e os frontends são arquivos estáticos.
  Ambos podem ir para um orquestrador ou CDN sem mudanças no código.

## Checklist de release

Veja [`release-checklist.md`](release-checklist.md).
