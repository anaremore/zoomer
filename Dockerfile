# Build from the repository root: docker build -t zoomer-server .
FROM rust:1.99-slim-trixie AS build
WORKDIR /src
COPY . .
# Only the server and what it uses. The game's engine is never downloaded or built.
# The C compiler of this image builds AWS-LC (signatures) and SQLite (leaderboards).
RUN cargo build --release --locked -p server && strip target/release/zoomer-server && mkdir /zoomer-data

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /src/target/release/zoomer-server /zoomer-server
# For a volume with the leaderboards, if ZOOMER_BOARDS is set. A new volume belongs to the
# same user as this folder, 65532.
COPY --from=build --chown=nonroot:nonroot /zoomer-data /zoomer-data
# Hosts that keep the volumes of an image do so without being told.
VOLUME /zoomer-data
ENV PORT=8080
EXPOSE 8080
USER nonroot
HEALTHCHECK --interval=15s --timeout=5s --start-period=5s CMD ["/zoomer-server", "--healthcheck"]
ENTRYPOINT ["/zoomer-server"]
