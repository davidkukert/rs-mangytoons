# Aplicativo Android

`apps/reader-android` é o leitor (`apps/reader-web`) dentro de um aplicativo, com
[Capacitor](https://capacitorjs.com). As telas são as mesmas: os arquivos do leitor vão
dentro do aplicativo, que só busca dados na API. Por isso ele abre sem internet.

| Parte | Onde |
|-------|------|
| Arquivos do leitor para o aplicativo, com a CSP | `build-web.mjs` |
| Ponte: push, compartilhar, copiar, salvar arquivo, abrir pelo aviso | `MangytoonsPlugin.kt` |
| Avisos com o aplicativo fechado | `NoticeService.kt` |
| Lado das páginas | `app/utils/native.ts` do leitor: `isApp()`, `native()` |

> **Observação:** a 0.8.0 foi testada num celular de verdade (Samsung SM-A107M, Android 11), com a
> API de um computador: atualizar por cima da 0.7.1 sem perder a conta nem os downloads, baixar
> vários capítulos fechando no meio, ler em modo avião e receber um aviso com o aplicativo
> fechado. A versão assinada foi instalada e atualizada por cima da 0.7.2, e a da 0.8.1 foi usada
> no 4G com a API pública: leitura, download interrompido, leitura sem internet e aviso de capítulo novo. A 0.8.1 foi instalada por cima da 0.8.0 no mesmo celular e se recuperou
> sozinha com o servidor travado e fora do ar. Os testes automáticos abrem o aplicativo num emulador, sem API.
>
> Para testar avisos, não force a parada do aplicativo: o Android só volta a entregá-los depois
> que alguém o abre.
> A 0.9.0 foi instalada por cima da 0.8.1: conta mantida, leitura, saldo de moedas e direitos autorais
> conferidos com a API pública. Liberar com moedas e ler sem internet não foram repetidos no aparelho.

## O que muda dentro do aplicativo

- **Não vende assinaturas** nem diz onde comprar, por causa das regras da Play Store.
  Quem já é assinante tem o acesso normal.
- As doações funcionam como no site. A Play Store tem regras próprias para doações: confira antes
  de publicar lá. A página do LivePix abre num quadro, sem acesso às funções
  do aplicativo (`shouldOverrideLoad`, em `MangytoonsPlugin.kt`).
- Push pelos serviços do Google, sem projeto no Firebase: o aplicativo pede um endereço
  de Web Push com a chave do site ([UnifiedPush](https://unifiedpush.org)), e a API envia
  como envia aos navegadores, cifrado. Aparelhos sem os serviços do Google não recebem.
  Com a economia de energia ligada, o Android pode segurar os avisos até a tela acender.
- Sem service worker. Os downloads ficam no IndexedDB, como no site.
- Links compartilhados usam `SITE_URL`.
- Links de `SITE_URL` para obras, capítulos, listas, perfis, coleções, catálogo, calendário e
  convites abrem no aplicativo. O Android só faz isso se o site confirmar que o aplicativo é
  dele, em `/.well-known/assetlinks.json`; o site cria esse arquivo quando oferece o aplicativo.
- Ao abrir e a cada 6 horas, compara a própria versão com a do site (`/app/release.json`) e com
  a mínima do painel (**Segurança**). Sem internet não bloqueia nada: o que foi baixado abre.
- Nada do aplicativo entra nas cópias de segurança do Android.

## Gerar

Precisa de Node 24, Java 21 e o SDK do Android (`platform-tools`, `platforms;android-37.0`,
`build-tools;37.0.0`), com `JAVA_HOME` e `ANDROID_HOME`.

```bash
scripts/android.sh debug     # para testar; usa a API deste computador
```

Para o aparelho enxergar a API deste computador, ligue-o por USB, com a depuração USB
ativada, e rode:

```bash
adb reverse tcp:8787 tcp:8787     # API
adb reverse tcp:59000 tcp:59000   # imagens
adb install -r apps/reader-android/android/app/build/outputs/apk/debug/app-debug.apk
```

Sem cabo, com a depuração sem fio (Android 11 ou mais novo), pareie uma vez e conecte; as
duas portas são diferentes, e a de conexão muda quando a depuração é religada:

```bash
adb pair IP:PORTA_DE_PAREAMENTO     # pede o código de 6 dígitos
adb connect IP:PORTA                # "Endereço IP e porta" da tela Depuração sem fio
```

No WSL2 com rede espelhada, o `adb` pode travar ao procurar o próprio servidor. Deixe
`adb nodaemon server` aberto em outro terminal.

A API precisa aceitar a origem do aplicativo: `https://localhost` em
`CORS_ALLOWED_ORIGINS`. Essa origem só existe dentro de aplicativos e no próprio
computador de quem acessa, e a API não usa cookies.

## Publicar

```bash
export API_URL=https://api.example.com/graphql
export MEDIA_ORIGIN=https://media.example.com
export SITE_URL=https://leitor.example.com
export ANDROID_KEYSTORE=/caminho/mangytoons.jks ANDROID_KEY_ALIAS=mangytoons
export ANDROID_KEYSTORE_PASSWORD=...
scripts/android.sh release        # .apk e .aab assinados
```

`MEDIA_ORIGIN` é `https://` mais o `MEDIA_DOMAIN` do servidor. O comando compara esses endereços com os
do site no ar e para se forem diferentes. Antes de oferecer, abra um capítulo no aplicativo assinado.

### Oferecer no site

Assinado, o `scripts/android.sh release` deixa em `apps/reader-android/release` o arquivo e o
`release.json` (versão, tamanho, SHA-256 e certificado). Copie os dois para a pasta `APP_DIR` do
servidor (`deploy/app`) e recrie o leitor:

```bash
docker compose up -d --force-recreate reader
```

A página `/aplicativo` e o link no rodapé aparecem; com a pasta vazia, somem. Se faltar algo nos
arquivos, o leitor não sobe e o log diz o que é. Depois de cada versão, repita **antes** de
exigir a nova como mínima no painel.

### Regras

- A chave é criada uma vez, com `keytool -genkeypair -v -keystore mangytoons.jks
  -alias mangytoons -keyalg RSA -keysize 4096 -validity 10000`. **Guarde cópias fora do
  repositório.**
- O identificador `app.mangytoons.reader` não pode mudar depois da primeira publicação.
- A versão vem do `Cargo.toml`.
- A Play Store pede conta de desenvolvedor, a política de privacidade (`/privacidade`),
  a classificação indicativa, o formulário de segurança dos dados e um jeito de excluir a
  conta (perfil, "Seus dados").

## Testes

- `e2e/tests/app.spec.ts`: as páginas com a ponte simulada.
- `ReaderTest.kt`: o aplicativo num emulador, no job `android` do CI. Abre sem API, mostra
  um aviso, abre a página dele e um link do site, e volta. Num aparelho ligado por USB: `./gradlew
  assembleDebugAndroidTest` e depois `apps/reader-android/test-emulator.sh`.
- O push de verdade depende dos serviços do Google e não entra nos testes automáticos.
