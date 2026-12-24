# One image, three roles: BRINKLINE_ROLE=solo | match | front.
#   docker build -f deploy/Dockerfile -t brinkline .
# Behind a TLS-inspecting proxy, add:  --secret id=ca,src=/path/to/ca.pem
FROM rust:1.97-bookworm AS core
WORKDIR /src
RUN rustup target add wasm32-unknown-unknown
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY worldpack worldpack
COPY client/public client/public
RUN --mount=type=secret,id=ca --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target \
    sh -ec 'if [ -s /run/secrets/ca ]; then export CARGO_HTTP_CAINFO=/run/secrets/ca; fi; \
    cargo build --locked --release -p brinkline-server -p brinkline-cli; \
    cargo build --locked --profile wasm --target wasm32-unknown-unknown -p brinkline-wasm; \
    mkdir -p /out; cp target/release/brinkline-server target/release/brinkline target/wasm32-unknown-unknown/wasm/brinkline_wasm.wasm /out/'
# a pack that does not validate does not become an image
RUN set -e; p=$(ls -d worldpack/*/ | sort | tail -1); /out/brinkline pack validate "$p"; /out/brinkline pack build "$p" /out/pack.json

FROM node:22-bookworm-slim AS web
WORKDIR /src/client
COPY client/package.json client/package-lock.json ./
RUN --mount=type=secret,id=ca --mount=type=cache,target=/root/.npm sh -ec 'if [ -s /run/secrets/ca ]; then export NODE_EXTRA_CA_CERTS=/run/secrets/ca; fi; npm ci --no-audit --no-fund'
COPY client .
COPY --from=core /out/pack.json public/pack.json
COPY --from=core /out/brinkline_wasm.wasm public/brinkline.wasm
RUN npx tsc --noEmit && npx vite build

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=core /out/brinkline-server /out/brinkline /usr/local/bin/
COPY --from=web /src/client/dist /srv/web
ENV BRINKLINE_WEB=/srv/web BRINKLINE_PACK=/srv/web/pack.json
EXPOSE 7350 9350
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/brinkline-server"]
