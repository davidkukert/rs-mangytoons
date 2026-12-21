# Image used by e2e/scripts/visual.sh (build context assembled by the script):
# the official Playwright image pins the browser build and system fonts, so
# screenshots match on every machine and in CI.
FROM mcr.microsoft.com/playwright:v1.66.1-noble
WORKDIR /work/e2e
COPY e2e/package.json e2e/package-lock.json ./
RUN npm ci --ignore-scripts && npm install -g serve@14.2.4
COPY sites /sites
COPY e2e ./
ENV E2E_VISUAL=1 \
    E2E_READER_URL=http://localhost:3000 \
    E2E_ADMIN_URL=http://localhost:3001
ENTRYPOINT ["sh", "visual/run-in-container.sh"]
