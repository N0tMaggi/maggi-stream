# syntax=docker/dockerfile:1

FROM node:24-alpine AS web
WORKDIR /app
# npm needs the manifest of every workspace to accept the lockfile.
COPY package.json package-lock.json tsconfig.base.json ./
COPY packages/core/package.json packages/core/
COPY packages/player/package.json packages/player/
COPY apps/web/package.json apps/web/
COPY apps/server/package.json apps/server/
COPY apps/desktop/package.json apps/desktop/
COPY tools/mock-jellyfin/package.json tools/mock-jellyfin/
RUN npm ci --ignore-scripts --no-audit --no-fund
COPY packages packages
COPY apps/web apps/web
RUN npm run build -w @maggi-stream/web

FROM node:24-alpine
ENV NODE_ENV=production HOST=0.0.0.0 PORT=3080
WORKDIR /app/apps/server
# The server runs its TypeScript directly and has no dependencies to install.
COPY apps/server/package.json ./
COPY apps/server/src src
COPY --from=web /app/apps/web/dist /app/apps/web/dist
USER node
EXPOSE 3080
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s CMD ["node", "-e", "fetch(`http://127.0.0.1:${process.env.PORT}/healthz`).then((r) => process.exit(r.ok ? 0 : 1), () => process.exit(1))"]
CMD ["node", "src/main.ts"]
