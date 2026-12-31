FROM rust:1-slim-trixie AS build
WORKDIR /source
COPY rust-toolchain.toml .
RUN rustup toolchain install
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/source/target \
    cargo build --release --locked --package statementproof-program \
    && cp target/release/statementproof /

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /statementproof /usr/local/bin/statementproof
ENV STATEMENTPROOF_CONFIG=/settings/statementproof.toml
EXPOSE 8420
ENTRYPOINT ["statementproof"]
CMD ["serve"]
