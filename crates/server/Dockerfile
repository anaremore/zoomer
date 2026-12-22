# Build from the repository root: docker build -f crates/server/Dockerfile .
FROM rust:1.99-slim-trixie AS build
WORKDIR /src
COPY . .
# Only the server and what it uses. The game's engine is never downloaded or built.
RUN cargo build --release --locked -p server && strip target/release/zoomer-server

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /src/target/release/zoomer-server /zoomer-server
ENV PORT=8080
EXPOSE 8080
USER nonroot
HEALTHCHECK --interval=15s --timeout=5s --start-period=5s CMD ["/zoomer-server", "--healthcheck"]
ENTRYPOINT ["/zoomer-server"]
