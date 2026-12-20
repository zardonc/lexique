FROM node:24-bookworm-slim AS build
WORKDIR /workspace
RUN npm install --global pnpm@11.25.0
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY apps/desktop/package.json ./apps/desktop/package.json
COPY apps/bff/package.json ./apps/bff/package.json
RUN pnpm install --frozen-lockfile
COPY apps/bff ./apps/bff
RUN pnpm --filter @lexique/bff build

FROM node:24-bookworm-slim
WORKDIR /srv
COPY --from=build --chown=node:node /workspace/apps/bff/dist/node.mjs ./node.mjs
COPY --from=build --chown=node:node /workspace/apps/bff/dist/THIRD-PARTY-NOTICES.md ./THIRD-PARTY-NOTICES.md
COPY --from=build --chown=node:node /workspace/apps/bff/public ./static
ENV PORT=8080 WEB_STATIC_DIR=/srv/static
USER node
EXPOSE 8080
CMD ["node", "node.mjs"]
