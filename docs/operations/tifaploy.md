# Rodar no Tifaploy

Como instalar o Mangytoons no [Tifaploy](https://github.com/davidkukert/tifaploy) e trazer os dados da stack do
[`deploy/compose.yaml`](../../deploy/compose.yaml), que continua funcionando. **Este roteiro ainda não foi seguido
inteiro num servidor:** faça primeiro o ensaio.

O que cada parte da stack atual vira:

| Hoje | No Tifaploy |
|------|-------------|
| `proxy` (Caddy) | o proxy do Tifaploy |
| `postgres` | um banco PostgreSQL 16, em **Bancos** |
| `migrate` | o comando `serve --migrate` da API |
| `api`, `reader`, `admin`, `pages` | um app para cada um |
| `storage` | um bucket no Cloudflare R2 |
| `backup.sh` | o backup do Tifaploy para o banco; o das imagens fica à parte |

As imagens ficam fora da VPS porque o backup do Tifaploy pausa o app e guarda cópias completas dos volumes.

## Antes de começar

- **Tifaploy com o IP real atrás do Cloudflare** (seção "Atrás do Cloudflare" no README dele). Sem isso, todos os
  visitantes dividem o mesmo limite de tentativas.
- **Uma versão do Mangytoons que aceite `serve --migrate`**, publicada no GHCR. A 0.12.3 não aceita.
- **O token do GHCR** (`read:packages`), em **Ajustes** no Tifaploy.
- **As portas 80 e 443 livres.** O Tifaploy não divide a VPS com outro proxy nelas.

## 1. Bucket no R2

Crie um bucket privado e um token só para ele, com leitura e escrita de objetos. O endereço é
`https://<ID_DA_CONTA>.r2.cloudflarestorage.com`, também para os leitores: links assinados do R2
[não funcionam com domínio próprio](https://developers.cloudflare.com/r2/api/s3/presigned-urls/#custom-domains).

O que muda com isso:

- **O bloqueio de imagens fora do site deixa de existir.** Ele é uma regra do `deploy/Caddyfile`. No R2, quem tiver
  um link assinado abre a imagem até ele vencer (1h30 com o padrão de `MEDIA_URL_TTL_SECONDS`).
- **O aplicativo Android já instalado não mostra as imagens do R2.** O endereço delas vai dentro do aplicativo. É
  preciso assinar uma versão com o `MEDIA_ORIGIN` novo e torná-la a mínima no painel, em **Segurança**.

## 2. Banco

Em **Bancos**, crie um PostgreSQL **16** chamado `mangytoons-db`. É a mesma versão de hoje.

## 3. Apps

Use os nomes abaixo: é por eles que um app encontra o outro.

| App | Imagem | Comando | Porta | Verificação | Domínio |
|-----|--------|---------|------:|-------------|---------|
| `mangytoons-api` | `ghcr.io/davidkukert/mangytoons-api:X.Y.Z` | `serve --migrate` | 8787 | `/ready` | o da API |
| `mangytoons-reader` | `ghcr.io/davidkukert/mangytoons-reader:X.Y.Z` | | 8080 | `/healthz` | o do leitor |
| `mangytoons-admin` | `ghcr.io/davidkukert/mangytoons-admin:X.Y.Z` | | 8080 | `/healthz` | o do painel |
| `mangytoons-pages` (opcional) | a mesma do leitor | `/usr/local/bin/mangytoons-pages` | 3000 | `/healthz` | nenhum |

Nas versões seguintes, publique a API antes dos outros. As migrações rodam com a versão anterior ainda no ar, por
isso continuam tendo de ser compatíveis com ela. Se uma falhar, a versão nova não entra.

**Variáveis da API:** as do `deploy/api.env` atual, com estas mudanças. Mantenha `PUSH_PRIVATE_KEY` e
`TWO_FACTOR_KEY`: trocá-las desliga os avisos e os códigos de duas etapas de todos.

| Variável | Valor |
|----------|-------|
| `DATABASE_URL` | gravada por **Ligar a um app**, na página do banco |
| `S3_ENDPOINT`, `S3_PUBLIC_ENDPOINT` | o endereço do R2, nos dois |
| `S3_REGION` | `auto` |
| `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY` | os do R2 |
| `TRUST_PROXY` | `true` |

**Variáveis do leitor:**

| Variável | Valor |
|----------|-------|
| `API_URL` | `https://<domínio da API>/graphql` |
| `MEDIA_ORIGIN` | o endereço do R2 |
| `API_INTERNAL_URL` | `http://mangytoons-api:8787` |
| `PAGES_URL` | `http://mangytoons-pages:3000`, só com o app `mangytoons-pages` |
| `CLOUDFLARE_SCRIPTS`, `ADSENSE_CLIENT` | como hoje |

O painel recebe só `API_URL` e `MEDIA_ORIGIN`. O `mangytoons-pages` recebe só `API_INTERNAL_URL` e precisa estar
sempre na mesma versão do leitor.

**Aplicativo Android no site:** dê ao leitor um volume em `/srv/app`, copie o `.apk` e o `release.json` com
`docker cp` para o container `tifa-mangytoons-reader-…` e reinicie o app.

## 4. Cloudflare

- SSL/TLS em **Full (strict)**.
- O que o `deploy/Caddyfile` fazia e o Tifaploy não faz: ligue o **HSTS** em SSL/TLS, "Edge Certificates"; se
  `ADMIN_ALLOWED_IPS` era usado, crie uma regra de firewall que só deixe esses endereços abrirem o domínio do painel.
- `/metrics` passa a responder no domínio da API, sempre com `METRICS_TOKEN`. Bloqueie o caminho numa regra se não usar.

## 5. Ensaio

Monte tudo com **banco vazio, bucket próprio e domínios de teste**, crie o administrador e siga o "Teste manual
rápido" do [checklist](release-checklist.md#staging):

```bash
docker exec $(docker ps -qf name=tifa-mangytoons-api-) /usr/local/bin/api bootstrap-admin voce@exemplo.com
```

**Não ensaie com uma cópia do banco de produção:** a API manda avisos e e-mails sozinha, e apaga do bucket as
imagens excluídas.

## 6. Mudança

O site fica fora do ar do passo 2 ao 5.

1. Copie as imagens para o R2 com o site no ar, por exemplo com `rclone sync` de um bucket para o outro.
2. Pare a API antiga (`docker compose stop api`) e rode `deploy/scripts/backup.sh`.
3. Repita a cópia das imagens, que agora só leva as novas.
4. Com o `mangytoons-api` parado e o banco novo **vazio**, restaure:

   ```bash
   docker exec -i $(docker ps -qf name=tifa-mangytoons-db-) \
     pg_restore -U app -d app --no-owner --no-privileges --exit-on-error < database.dump
   ```

   Não copie o volume do banco: a imagem antiga é Alpine e a do Tifaploy é Debian, e a ordem dos textos nos índices
   muda entre elas.
5. Publique a API, depois o leitor e o painel, e aponte os domínios.
6. Rode `deploy/scripts/smoke.mjs` e ofereça o aplicativo novo.

**Voltar atrás:** aponte os domínios para a stack antiga e ligue a API dela. O que os leitores fizeram depois da
mudança fica só no banco novo, então decida cedo. Guarde a stack antiga parada até ter certeza.

## 7. Backup

- **Banco:** o Tifaploy copia todo dia. Ative a cópia externa e a senha em **Backups**.
- **Imagens:** o Tifaploy não copia o R2. Mantenha uma segunda cópia do bucket antes de apagar o storage antigo.
- **Alertas:** `deploy/scripts/alerts.sh` olha os serviços do Compose e não serve para os apps do Tifaploy.
