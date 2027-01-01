# Builds the hushfire-server image, with the web app the server sends. Run from the repository root:
#   docker build -f deploy/Dockerfile -t hushfire-server .

FROM rust:1.100.1-slim-trixie AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p hushfire-server \
 && cp target/release/hushfire-server /usr/local/bin/hushfire-server

# The rules engine the app runs itself, in WebAssembly.
FROM rust:1.100.1-slim-trixie AS engine
WORKDIR /src
COPY --from=node:24-trixie-slim /usr/local/bin/node /usr/local/bin/node
COPY Cargo.lock ./
# It has to be the same version as the library in Cargo.lock.
RUN cargo install wasm-bindgen-cli --locked \
      --version "$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')"
COPY . .
RUN node packages/engine/build.mjs

# The app, for any instance (docs/adr/0172-serving-the-app.md).
FROM node:24-trixie-slim AS app
WORKDIR /src
COPY . .
# Nothing here is committed from, so the Git hooks that the root's scripts install aren't needed.
RUN npm install --global "$(node -p 'require("./package.json").packageManager')" \
 && pnpm install --frozen-lockfile --ignore-scripts
COPY --from=engine /src/packages/engine/pkg packages/engine/pkg
RUN pnpm build:app

FROM debian:trixie-slim
RUN useradd --system --uid 10001 --no-create-home hushfire
COPY --from=build /usr/local/bin/hushfire-server /usr/local/bin/hushfire-server
COPY --from=app /src/apps/web/dist /usr/share/hushfire/app
COPY deploy/instance.example.toml /etc/hushfire/instance.toml
ENV HUSHFIRE_CONFIG=/etc/hushfire/instance.toml HUSHFIRE_APP=/usr/share/hushfire/app
USER hushfire
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/hushfire-server"]
