FROM rust:1-slim-trixie AS manifests
WORKDIR /source
COPY . .
RUN find . -type f ! -name Cargo.toml ! -name Cargo.lock ! -name rust-toolchain.toml ! -name lib.rs ! -name main.rs -delete \
    && find . -type d -empty -delete \
    && find . -name lib.rs -exec truncate --size 0 {} + \
    && for entry in $(find . -name main.rs); do echo 'fn main() {}' > "$entry"; done

FROM rust:1-slim-trixie AS build
WORKDIR /source
COPY --from=manifests /source .
RUN cargo build --release --locked --package statementproof-program
COPY . .
RUN find crates -name '*.rs' -exec touch {} + \
    && cargo build --release --locked --package statementproof-program

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /source/target/release/statementproof /usr/local/bin/statementproof
ENV STATEMENTPROOF_CONFIG=/settings/statementproof.toml
EXPOSE 8420
ENTRYPOINT ["statementproof"]
CMD ["serve"]
