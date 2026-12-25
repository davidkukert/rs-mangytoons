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
RUN cd apps/${APP} && npx nuxt prepare && npx nuxt generate \
    && cp -r .output/public /site

FROM nginxinc/nginx-unprivileged:1.27-alpine
ARG APP
LABEL org.opencontainers.image.title="mangytoons-${APP}"
USER root
RUN apk add --no-cache openssl \
    && rm -f /etc/nginx/conf.d/default.conf \
    && rm -rf /usr/share/nginx/html/*
COPY deploy/web/site.conf /etc/nginx/conf.d/site.conf
COPY deploy/web/ads.html /usr/share/mangytoons/ads.html
COPY deploy/web/entrypoint.sh /docker-entrypoint.d/40-mangytoons.sh
COPY --from=build --chown=101:101 /site /usr/share/nginx/html
RUN sed -i 's/\r$//' /docker-entrypoint.d/40-mangytoons.sh /etc/nginx/conf.d/site.conf \
    && chmod 0755 /docker-entrypoint.d/40-mangytoons.sh
USER 101
ENV API_URL="" MEDIA_ORIGIN="" ADSENSE_CLIENT="" ADS_ORIGIN="" ADSTERRA_ORIGIN="" SITE_ORIGIN="" CLOUDFLARE_SCRIPTS="" API_INTERNAL_URL=""
EXPOSE 8080 8081
HEALTHCHECK --interval=15s --timeout=3s --retries=3 \
  CMD wget -q -O /dev/null http://127.0.0.1:8080/healthz || exit 1
