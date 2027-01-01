# The server with the website and the games, all in one.

FROM node:24-slim AS website
WORKDIR /opengamenight/client
COPY client/package.json client/package-lock.json ./
RUN npm ci
# The client takes its message types and the SDK's from `sdk`.
COPY sdk /opengamenight/sdk
COPY client ./
RUN npm run build

FROM rust:1-slim-trixie AS server
WORKDIR /opengamenight
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN cargo build --release --locked -p opengamenight-server

# The games written in Rust alone.
FROM rust:1-slim-trixie AS games
RUN rustup target add wasm32-unknown-unknown
WORKDIR /opengamenight
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY games games
RUN cargo build --release --locked --target wasm32-unknown-unknown --manifest-path games/Cargo.toml \
  -p checkers -p four-in-a-row -p four-twenty -p hex -p last-twig

# No shell in there, and nothing runs as root.
FROM gcr.io/distroless/cc-debian13:nonroot
WORKDIR /opengamenight
COPY --from=server /opengamenight/target/release/opengamenight-server ./
COPY --from=website /opengamenight/client/dist website
# The other games, bundled by `npm run fixtures`, and everyone's pictures and models.
COPY crates/script/tests/packs packs
COPY --from=games /opengamenight/games/target/wasm32-unknown-unknown/release/checkers.wasm packs/checkers.wasm
COPY --from=games /opengamenight/games/target/wasm32-unknown-unknown/release/four_in_a_row.wasm packs/four-in-a-row.wasm
COPY --from=games /opengamenight/games/target/wasm32-unknown-unknown/release/four_twenty.wasm packs/four-twenty.wasm
COPY --from=games /opengamenight/games/target/wasm32-unknown-unknown/release/hex.wasm packs/hex.wasm
COPY --from=games /opengamenight/games/target/wasm32-unknown-unknown/release/last_twig.wasm packs/last-twig.wasm
EXPOSE 8080
ENTRYPOINT ["./opengamenight-server", "--listen", "0.0.0.0:8080", "--packs", "packs", "--website", "website"]
