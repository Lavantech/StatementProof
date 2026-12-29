FROM rust:1-slim-trixie AS build
WORKDIR /source
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/source/target \
    cargo build --release --locked --package syncengine-program \
    && cp target/release/syncengine /syncengine

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /syncengine /usr/local/bin/syncengine
ENV SYNCENGINE_CONFIG=/settings/syncengine.toml
EXPOSE 8420
ENTRYPOINT ["syncengine"]
CMD ["serve"]
