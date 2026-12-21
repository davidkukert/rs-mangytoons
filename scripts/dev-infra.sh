#!/usr/bin/env bash
# Start local infrastructure (PostgreSQL + S3 storage) with Docker Compose.
# Usage: scripts/dev-infra.sh [up|down|logs|ps]
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f .env ] || { echo "Missing .env — run: cp .env.example .env"; exit 1; }
case "${1:-up}" in
  up)   docker compose up -d --wait ;;
  down) docker compose down ;;
  logs) docker compose logs -f ;;
  ps)   docker compose ps ;;
  *) echo "usage: $0 [up|down|logs|ps]"; exit 2 ;;
esac
