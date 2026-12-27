# syntax=docker/dockerfile:1.7
# Production image of the API (build context: repository root).
#   docker build -f apps/api/Dockerfile -t mangytoons-api:0.1.0 .

FROM rust:1-bookworm AS build
# nasm: the decoder of AVIF
RUN apt-get update && apt-get install -y --no-install-recommends nasm && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p api \
    && cp target/release/api /usr/local/bin/api

# distroless: no shell or package manager; runs as an unprivileged user.
FROM gcr.io/distroless/cc-debian12:nonroot
LABEL org.opencontainers.image.title="mangytoons-api" \
      org.opencontainers.image.description="Mangytoons GraphQL API"
COPY --from=build /usr/local/bin/api /usr/local/bin/api
ENV APP_ENV=production \
    API_HOST=0.0.0.0 \
    API_PORT=8787
EXPOSE 8787
USER nonroot
HEALTHCHECK --interval=15s --timeout=5s --start-period=10s --retries=3 \
  CMD ["/usr/local/bin/api", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/api"]
CMD ["serve"]
