# syntax=docker/dockerfile:1.7
FROM rust:1.97.1-bookworm AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p srishti-host && cp target/release/srishti-host /srishti-host

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /srishti-host /usr/local/bin/srishti-host
WORKDIR /var/lib/srishti
ENV SRISHTI_BIND=0.0.0.0:8080
EXPOSE 8080
USER nonroot
ENTRYPOINT ["/usr/local/bin/srishti-host"]
CMD ["run"]
