FROM rust:1.101.0-bookworm AS core-build
WORKDIR /workspace
ARG CARGO_TARGET_DIR=/cargo-build-cache/targets/lexique-bff
ENV CARGO_TARGET_DIR=${CARGO_TARGET_DIR}
RUN apt-get update && apt-get install --yes --no-install-recommends python3 && rm -rf /var/lib/apt/lists/*
COPY . .
RUN rustup target add wasm32-unknown-unknown && cargo build --locked --profile wasm -p lexique-core --target wasm32-unknown-unknown
RUN PYTHONPATH=scripts python3 -B -c "from pathlib import Path; from shutil import copyfile; from cargo_output import cargo_output; output=Path('/wasm'); output.mkdir(); copyfile(cargo_output(Path.cwd(), 'wasm32-unknown-unknown', 'wasm') / 'lexique_core.wasm', output / 'lexique_core.wasm')"

FROM node:24-bookworm-slim AS build
WORKDIR /workspace
RUN npm install --global pnpm@11.25.0
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY apps/desktop/package.json ./apps/desktop/package.json
COPY apps/bff/package.json ./apps/bff/package.json
RUN pnpm install --frozen-lockfile
COPY . .
COPY --from=core-build /wasm/lexique_core.wasm /wasm/lexique_core.wasm
RUN node scripts/prepare-web.mjs --wasm /wasm/lexique_core.wasm && pnpm --filter @lexique/desktop exec vite build --config vite.web.config.ts --mode web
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
