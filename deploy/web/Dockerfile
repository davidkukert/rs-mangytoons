# syntax=docker/dockerfile:1.7
# Production image of a frontend (static SPA served by nginx).
# Build context: repository root.
#   docker build -f deploy/web/Dockerfile --build-arg APP=reader-web -t mangytoons-reader:0.1.0 .
#   docker build -f deploy/web/Dockerfile --build-arg APP=admin-web  -t mangytoons-admin:0.1.0 .
#
# The same image runs in every environment: the API URL is injected when the
# container starts (API_URL), and the Content-Security-Policy is computed from
# the generated HTML at that moment (see entrypoint.sh).

ARG APP=reader-web

FROM node:22-alpine AS build
ARG APP
WORKDIR /src
COPY packages/web-core packages/web-core
COPY packages/ui packages/ui
COPY apps/${APP}/package.json apps/${APP}/package-lock.json apps/${APP}/
RUN cd apps/${APP} && npm ci --ignore-scripts
COPY apps/${APP} apps/${APP}
ENV NUXT_PUBLIC_API_URL=__MANGYTOONS_API_URL__ \
    NUXT_TELEMETRY_DISABLED=1
# the reader has also a server that draws the public pages (PAGES_URL): it stays in
# this same image, for the two to be always of the same build
RUN mkdir /pages && cd apps/${APP} && npx nuxt prepare \
    && if [ "$APP" = reader-web ]; then \
         NUXT_SSR=1 npx nuxt build && cp -r .output/server /pages/server \
         && mkdir -p /pages/lib && cp /usr/local/bin/node /usr/lib/libstdc++.so.6 /usr/lib/libgcc_s.so.1 /pages/lib/; \
       else npx nuxt generate; fi \
    && cp -r .output/public /site

FROM nginxinc/nginx-unprivileged:1.27-alpine
ARG APP
LABEL org.opencontainers.image.title="mangytoons-${APP}"
USER root
RUN apk add --no-cache openssl \
    && rm -f /etc/nginx/conf.d/default.conf \
    && rm -rf /usr/share/nginx/html/*
COPY deploy/web/site.conf /etc/nginx/conf.d/site.conf
COPY deploy/web/entrypoint.sh /docker-entrypoint.d/40-mangytoons.sh
COPY --from=build --chown=101:101 /site /usr/share/nginx/html
COPY --from=build /pages /srv/pages
COPY deploy/web/pages.sh /usr/local/bin/mangytoons-pages
RUN sed -i 's/\r$//' /docker-entrypoint.d/40-mangytoons.sh /etc/nginx/conf.d/site.conf /usr/local/bin/mangytoons-pages \
    && chmod 0755 /docker-entrypoint.d/40-mangytoons.sh /usr/local/bin/mangytoons-pages
USER 101
ENV API_URL="" MEDIA_ORIGIN="" ADSENSE_CLIENT="" CLOUDFLARE_SCRIPTS="" API_INTERNAL_URL="" PAGES_URL=""
EXPOSE 8080
HEALTHCHECK --interval=15s --timeout=3s --retries=3 \
  CMD wget -q -O /dev/null http://127.0.0.1:8080/healthz || exit 1
