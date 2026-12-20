FROM rust:1.99.1-bookworm AS core-build
WORKDIR /workspace
COPY . .
RUN rustup target add wasm32-unknown-unknown && cargo build --locked --release -p lexique-core --target wasm32-unknown-unknown

FROM node:24-bookworm-slim AS build
WORKDIR /workspace
RUN npm install --global pnpm@11.25.0
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY apps/desktop/package.json ./apps/desktop/package.json
COPY apps/bff/package.json ./apps/bff/package.json
RUN pnpm install --frozen-lockfile
COPY . .
COPY --from=core-build /workspace/target/wasm32-unknown-unknown/release/lexique_core.wasm ./target/wasm32-unknown-unknown/release/lexique_core.wasm
RUN node scripts/prepare-web.mjs && pnpm --filter @lexique/desktop exec vite build --config vite.web.config.ts --mode web
RUN pnpm --filter @lexique/bff build

FROM node:24-bookworm-slim
WORKDIR /srv
COPY --from=build --chown=node:node /workspace/apps/bff/dist/node.mjs ./node.mjs
COPY --from=build --chown=node:node /workspace/apps/bff/dist/THIRD-PARTY-NOTICES.md ./THIRD-PARTY-NOTICES.md
COPY --from=build --chown=node:node /workspace/apps/desktop/dist-web ./static
ENV PORT=8080 WEB_STATIC_DIR=/srv/static
USER node
EXPOSE 8080
CMD ["node", "node.mjs"]
